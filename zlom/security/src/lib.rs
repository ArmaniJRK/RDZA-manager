use hmac::{Hmac, Mac};
use sha2::Sha256;
use zeroize::Zeroizing;

type HmacSha256 = Hmac<Sha256>;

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
        let mut mac = HmacSha256::new_from_slice(&self.key)
            .expect("HMAC accepts keys of any length");

        mac.update(message);
        mac.finalize().into_bytes().to_vec()
    }

    pub fn verify(&self, message: &[u8], signature: &[u8]) -> bool {
        let Ok(mut mac) = HmacSha256::new_from_slice(&self.key) else {
            return false;
        };

        mac.update(message);
        mac.verify_slice(signature).is_ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
