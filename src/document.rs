//! One open tab: text buffer plus on-disk metadata and dirty tracking.
use crate::text::{self, Encoding, LineEnding, MAX_FILE_BYTES};
use std::{
    fs, io,
    path::{Path, PathBuf},
};

#[derive(Debug)]
pub enum OpenError {
    TooLarge(u64),
    Io(io::Error),
}

#[derive(Debug)]
pub struct Document {
    pub id: u64,
    pub path: Option<PathBuf>,
    pub text: String,
    pub line_ending: LineEnding,
    pub encoding: Encoding,
    dirty: bool,
    revision: u64,
}

impl Document {
    pub fn new(id: u64) -> Self {
        Self {
            id,
            path: None,
            text: String::new(),
            line_ending: LineEnding::default(),
            encoding: Encoding::Utf8,
            dirty: false,
            revision: 0,
        }
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    pub fn mark_edited(&mut self) {
        self.dirty = true;
        self.revision += 1;
    }

    /// Bumped on every edit; lets the UI cache per-text results.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn mark_clean(&mut self) {
        self.dirty = false;
    }

    /// Replace the whole text (replace-all, paste-over); marks the tab dirty.
    pub fn set_text(&mut self, text: String) {
        if text != self.text {
            self.text = text;
            self.mark_edited();
        }
    }

    pub fn title(&self) -> String {
        self.path.as_deref().and_then(Path::file_name).map_or_else(
            || "Untitled".to_owned(),
            |n| n.to_string_lossy().into_owned(),
        )
    }

    /// Size check before reading; the caller decides how to report it.
    pub fn check_size(path: &Path) -> Result<u64, OpenError> {
        let size = fs::metadata(path).map_err(OpenError::Io)?.len();
        if size > MAX_FILE_BYTES {
            Err(OpenError::TooLarge(size))
        } else {
            Ok(size)
        }
    }

    pub fn read_bytes(path: &Path) -> Result<Vec<u8>, OpenError> {
        Self::check_size(path)?;
        fs::read(path).map_err(OpenError::Io)
    }

    pub fn from_bytes(id: u64, path: PathBuf, bytes: &[u8]) -> Self {
        let decoded = text::decode(bytes);
        Self {
            id,
            path: Some(path),
            text: decoded.text,
            line_ending: decoded.line_ending,
            encoding: decoded.encoding,
            dirty: false,
            revision: 0,
        }
    }

    /// Write to `path` (atomically via a temp file) and adopt it.
    pub fn save_to(&mut self, path: &Path) -> io::Result<()> {
        let with_endings = self.line_ending.apply(&self.text);
        let (bytes, used) = text::encode(&with_endings, self.encoding);
        let temp = path.with_extension(format!(
            "{}.ricepaper-tmp",
            path.extension()
                .map(|e| e.to_string_lossy().into_owned())
                .unwrap_or_default()
        ));
        fs::write(&temp, &bytes)?;
        if let Ok(meta) = fs::metadata(path) {
            let _ = fs::set_permissions(&temp, meta.permissions());
        }
        if let Err(error) = fs::rename(&temp, path) {
            let _ = fs::remove_file(&temp);
            return Err(error);
        }
        self.encoding = used;
        self.path = Some(path.to_path_buf());
        self.dirty = false;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("ricepaper-test-{}-{name}", std::process::id()))
    }

    #[test]
    fn dirty_state_follows_edits_and_saves() {
        let mut doc = Document::new(1);
        assert!(!doc.is_dirty());
        doc.mark_edited();
        assert!(doc.is_dirty());
        let path = temp("dirty.txt");
        doc.save_to(&path).unwrap();
        assert!(!doc.is_dirty());
        doc.set_text("same".into());
        assert!(doc.is_dirty());
        doc.mark_clean();
        doc.set_text("same".into());
        assert!(!doc.is_dirty(), "identical text must not dirty the tab");
        assert_eq!(doc.title(), path.file_name().unwrap().to_string_lossy());
        let _ = fs::remove_file(path);
    }

    #[test]
    fn crlf_file_round_trips_unchanged() {
        let path = temp("crlf.txt");
        fs::write(&path, b"a\r\nb\r\n").unwrap();
        let bytes = Document::read_bytes(&path).unwrap();
        let mut doc = Document::from_bytes(2, path.clone(), &bytes);
        assert_eq!(doc.text, "a\nb\n");
        doc.set_text("a\nb\nc\n".into());
        doc.save_to(&path).unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"a\r\nb\r\nc\r\n");
        let _ = fs::remove_file(path);
    }

    #[test]
    fn large_files_are_refused() {
        let path = temp("big.bin");
        let file = fs::File::create(&path).unwrap();
        file.set_len(MAX_FILE_BYTES + 1).unwrap();
        assert!(matches!(
            Document::read_bytes(&path),
            Err(OpenError::TooLarge(_))
        ));
        let _ = fs::remove_file(path);
    }

    #[test]
    fn untitled_title() {
        assert_eq!(Document::new(0).title(), "Untitled");
    }
}
