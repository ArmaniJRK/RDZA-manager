use interprocess::local_socket::{GenericFilePath, Stream, ToFsName, prelude::*};
use std::env;
use std::io::{self, Read, Write};
use zlom_protocol::{Message, MessageStatus, MessageType, SessionFrame};
use zlom_security::{load_key_file, Authenticator, EndpointRole, SecretKey, SessionCipher};

const SOCKET: &str = "/data/data/com.termux/files/home/zlom-ipc-test/zlom.sock";
const MAX_FRAME: usize = 1024 * 1024;
const AEAD_OVERHEAD: usize = 16;
const SEQUENCE_HEADER: usize = 8;

fn load_key() -> io::Result<SecretKey> {
    let path = env::var("ZLOM_IPC_KEY").unwrap_or_else(|_| {
        format!("{}/.config/zlom/ipc.key", env::var("HOME").unwrap_or_default())
    });
    load_key_file(path)
}

// Ta funkcja służy wyłącznie do uwierzytelnionego handshake.
fn send_handshake_frame(
    conn: &mut Stream,
    auth: &Authenticator,
    frame: &SessionFrame,
) -> io::Result<()> {
    let payload = frame
        .encode()
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;

    if payload.is_empty() || payload.len() > MAX_FRAME {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Nieprawidłowy rozmiar ramki handshake",
        ));
    }

    let signature = auth.sign(&payload);
    conn.write_all(&(payload.len() as u32).to_be_bytes())?;
    conn.write_all(&payload)?;
    conn.write_all(&signature)?;
    conn.flush()
}

fn receive_handshake_frame(
    conn: &mut Stream,
    auth: &Authenticator,
) -> io::Result<SessionFrame> {
    let mut len_buf = [0u8; 4];
    conn.read_exact(&mut len_buf)?;
    let len = u32::from_be_bytes(len_buf) as usize;

    if len == 0 || len > MAX_FRAME {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Nieprawidłowa długość ramki handshake",
        ));
    }

    let mut payload = vec![0u8; len];
    conn.read_exact(&mut payload)?;

    let mut signature = [0u8; 32];
    conn.read_exact(&mut signature)?;

    if !auth.verify(&payload, &signature) {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "Nieprawidłowy HMAC handshake",
        ));
    }

    SessionFrame::decode(&payload)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}

// Format: długość + jawny numer sekwencji + szyfrogram AEAD.
// Numer sekwencji jest uwierzytelniany przez AAD w SessionCipher.
fn send_secure_frame(
    conn: &mut Stream,
    cipher: &SessionCipher,
    frame: &SessionFrame,
) -> io::Result<()> {
    let plaintext = frame
        .encode()
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;

    if plaintext.is_empty() || plaintext.len() > MAX_FRAME {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Nieprawidłowy rozmiar wiadomości",
        ));
    }

    let ciphertext = cipher
        .seal(frame.sequence, &plaintext)
        .map_err(|e| io::Error::new(io::ErrorKind::PermissionDenied, e))?;

    let wire_len = SEQUENCE_HEADER + ciphertext.len();
    if wire_len > MAX_FRAME + SEQUENCE_HEADER + AEAD_OVERHEAD {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Zaszyfrowana ramka przekracza limit",
        ));
    }

    conn.write_all(&(wire_len as u32).to_be_bytes())?;
    conn.write_all(&frame.sequence.to_be_bytes())?;
    conn.write_all(&ciphertext)?;
    conn.flush()
}

fn receive_secure_frame(
    conn: &mut Stream,
    cipher: &SessionCipher,
) -> io::Result<SessionFrame> {
    let mut len_buf = [0u8; 4];
    conn.read_exact(&mut len_buf)?;
    let len = u32::from_be_bytes(len_buf) as usize;

    if len < SEQUENCE_HEADER + AEAD_OVERHEAD
        || len > MAX_FRAME + SEQUENCE_HEADER + AEAD_OVERHEAD
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Nieprawidłowa długość zaszyfrowanej ramki",
        ));
    }

    let mut wire = vec![0u8; len];
    conn.read_exact(&mut wire)?;

    let sequence = u64::from_be_bytes(
        wire[..SEQUENCE_HEADER]
            .try_into()
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "Błędna sekwencja"))?,
    );

    let plaintext = cipher
        .open(sequence, &wire[SEQUENCE_HEADER..])
        .map_err(|e| io::Error::new(io::ErrorKind::PermissionDenied, e))?;

    let frame = SessionFrame::decode(&plaintext)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;

    if frame.sequence != sequence {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Sekwencja ramki nie zgadza się z nagłówkiem",
        ));
    }

    Ok(frame)
}

fn main() -> io::Result<()> {
    let key = load_key()?;
    let auth = Authenticator::new(key.to_vec())
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?;

    let name = SOCKET.to_fs_name::<GenericFilePath>()?;
    let mut conn = Stream::connect(name)?;

    // Handshake: wyzwanie HMAC z nonce sesji.
    let challenge = receive_handshake_frame(&mut conn, &auth)?;

    if challenge.sequence != 0
        || challenge.session_nonce == [0u8; 32]
        || challenge.message.sender != "ZLOM-RECEIVER"
        || challenge.message.target != "ZLOM-SENDER"
        || challenge.message.message_type != MessageType::Event
        || challenge.message.payload != b"SESSION_CHALLENGE"
    {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "Nieprawidłowe wyzwanie sesyjne",
        ));
    }

    let nonce = challenge.session_nonce;

    // Dowód znajomości klucza dla świeżego nonce sesji.
    let proof = SessionFrame {
        session_nonce: nonce,
        sequence: 0,
        message: Message {
            task_id: challenge.message.task_id.clone(),
            sender: "ZLOM-SENDER".into(),
            target: "ZLOM-RECEIVER".into(),
            message_type: MessageType::Response,
            payload: b"SESSION_AUTH".to_vec(),
            status: MessageStatus::Pending,
        },
    };

    send_handshake_frame(&mut conn, &auth, &proof)?;
    println!("Dowód HMAC Sendera wysłany.");

    let cipher = SessionCipher::new(key.as_slice(), &nonce, EndpointRole::Sender)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?;

    println!("Handshake poprawny. Szyfrowanie AEAD aktywne.");

    for i in 1u64..=3 {
        let message = Message {
            task_id: format!("zlom-task-{i}"),
            sender: "ZLOM-SENDER".into(),
            target: "ZLOM-RECEIVER".into(),
            message_type: MessageType::Data,
            payload: format!("WIADOMOSC {i} z ZLOM").into_bytes(),
            status: MessageStatus::Pending,
        };

        let frame = SessionFrame {
            session_nonce: nonce,
            sequence: i,
            message,
        };

        send_secure_frame(&mut conn, &cipher, &frame)?;

        let response = receive_secure_frame(&mut conn, &cipher)?;

        if response.session_nonce != nonce
            || response.sequence != i
            || response.message.message_type != MessageType::Response
            || response.message.sender != "ZLOM-RECEIVER"
            || response.message.target != "ZLOM-SENDER"
            || response.message.task_id != frame.message.task_id
            || response.message.status != MessageStatus::Completed
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Nieprawidłowa odpowiedź lub sekwencja ACK",
            ));
        }

        println!(
            "Zaszyfrowany ACK, sekwencja {i}: {}",
            String::from_utf8_lossy(&response.message.payload)
        );
    }

    Ok(())
}
