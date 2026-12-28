use chacha20poly1305::{
    ChaCha20Poly1305, Nonce,
    aead::{Aead, KeyInit, Payload},
};
use hkdf::Hkdf;
use hmac::{Hmac, Mac};
use sha2::Sha256;
use std::sync::atomic::{AtomicU64, Ordering};
use zeroize::Zeroizing;

type HmacSha256 = Hmac<Sha256>;

/// Klucz główny przechowywany w buforze zerowanym przy zwolnieniu.
pub type SecretKey = Zeroizing<Vec<u8>>;

/// Bezpiecznie wczytuje 32-bajtowy klucz zapisany jako 64 znaki hex.
pub fn load_key_file(path: impl AsRef<std::path::Path>) -> std::io::Result<SecretKey> {
    use std::fs::{self, File};
    use std::io::{self, Read};
    use std::os::unix::fs::MetadataExt;

    let path = path.as_ref();
    let path_meta = fs::symlink_metadata(path)?;

    if !path_meta.file_type().is_file() {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "Klucz musi być zwykłym plikiem, bez dowiązania symbolicznego",
        ));
    }

    let file = File::open(path)?;
    let file_meta = file.metadata()?;
    let current_meta = fs::symlink_metadata(path)?;

    if !file_meta.is_file()
        || file_meta.dev() != path_meta.dev()
        || file_meta.ino() != path_meta.ino()
        || current_meta.dev() != file_meta.dev()
        || current_meta.ino() != file_meta.ino()
        || !current_meta.file_type().is_file()
    {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "Plik klucza zmienił się podczas otwierania",
        ));
    }

    if file_meta.mode() & 0o077 != 0 {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "Plik klucza ma zbyt szerokie uprawnienia",
        ));
    }

    if file_meta.len() > 65 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Plik klucza jest za duży",
        ));
    }

    let mut contents = Zeroizing::new(String::new());
    file.take(66).read_to_string(&mut contents)?;

    if contents.len() > 65 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Plik klucza przekracza dozwolony rozmiar",
        ));
    }

    let hex = contents.strip_suffix('\n').unwrap_or(&contents);

    if hex.len() != 64 || !hex.is_ascii() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Klucz musi mieć dokładnie 64 znaki hex",
        ));
    }

    let mut key = Zeroizing::new(Vec::with_capacity(32));

    for i in (0..64).step_by(2) {
        let byte = u8::from_str_radix(&hex[i..i + 2], 16).map_err(|_| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "Nieprawidłowy format klucza hex",
            )
        })?;
        key.push(byte);
    }

    Ok(key)
}

const VERSION: &[u8] = b"ZLOM/1";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EndpointRole {
    Sender,
    Receiver,
}

pub struct Authenticator {
    key: Zeroizing<Vec<u8>>,
}

impl Authenticator {
    pub fn new(key: Vec<u8>) -> Result<Self, &'static str> {
        if key.len() < 32 {
            return Err("Klucz musi mieć minimum 32 bajty");
        }

        Ok(Self {
            key: Zeroizing::new(key),
        })
    }

    pub fn sign(&self, message: &[u8]) -> Vec<u8> {
        let mut mac = <HmacSha256 as Mac>::new_from_slice(&self.key)
            .expect("HMAC accepts keys of any length");

        mac.update(message);
        mac.finalize().into_bytes().to_vec()
    }

    pub fn verify(&self, message: &[u8], signature: &[u8]) -> bool {
        let Ok(mut mac) = <HmacSha256 as Mac>::new_from_slice(&self.key) else {
            return false;
        };

        mac.update(message);
        mac.verify_slice(signature).is_ok()
    }
}

/// Szyfrowanie sesyjne z osobnymi kluczami dla obu kierunków.
/// Klucze są wyprowadzane z klucza głównego i nonce sesji.
pub struct SessionCipher {
    tx_key: Zeroizing<[u8; 32]>,
    rx_key: Zeroizing<[u8; 32]>,
    tx_direction: u8,
    rx_direction: u8,
    tx_sequence: AtomicU64,
    rx_sequence: AtomicU64,
}

impl SessionCipher {
    pub fn new(
        master_key: &[u8],
        session_nonce: &[u8; 32],
        role: EndpointRole,
    ) -> Result<Self, &'static str> {
        if master_key.len() < 32 {
            return Err("Klucz główny musi mieć minimum 32 bajty");
        }

