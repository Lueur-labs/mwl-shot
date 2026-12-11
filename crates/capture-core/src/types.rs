use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct Rect {
    pub x: i64,
    pub y: i64,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DisplayInfo {
    pub id: u32,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub is_main: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WindowInfo {
    pub id: u64,
    pub title: String,
    pub app: String,
    pub bounds: Rect,
}

#[derive(Debug, Clone, Default)]
pub struct CaptureOptions {
    pub output_dir: Option<String>,
    pub display_id: Option<u32>,
}

#[derive(Debug, Clone)]
pub struct CaptureResult {
    pub file_path: String,
    pub mime_type: String,
}
