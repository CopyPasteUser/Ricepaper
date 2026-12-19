//! Pure text logic: line endings, decoding, find/replace and recent files.
//! The editor buffer always holds LF-only text; the original line ending is
//! restored when saving.

/// Files above this size are refused instead of freezing the editor.
pub const MAX_FILE_BYTES: u64 = 50 * 1024 * 1024;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum LineEnding {
    #[default]
    Lf,
    Crlf,
}

impl LineEnding {
    pub fn label(self) -> &'static str {
        match self {
            Self::Lf => "Unix (LF)",
            Self::Crlf => "Windows (CRLF)",
        }
    }

    /// CRLF wins when at least half of all line breaks are CRLF.
    pub fn detect(text: &str) -> Self {
        let crlf = text.matches("\r\n").count();
        let total = text.matches('\n').count();
        if crlf > 0 && crlf * 2 >= total {
            Self::Crlf
        } else {
            Self::Lf
        }
    }

    /// Convert any mix of CRLF, CR and LF to LF.
    pub fn normalize(text: &str) -> String {
        if !text.contains('\r') {
            return text.to_owned();
        }
        text.replace("\r\n", "\n").replace('\r', "\n")
    }

    /// Convert LF-only text to this line ending for writing.
    pub fn apply(self, text: &str) -> String {
        match self {
            Self::Lf => text.to_owned(),
            Self::Crlf => text.replace('\n', "\r\n"),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Encoding {
    #[default]
    Utf8,
    Utf8Bom,
    Utf16Le,
    Utf16Be,
    /// Fallback for bytes that are not valid UTF-8 (read as ISO-8859-1).
    Latin1,
}

impl Encoding {
    pub fn label(self) -> &'static str {
        match self {
            Self::Utf8 => "UTF-8",
            Self::Utf8Bom => "UTF-8 with BOM",
            Self::Utf16Le => "UTF-16 LE",
            Self::Utf16Be => "UTF-16 BE",
            Self::Latin1 => "ANSI (Latin-1)",
        }
    }

    /// Encodings offered in the Save As dialog.
    pub const SAVE_CHOICES: [Self; 4] = [Self::Utf8, Self::Utf8Bom, Self::Utf16Le, Self::Latin1];

    /// Whether `text` can be stored in this encoding without loss.
    pub fn can_encode(self, text: &str) -> bool {
        self != Self::Latin1 || text.chars().all(|c| (c as u32) < 256)
    }
}

/// Local date and time, as Notepad's F5 inserts it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LocalTime {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
}

impl LocalTime {
    /// Parse `date +'%Y %m %d %H %M'` output.
    pub fn parse(s: &str) -> Option<Self> {
        let mut it = s.split_whitespace().map(str::parse::<i64>);
        let mut next = || it.next()?.ok();
        let (year, month, day, hour, minute) = (next()?, next()?, next()?, next()?, next()?);
        let valid =
            (1..=12).contains(&month) && (1..=31).contains(&day) && hour < 24 && minute < 60;
        valid.then_some(Self {
            year: year as i32,
            month: month as u32,
            day: day as u32,
            hour: hour as u32,
            minute: minute as u32,
        })
    }

    /// German: `14:05 19.12.2026`; English (US Notepad): `2:05 PM 12/19/2026`.
    pub fn notepad_format(self, german: bool) -> String {
        if german {
            format!(
                "{:02}:{:02} {:02}.{:02}.{}",
                self.hour, self.minute, self.day, self.month, self.year
            )
        } else {
            let (h12, ampm) = match self.hour {
                0 => (12, "AM"),
                h @ 1..=11 => (h, "AM"),
                12 => (12, "PM"),
                h => (h - 12, "PM"),
            };
            format!(
                "{h12}:{:02} {ampm} {}/{}/{}",
                self.minute, self.month, self.day, self.year
            )
        }
    }
}

pub struct Decoded {
    pub text: String,
    pub encoding: Encoding,
    pub line_ending: LineEnding,
}

/// Binary heuristic: a NUL byte in the first 8 KiB of a non UTF-16 file.
pub fn looks_binary(bytes: &[u8]) -> bool {
    if bytes.starts_with(&[0xFF, 0xFE]) || bytes.starts_with(&[0xFE, 0xFF]) {
        return false;
    }
    bytes.iter().take(8192).any(|b| *b == 0)
}

