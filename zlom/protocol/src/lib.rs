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

impl Message {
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

    #[test]
    fn message_serialization_roundtrip() {
        let original = Message {
            task_id: "task-001".into(),
            sender: "ZLOM".into(),
            target: "COLA".into(),
            message_type: MessageType::Command,
            payload: b"test command".to_vec(),
            status: MessageStatus::Pending,
        };

        let encoded = original.encode().unwrap();
        let decoded = Message::decode(&encoded).unwrap();

        assert_eq!(original, decoded);
    }

    #[test]
    fn invalid_data_is_rejected() {
        assert!(Message::decode(&[0xFF, 0xFF, 0xFF]).is_err());
    }
}
