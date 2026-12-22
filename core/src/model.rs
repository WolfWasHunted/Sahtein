use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum SourceKind {
    /// Pasted or hand-typed text.
    #[default]
    Text,
    /// Read from the post's description / caption / page metadata.
    Caption,
    /// Transcribed from the spoken audio of the video.
    Audio,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct Recipe {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub source_url: Option<String>,
    #[serde(default)]
    pub author: Option<String>,
    #[serde(default)]
    pub source: SourceKind,
    /// Lines starting with "# " are group headings (e.g. "# For the dough").
    pub ingredients: Vec<String>,
    pub steps: Vec<String>,
    /// Raw transcript, kept when the recipe came from audio.
    #[serde(default)]
    pub transcript: Option<String>,
    /// True when the structure is a best guess and worth a quick look.
    #[serde(default)]
    pub needs_review: bool,
    #[serde(default)]
    pub created_at: i64,
}

static COUNTER: AtomicU32 = AtomicU32::new(0);

pub fn new_id() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    format!("{:x}{:02x}", nanos, n & 0xff)
}

pub fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}