pub fn decode(bytes: &[u8]) -> Decoded {
    let (raw, encoding) = if let Some(rest) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        (
            String::from_utf8_lossy(rest).into_owned(),
            Encoding::Utf8Bom,
        )
    } else if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        (decode_utf16(rest, false), Encoding::Utf16Le)
    } else if let Some(rest) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        (decode_utf16(rest, true), Encoding::Utf16Be)
    } else {
        match std::str::from_utf8(bytes) {
            Ok(text) => (text.to_owned(), Encoding::Utf8),
            Err(_) => (
                bytes.iter().map(|b| char::from(*b)).collect(),
                Encoding::Latin1,
            ),
        }
    };
    let line_ending = LineEnding::detect(&raw);
    Decoded {
        text: LineEnding::normalize(&raw),
        encoding,
        line_ending,
    }
}

fn decode_utf16(bytes: &[u8], big_endian: bool) -> String {
    let units: Vec<u16> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| {
            if big_endian {
                u16::from_be_bytes(*pair)
            } else {
                u16::from_le_bytes(*pair)
            }
        })
        .collect();
    String::from_utf16_lossy(&units)
}

/// Encode text for writing. Latin-1 files that now contain characters outside
/// Latin-1 are written as UTF-8 instead of losing data; the returned encoding
/// is the one actually used.
pub fn encode(text: &str, encoding: Encoding) -> (Vec<u8>, Encoding) {
    match encoding {
        Encoding::Utf8 => (text.as_bytes().to_vec(), Encoding::Utf8),
        Encoding::Utf8Bom => {
            let mut out = vec![0xEF, 0xBB, 0xBF];
            out.extend_from_slice(text.as_bytes());
            (out, Encoding::Utf8Bom)
        }
        Encoding::Utf16Le | Encoding::Utf16Be => {
            let big = encoding == Encoding::Utf16Be;
            let mut out = if big {
                vec![0xFE, 0xFF]
            } else {
                vec![0xFF, 0xFE]
            };
            for unit in text.encode_utf16() {
                out.extend_from_slice(&if big {
                    unit.to_be_bytes()
                } else {
                    unit.to_le_bytes()
                });
            }
            (out, encoding)
        }
        Encoding::Latin1 => {
            if text.chars().all(|c| (c as u32) < 256) {
                (
                    text.chars().map(|c| c as u32 as u8).collect(),
                    Encoding::Latin1,
                )
            } else {
                (text.as_bytes().to_vec(), Encoding::Utf8)
            }
        }
    }
}

fn fold_eq(a: char, b: char, match_case: bool) -> bool {
    a == b || (!match_case && a.to_lowercase().eq(b.to_lowercase()))
}

/// All non-overlapping matches as char-index ranges `[start, end)`.
pub fn find_all(text: &str, query: &str, match_case: bool) -> Vec<(usize, usize)> {
    let needle: Vec<char> = query.chars().collect();
    if needle.is_empty() {
        return Vec::new();
    }
    let hay: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i + needle.len() <= hay.len() {
        if needle
            .iter()
            .zip(&hay[i..])
            .all(|(n, h)| fold_eq(*n, *h, match_case))
        {
            out.push((i, i + needle.len()));
            i += needle.len();
        } else {
            i += 1;
        }
    }
    out
}

/// Next match starting at or after `from` (char index), wrapping around.
pub fn find_next(text: &str, query: &str, from: usize, match_case: bool) -> Option<(usize, usize)> {
    let all = find_all(text, query, match_case);
    all.iter()
        .find(|(start, _)| *start >= from)
        .or_else(|| all.first())
        .copied()
}

/// Previous match ending at or before `before` (char index), wrapping around.
pub fn find_prev(
    text: &str,
    query: &str,
    before: usize,
    match_case: bool,
) -> Option<(usize, usize)> {
    let all = find_all(text, query, match_case);
    all.iter()
        .rev()
        .find(|(_, end)| *end <= before)
        .or_else(|| all.last())
        .copied()
}

fn char_range_to_bytes(text: &str, start: usize, end: usize) -> (usize, usize) {
    let mut indices = text.char_indices().map(|(i, _)| i).chain(Some(text.len()));
    let s = indices.clone().nth(start).unwrap_or(text.len());
    let e = indices.nth(end).unwrap_or(text.len());
    (s, e)
}

/// Replace one char range. Returns the new text.
pub fn replace_range(text: &str, start: usize, end: usize, with: &str) -> String {
    let (s, e) = char_range_to_bytes(text, start, end);
    format!("{}{}{}", &text[..s], with, &text[e..])
}