        if *session_nonce == [0u8; 32] {
            return Err("Nonce sesji nie może być zerowy");
        }

        let hk = Hkdf::<Sha256>::new(Some(session_nonce), master_key);

        let mut sender_to_receiver = Zeroizing::new([0u8; 32]);
        let mut receiver_to_sender = Zeroizing::new([0u8; 32]);

        hk.expand(b"ZLOM/1 sender-to-receiver", &mut *sender_to_receiver)
            .map_err(|_| "Nie udało się wyprowadzić klucza nadawcy")?;

        hk.expand(b"ZLOM/1 receiver-to-sender", &mut *receiver_to_sender)
            .map_err(|_| "Nie udało się wyprowadzić klucza odbiorcy")?;

        let (tx_key, rx_key, tx_direction, rx_direction) = match role {
            EndpointRole::Sender => (sender_to_receiver, receiver_to_sender, 1, 2),
            EndpointRole::Receiver => (receiver_to_sender, sender_to_receiver, 2, 1),
        };

        Ok(Self {
            tx_key,
            rx_key,
            tx_direction,
            rx_direction,
            tx_sequence: AtomicU64::new(0),
            rx_sequence: AtomicU64::new(0),
        })
    }

    fn nonce(sequence: u64) -> Result<[u8; 12], &'static str> {
        if sequence == 0 {
            return Err("Sekwencja 0 jest zarezerwowana");
        }

        let mut nonce = [0u8; 12];
        nonce[4..12].copy_from_slice(&sequence.to_be_bytes());
        Ok(nonce)
    }

    fn aad(direction: u8, sequence: u64) -> Vec<u8> {
        let mut aad = Vec::with_capacity(VERSION.len() + 9);
        aad.extend_from_slice(VERSION);
        aad.push(direction);
        aad.extend_from_slice(&sequence.to_be_bytes());
        aad
    }

    fn claim_next(counter: &AtomicU64, sequence: u64) -> Result<(), &'static str> {
        if sequence == 0 {
            return Err("Sekwencja 0 jest zarezerwowana");
        }

        let current = counter.load(Ordering::Acquire);
        let expected = current
            .checked_add(1)
            .ok_or("Wyczerpano licznik sekwencji")?;

        if sequence != expected {
            return Err("Nieprawidłowa lub powtórzona sekwencja");
        }

        counter
            .compare_exchange(current, sequence, Ordering::AcqRel, Ordering::Acquire)
            .map_err(|_| "Konflikt równoległej operacji sekwencji")?;

        Ok(())
    }

    pub fn seal(&self, sequence: u64, plaintext: &[u8]) -> Result<Vec<u8>, &'static str> {
        // Sekwencja jest rezerwowana przed szyfrowaniem, aby nie powtórzyć nonce.
        Self::claim_next(&self.tx_sequence, sequence)?;

        let nonce_bytes = Self::nonce(sequence)?;
        let aad = Self::aad(self.tx_direction, sequence);
        let cipher = ChaCha20Poly1305::new_from_slice(&self.tx_key[..])
            .map_err(|_| "Nieprawidłowy klucz szyfrujący")?;

        cipher
            .encrypt(
                Nonce::from_slice(&nonce_bytes),
                Payload {
                    msg: plaintext,
                    aad: &aad,
                },
            )
            .map_err(|_| "Błąd szyfrowania; sekwencja została zużyta")
    }

    pub fn open(&self, sequence: u64, ciphertext: &[u8]) -> Result<Vec<u8>, &'static str> {
        if sequence == 0 {
            return Err("Sekwencja 0 jest zarezerwowana");
        }

        let current = self.rx_sequence.load(Ordering::Acquire);
        let expected = current
            .checked_add(1)
            .ok_or("Wyczerpano licznik sekwencji")?;

        if sequence != expected {
            return Err("Nieprawidłowa lub powtórzona sekwencja");
        }

        let nonce_bytes = Self::nonce(sequence)?;
        let aad = Self::aad(self.rx_direction, sequence);
        let cipher = ChaCha20Poly1305::new_from_slice(&self.rx_key[..])
            .map_err(|_| "Nieprawidłowy klucz deszyfrujący")?;

        let plaintext = cipher
            .decrypt(
                Nonce::from_slice(&nonce_bytes),
                Payload {
                    msg: ciphertext,
                    aad: &aad,
                },
            )
            .map_err(|_| "Odrzucono ramkę: błędny tag, klucz lub sekwencja")?;

        // Zatwierdzamy odbiór dopiero po poprawnym uwierzytelnieniu.
        self.rx_sequence
            .compare_exchange(current, sequence, Ordering::AcqRel, Ordering::Acquire)
            .map_err(|_| "Konflikt równoległej operacji odbioru")?;

        Ok(plaintext)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn nonce() -> [u8; 32] {
        [42u8; 32]
    }

    #[test]
    fn valid_signature_is_accepted() {
        let auth = Authenticator::new(vec![7; 32]).unwrap();
        let message = b"ZLOM secure message";
        let signature = auth.sign(message);

        assert!(auth.verify(message, &signature));
    }

    #[test]
    fn modified_message_is_rejected() {
        let auth = Authenticator::new(vec![7; 32]).unwrap();
        let signature = auth.sign(b"original");

        assert!(!auth.verify(b"modified", &signature));
    }

    #[test]
    fn short_key_is_rejected() {
        assert!(Authenticator::new(vec![1; 16]).is_err());
    }

    #[test]
    fn encrypted_sender_message_opens_at_receiver() {
        let key = [7u8; 32];
        let nonce = nonce();

        let sender = SessionCipher::new(&key, &nonce, EndpointRole::Sender).unwrap();
        let receiver = SessionCipher::new(&key, &nonce, EndpointRole::Receiver).unwrap();

        let encrypted = sender.seal(1, b"Tajna wiadomosc").unwrap();
        assert_ne!(encrypted, b"Tajna wiadomosc");

        let decrypted = receiver.open(1, &encrypted).unwrap();
        assert_eq!(decrypted, b"Tajna wiadomosc");
    }

    #[test]
    fn encrypted_ack_opens_at_sender() {
        let key = [9u8; 32];
        let nonce = nonce();

        let sender = SessionCipher::new(&key, &nonce, EndpointRole::Sender).unwrap();
        let receiver = SessionCipher::new(&key, &nonce, EndpointRole::Receiver).unwrap();

        let encrypted = receiver.seal(1, b"ACK").unwrap();
        assert_eq!(sender.open(1, &encrypted).unwrap(), b"ACK");
    }

    #[test]
    fn modified_ciphertext_is_rejected() {
        let key = [3u8; 32];
        let nonce = nonce();

        let sender = SessionCipher::new(&key, &nonce, EndpointRole::Sender).unwrap();
        let receiver = SessionCipher::new(&key, &nonce, EndpointRole::Receiver).unwrap();

        let mut encrypted = sender.seal(1, b"message").unwrap();
        encrypted[0] ^= 1;

        assert!(receiver.open(1, &encrypted).is_err());
    }

    #[test]
    fn wrong_sequence_is_rejected() {
        let key = [4u8; 32];
        let nonce = nonce();

        let sender = SessionCipher::new(&key, &nonce, EndpointRole::Sender).unwrap();
        let receiver = SessionCipher::new(&key, &nonce, EndpointRole::Receiver).unwrap();

        let encrypted = sender.seal(1, b"message").unwrap();

        assert!(receiver.open(2, &encrypted).is_err());
    }

    #[test]
    fn different_session_nonce_rejects_old_ciphertext() {
        let key = [5u8; 32];
        let old_nonce = [1u8; 32];
        let new_nonce = [2u8; 32];

        let old_sender = SessionCipher::new(&key, &old_nonce, EndpointRole::Sender).unwrap();
        let new_receiver = SessionCipher::new(&key, &new_nonce, EndpointRole::Receiver).unwrap();

        let old_frame = old_sender.seal(1, b"old message").unwrap();

        assert!(new_receiver.open(1, &old_frame).is_err());
    }

    #[test]
    fn zero_sequence_is_rejected() {
        let cipher = SessionCipher::new(&[7u8; 32], &nonce(), EndpointRole::Sender).unwrap();

        assert!(cipher.seal(0, b"invalid").is_err());
        assert!(cipher.open(0, b"invalid").is_err());
    }

    #[test]
    fn zero_session_nonce_is_rejected() {
        assert!(SessionCipher::new(&[7u8; 32], &[0u8; 32], EndpointRole::Sender,).is_err());
    }

    #[test]
    fn seal_rejects_reused_and_skipped_sequences() {
        let cipher = SessionCipher::new(&[11u8; 32], &nonce(), EndpointRole::Sender).unwrap();

        assert!(cipher.seal(1, b"first").is_ok());
        assert!(cipher.seal(1, b"replay").is_err());
        assert!(cipher.seal(3, b"skip").is_err());
        assert!(cipher.seal(2, b"second").is_ok());
    }

    #[test]
    fn open_rejects_replay_and_out_of_order_frames() {
        let key = [12u8; 32];
        let session_nonce = nonce();

        let sender = SessionCipher::new(&key, &session_nonce, EndpointRole::Sender).unwrap();
        let receiver = SessionCipher::new(&key, &session_nonce, EndpointRole::Receiver).unwrap();

        let first = sender.seal(1, b"first").unwrap();
        let second = sender.seal(2, b"second").unwrap();

        assert!(receiver.open(2, &second).is_err());
        assert_eq!(receiver.open(1, &first).unwrap(), b"first");
        assert!(receiver.open(1, &first).is_err());
        assert_eq!(receiver.open(2, &second).unwrap(), b"second");
    }

    #[test]
    fn invalid_tag_does_not_consume_receive_sequence() {
        let key = [13u8; 32];
        let session_nonce = nonce();

        let sender = SessionCipher::new(&key, &session_nonce, EndpointRole::Sender).unwrap();
        let receiver = SessionCipher::new(&key, &session_nonce, EndpointRole::Receiver).unwrap();

        let valid = sender.seal(1, b"authenticated").unwrap();
        let mut corrupted = valid.clone();
        corrupted[0] ^= 0x80;

        assert!(receiver.open(1, &corrupted).is_err());
        assert_eq!(receiver.open(1, &valid).unwrap(), b"authenticated");
    }

    #[test]
    fn concurrent_seal_cannot_reuse_sequence() {
        use std::sync::{Arc, Barrier};

        let cipher =
            Arc::new(SessionCipher::new(&[14u8; 32], &nonce(), EndpointRole::Sender).unwrap());

        let barrier = Arc::new(Barrier::new(3));
        let mut handles = Vec::new();

        for _ in 0..2 {
            let cipher = Arc::clone(&cipher);
            let barrier = Arc::clone(&barrier);

            handles.push(std::thread::spawn(move || {
                barrier.wait();
                cipher.seal(1, b"concurrent")
            }));
        }

        barrier.wait();

        let successes = handles
            .into_iter()
            .map(|handle| handle.join().unwrap())
            .filter(|result| result.is_ok())
            .count();

        assert_eq!(successes, 1, "Tylko jedna operacja może zużyć sekwencję 1");
    }

    fn temp_path(name: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!("zlom-security-{}-{}", std::process::id(), name))
    }

    fn write_private_key(path: &std::path::Path, contents: &[u8], mode: u32) {
        use std::os::unix::fs::PermissionsExt;

        std::fs::write(path, contents).unwrap();
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
    }

    #[test]
    fn loader_accepts_private_valid_key() {
        let path = temp_path("valid.key");
        write_private_key(&path, format!("{}\n", "ab".repeat(32)).as_bytes(), 0o600);

        let key = load_key_file(&path).unwrap();

        assert_eq!(key.len(), 32);
        assert!(key.iter().all(|byte| *byte == 0xab));

        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn loader_rejects_invalid_key_format() {
        let path = temp_path("invalid.key");
        write_private_key(&path, b"not-a-valid-key\\n", 0o600);

        assert!(load_key_file(&path).is_err());

        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn loader_rejects_group_or_world_permissions() {
        let path = temp_path("permissions.key");
        write_private_key(&path, format!("{}\\n", "cd".repeat(32)).as_bytes(), 0o644);

        let result = load_key_file(&path);
        assert_eq!(
            result.unwrap_err().kind(),
            std::io::ErrorKind::PermissionDenied
        );

        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn loader_rejects_symbolic_link() {
        let target = temp_path("symlink-target.key");
        let link = temp_path("symlink.key");

        write_private_key(&target, format!("{}\\n", "ef".repeat(32)).as_bytes(), 0o600);
        std::os::unix::fs::symlink(&target, &link).unwrap();

        let result = load_key_file(&link);
        assert_eq!(
            result.unwrap_err().kind(),
            std::io::ErrorKind::PermissionDenied
        );

        std::fs::remove_file(link).unwrap();
        std::fs::remove_file(target).unwrap();
    }

    #[test]
    fn loader_rejects_directory() {
        let path = temp_path("directory");
        std::fs::create_dir(&path).unwrap();

        assert!(load_key_file(&path).is_err());

        std::fs::remove_dir(path).unwrap();
    }
}
