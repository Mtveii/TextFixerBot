use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::Mutex;

pub type PendingStore = Arc<Mutex<HashMap<u64, PendingValue>>>;

#[derive(Debug, Clone)]
pub struct PendingValue {
    pub text: String,
    pub context_text: Option<String>,
    pub reply_mode: bool,
    pub message_id: Option<i32>,
}

impl PendingValue {
    pub fn new(text: String) -> Self {
        Self {
            text,
            context_text: None,
            reply_mode: false,
            message_id: None,
        }
    }
}

pub async fn init_redis(_url: Option<&str>) -> Option<()> {
    let _ = _url;
    None
}