/// Replace every match; returns the new text and the number of replacements.
pub fn replace_all(text: &str, query: &str, with: &str, match_case: bool) -> (String, usize) {
    let matches = find_all(text, query, match_case);
    if matches.is_empty() {
        return (text.to_owned(), 0);
    }
    let mut out = String::with_capacity(text.len());
    let mut last_byte = 0;
    for (start, end) in &matches {
        let (s, e) = char_range_to_bytes(text, *start, *end);
        out.push_str(&text[last_byte..s]);
        out.push_str(with);
        last_byte = e;
    }
    out.push_str(&text[last_byte..]);
    (out, matches.len())
}

/// Char index of the start of 1-based `line`, clamped to the last line.
pub fn line_start(text: &str, line: usize) -> usize {
    if line <= 1 {
        return 0;
    }
    let mut current = 1;
    for (index, ch) in text.chars().enumerate() {
        if ch == '\n' {
            current += 1;
            if current == line {
                return index + 1;
            }
        }
    }
    let total = text.chars().count();
    total - text.chars().rev().take_while(|c| *c != '\n').count()
}

pub fn line_count(text: &str) -> usize {
    text.matches('\n').count() + 1
}

/// 1-based (line, column) of a char index.
pub fn line_col(text: &str, char_index: usize) -> (usize, usize) {
    let mut line = 1;
    let mut col = 1;
    for ch in text.chars().take(char_index) {
        if ch == '\n' {
            line += 1;
            col = 1;
        } else {
            col += 1;
        }
    }
    (line, col)
}

pub const MAX_RECENT: usize = 10;

