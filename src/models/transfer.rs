use serde::{Deserialize, Serialize};

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct TransferMetadata {
    pub id: String, // hash or composite key
    pub name: String,
    pub size: u64,
    pub chunk_size: u64,
    pub total_chunks: u64,
    pub completed_chunks: Vec<u64>, // List of indices finished
}

impl TransferMetadata {
    pub fn new(file: &web_sys::File) -> Self {
        let chunk_size = 64 * 1024; // 64KB Chunks (WebRTC friendly)
        let total_chunks = (file.size() as u64 + chunk_size - 1) / chunk_size;
        Self {
            id: format!("{}-{}-{}", file.name(), file.size(), file.last_modified()),
            name: file.name(),
            size: file.size() as u64,
            chunk_size,
            total_chunks,
            completed_chunks: Vec::new(),
        }
    }
}
