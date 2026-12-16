pub mod catalog;
pub mod disk;
pub mod intent;
use std::{env, path::PathBuf};
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

pub fn simplify(text: &str) -> String {
    if text.is_ascii() {
        return text.to_ascii_lowercase();
    }
    text.nfd()
        .filter(|&c| !is_combining_mark(c))
        .flat_map(char::to_lowercase)
        .map(|c| if c == 'đ' { 'd' } else { c })
        .collect()
}
pub fn folder() -> PathBuf {
    if let Some(dir) = env::current_exe()
        .ok()
        .and_then(|e| e.parent().map(|d| d.to_owned()))
        && dir.join("portable.flag").is_file()
    {
        return dir.join("data");
    }
    PathBuf::from(env::var_os("LOCALAPPDATA").unwrap_or_default()).join("HuyHoangLuu/Jarvis")
}
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

#[derive(Clone, Debug)]
pub enum Target {
    Open(String),
    Copy(String),
    Command(&'static str),
    Mode(usize),
}
#[derive(Clone, Debug)]
pub struct Row {
    pub title: String,
    pub detail: String,
    pub symbol: usize,
    pub target: Target,
}
impl Row {
    pub fn link(title: &str, detail: &str, symbol: usize, url: &str) -> Self {
        Self {
            title: title.into(),
            detail: detail.into(),
            symbol,
            target: Target::Open(url.into()),
        }
    }
}