/// Most-recent-first list of paths without duplicates, capped at 10.
pub fn push_recent(list: &mut Vec<String>, path: &str) {
    list.retain(|existing| existing != path);
    list.insert(0, path.to_owned());
    list.truncate(MAX_RECENT);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_and_preserves_line_endings() {
        assert_eq!(LineEnding::detect("a\r\nb\r\n"), LineEnding::Crlf);
        assert_eq!(LineEnding::detect("a\nb\n"), LineEnding::Lf);
        assert_eq!(LineEnding::detect("no break"), LineEnding::Lf);
        assert_eq!(LineEnding::detect("a\nb\nc\r\n"), LineEnding::Lf);
        let decoded = decode(b"one\r\ntwo\r\n");
        assert_eq!(decoded.text, "one\ntwo\n");
        assert_eq!(decoded.line_ending, LineEnding::Crlf);
        assert_eq!(decoded.line_ending.apply(&decoded.text), "one\r\ntwo\r\n");
        assert_eq!(LineEnding::normalize("a\rb\r\nc"), "a\nb\nc");
    }

    #[test]
    fn encoding_detection_with_fallback() {
        assert_eq!(decode("héllo".as_bytes()).encoding, Encoding::Utf8);
        assert_eq!(
            decode(&[0xEF, 0xBB, 0xBF, b'a']).encoding,
            Encoding::Utf8Bom
        );
        let latin = decode(&[b'c', b'a', b'f', 0xE9]);
        assert_eq!(latin.encoding, Encoding::Latin1);
        assert_eq!(latin.text, "café");
        let utf16 = decode(&[0xFF, 0xFE, b'h', 0, b'i', 0]);
        assert_eq!(
            (utf16.text.as_str(), utf16.encoding),
            ("hi", Encoding::Utf16Le)
        );
        assert_eq!(decode(&[0xFE, 0xFF, 0, b'h']).text, "h");
    }

    #[test]
    fn encode_round_trips_and_never_loses_data() {
        for bytes in [
            &b"plain"[..],
            &[0xEF, 0xBB, 0xBF, b'x'][..],
            &[0xFF, 0xFE, b'a', 0][..],
            &[b'c', 0xE9][..],
        ] {
            let decoded = decode(bytes);
            assert_eq!(encode(&decoded.text, decoded.encoding).0, bytes);
        }
        let (out, used) = encode("€", Encoding::Latin1);
        assert_eq!((out, used), ("€".as_bytes().to_vec(), Encoding::Utf8));
    }

    #[test]
    fn every_save_choice_round_trips() {
        let sample = "Grüße, café\nzweite Zeile\n";
        for encoding in Encoding::SAVE_CHOICES {
            assert!(encoding.can_encode(sample));
            let (bytes, used) = encode(sample, encoding);
            assert_eq!(used, encoding);
            let back = decode(&bytes);
            assert_eq!(back.text, sample, "{encoding:?}");
            assert_eq!(back.encoding, encoding, "{encoding:?}");
        }
        assert_eq!(
            encode("é", Encoding::Utf16Le).0,
            vec![0xFF, 0xFE, 0xE9, 0x00]
        );
        assert_eq!(encode("é", Encoding::Latin1).0, vec![0xE9]);
        assert_eq!(
            encode("é", Encoding::Utf8Bom).0,
            vec![0xEF, 0xBB, 0xBF, 0xC3, 0xA9]
        );
        assert!(!Encoding::Latin1.can_encode("€ und 漢"));
        assert!(Encoding::Utf16Le.can_encode("😀"));
        let (bytes, _) = encode("😀", Encoding::Utf16Le);
        assert_eq!(decode(&bytes).text, "😀");
    }

    #[test]
    fn time_date_formats() {
        let t = LocalTime::parse("2026 12 19 14 05\n").unwrap();
        assert_eq!(t.notepad_format(true), "14:05 19.12.2026");
        assert_eq!(t.notepad_format(false), "2:05 PM 12/19/2026");
        let midnight = LocalTime::parse("2026 01 02 00 07").unwrap();
        assert_eq!(midnight.notepad_format(false), "12:07 AM 1/2/2026");
        assert_eq!(LocalTime::parse("garbage"), None);
        assert_eq!(LocalTime::parse("2026 13 01 00 00"), None);
    }

    #[test]
    fn binary_detection() {
        assert!(looks_binary(&[b'a', 0, b'b']));
        assert!(!looks_binary(b"text"));
        assert!(!looks_binary(&[0xFF, 0xFE, b'a', 0]));
    }

    #[test]
    fn find_respects_case_and_wraps() {
        let text = "Foo foo FOO";
        assert_eq!(find_all(text, "foo", true), vec![(4, 7)]);
        assert_eq!(find_all(text, "foo", false).len(), 3);
        assert_eq!(find_next(text, "foo", 5, false), Some((8, 11)));
        assert_eq!(find_next(text, "foo", 9, false), Some((0, 3)));
        assert_eq!(find_prev(text, "foo", 4, false), Some((0, 3)));
        assert_eq!(find_prev(text, "foo", 0, false), Some((8, 11)));
        assert_eq!(find_next(text, "zzz", 0, false), None);
        assert_eq!(find_all(text, "", false), vec![]);
    }

    #[test]
    fn find_and_replace_handle_multibyte_text() {
        assert_eq!(find_all("äöü äöü", "öü", true), vec![(1, 3), (5, 7)]);
        let (out, n) = replace_all("äöü äöü", "ö", "oe", true);
        assert_eq!((out.as_str(), n), ("äoeü äoeü", 2));
        assert_eq!(replace_range("a€c", 1, 2, "bb"), "abbc");
    }

    #[test]
    fn replace_all_counts() {
        assert_eq!(
            replace_all("aaa", "a", "bb", true),
            ("bbbbbb".to_owned(), 3)
        );
        assert_eq!(
            replace_all("Ab ab", "ab", "x", false),
            ("x x".to_owned(), 2)
        );
        assert_eq!(
            replace_all("Ab ab", "ab", "x", true),
            ("Ab x".to_owned(), 1)
        );
        assert_eq!(replace_all("abc", "q", "x", true), ("abc".to_owned(), 0));
    }

    #[test]
    fn line_helpers() {
        let text = "ab\ncde\nf";
        assert_eq!(line_start(text, 1), 0);
        assert_eq!(line_start(text, 2), 3);
        assert_eq!(line_start(text, 3), 7);
        assert_eq!(line_start(text, 99), 7);
        assert_eq!(line_start(text, 0), 0);
        assert_eq!(line_start("a\n", 2), 2);
        assert_eq!(line_count(text), 3);
        assert_eq!(line_col(text, 0), (1, 1));
        assert_eq!(line_col(text, 4), (2, 2));
        assert_eq!(line_col(text, 7), (3, 1));
    }

    #[test]
    fn recent_files_dedupe_and_cap() {
        let mut list = Vec::new();
        for i in 0..15 {
            push_recent(&mut list, &format!("/f{i}"));
        }
        assert_eq!(list.len(), MAX_RECENT);
        assert_eq!(list[0], "/f14");
        push_recent(&mut list, "/f10");
        assert_eq!(list[0], "/f10");
        assert_eq!(list.iter().filter(|p| *p == "/f10").count(), 1);
        assert_eq!(list.len(), MAX_RECENT);
    }
}
