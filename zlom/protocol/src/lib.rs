use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum MessageType {
    Command,
    Data,
    Response,
    Event,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum MessageStatus {
    Pending,
    Processing,
    Completed,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Message {
    pub task_id: String,
    pub sender: String,
    pub target: String,
    pub message_type: MessageType,
    pub payload: Vec<u8>,
    pub status: MessageStatus,
}

/// Ramka związana z konkretną sesją IPC.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionFrame {
    pub session_nonce: [u8; 32],
    pub sequence: u64,
    pub message: Message,
}

impl Message {
    pub fn encode(&self) -> Result<Vec<u8>, postcard::Error> {
        postcard::to_allocvec(self)
    }

    pub fn decode(data: &[u8]) -> Result<Self, postcard::Error> {
        postcard::from_bytes(data)
    }
}

impl SessionFrame {
    pub fn encode(&self) -> Result<Vec<u8>, postcard::Error> {
        postcard::to_allocvec(self)
    }

    pub fn decode(data: &[u8]) -> Result<Self, postcard::Error> {
        postcard::from_bytes(data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_message() -> Message {
        Message {
            task_id: "task-001".into(),
            sender: "ZLOM-SENDER".into(),
            target: "ZLOM-RECEIVER".into(),
            message_type: MessageType::Data,
            payload: b"test command".to_vec(),
            status: MessageStatus::Pending,
        }
    }

    #[test]
    fn message_serialization_roundtrip() {
        let original = test_message();
        let encoded = original.encode().unwrap();
        let decoded = Message::decode(&encoded).unwrap();
        assert_eq!(original, decoded);
    }

    #[test]
    fn session_frame_roundtrip() {
        let original = SessionFrame {
            session_nonce: [42u8; 32],
            sequence: 7,
            message: test_message(),
        };

        let encoded = original.encode().unwrap();
        let decoded = SessionFrame::decode(&encoded).unwrap();

        assert_eq!(original, decoded);
    }

    #[test]
    fn changing_nonce_changes_frame() {
        let first = SessionFrame {
            session_nonce: [1u8; 32],
            sequence: 1,
            message: test_message(),
        };

        let second = SessionFrame {
            session_nonce: [2u8; 32],
            sequence: 1,
            message: test_message(),
        };

        assert_ne!(first.encode().unwrap(), second.encode().unwrap());
    }

    #[test]
    fn invalid_data_is_rejected() {
        assert!(Message::decode(&[0xFF, 0xFF, 0xFF]).is_err());
        assert!(SessionFrame::decode(&[0xFF, 0xFF, 0xFF]).is_err());
    }
}
