//! Light syntax highlighting: a small hand-written scanner per format.
//! It only marks comments, strings, numbers, keywords and a few structural
//! elements; it is deliberately not a parser. Spans are byte ranges that
//! always fall on char boundaries (the scanner only splits at ASCII bytes).
use std::path::Path;

/// Texts above this size are never highlighted, to keep typing fast.
pub const MAX_HIGHLIGHT_BYTES: usize = 1_000_000;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Syntax {
    Markdown,
    Json,
    Toml,
    Shell,
    Python,
    Rust,
}

impl Syntax {
    pub fn label(self) -> &'static str {
        match self {
            Self::Markdown => "Markdown",
            Self::Json => "JSON",
            Self::Toml => "TOML",
            Self::Shell => "Shell",
            Self::Python => "Python",
            Self::Rust => "Rust",
        }
    }

    /// Detect from the file name. Plain `.txt` and unknown files get `None`.
    pub fn from_path(path: Option<&Path>) -> Option<Self> {
        let path = path?;
        let name = path.file_name()?.to_str()?.to_ascii_lowercase();
        if matches!(
            name.as_str(),
            ".bashrc" | ".profile" | ".bash_profile" | ".zshrc" | "pkgbuild"
        ) {
            return Some(Self::Shell);
        }
        if name == "cargo.lock" {
            return Some(Self::Toml);
        }
        let ext = name.rsplit_once('.')?.1;
        Some(match ext {
            "md" | "markdown" | "mdown" => Self::Markdown,
            "json" | "jsonc" | "geojson" => Self::Json,
            "toml" => Self::Toml,
            "sh" | "bash" | "zsh" | "ksh" => Self::Shell,
            "py" | "pyw" | "pyi" => Self::Python,
            "rs" => Self::Rust,
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Kind {
    Comment,
    String,
    Number,
    Keyword,
    /// Headings, TOML tables.
    Heading,
    /// JSON/TOML keys, shell variables.
    Key,
    /// Markdown emphasis.
    Emphasis,
    /// Markdown code spans and fenced blocks.
    Code,
    /// Markdown links.
    Link,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Span {
    pub start: usize,
    pub end: usize,
    pub kind: Kind,
}

/// Highlighted spans, sorted and non-overlapping. Empty for oversized text.
pub fn tokenize(text: &str, syntax: Syntax) -> Vec<Span> {
    if text.len() > MAX_HIGHLIGHT_BYTES {
        return Vec::new();
    }
    match syntax {
        Syntax::Markdown => markdown(text),
        Syntax::Json => json(text),
        other => code(text, other),
    }
}

fn is_ident(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b >= 0x80
}

const RUST_KW: &[&str] = &[
    "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum", "extern",
    "false", "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub",
    "ref", "return", "self", "Self", "static", "struct", "super", "trait", "true", "type",
    "unsafe", "use", "where", "while",
];
const PYTHON_KW: &[&str] = &[
    "False", "None", "True", "and", "as", "assert", "async", "await", "break", "class", "continue",
    "def", "del", "elif", "else", "except", "finally", "for", "from", "global", "if", "import",
    "in", "is", "lambda", "nonlocal", "not", "or", "pass", "raise", "return", "try", "while",
    "with", "yield", "self",
];
const SHELL_KW: &[&str] = &[
    "if", "then", "else", "elif", "fi", "for", "while", "until", "do", "done", "case", "esac",
    "function", "in", "return", "export", "local", "readonly", "set", "unset", "shift", "exit",
    "source", "echo", "printf", "cd", "test",
];
const TOML_KW: &[&str] = &["true", "false", "inf", "nan"];

fn push(out: &mut Vec<Span>, start: usize, end: usize, kind: Kind) {
    if end > start {
        out.push(Span { start, end, kind });
    }
}

/// Scan a quoted string starting at `i` (on the opening quote); returns the
/// index after the closing quote (or end of line/text when unterminated).
fn string_end(bytes: &[u8], i: usize, quote: &[u8], escapes: bool, multiline: bool) -> usize {
    let mut j = i + quote.len();
    while j < bytes.len() {
        if escapes && bytes[j] == b'\\' {
            j += 2;
            continue;
        }
        if bytes[j..].starts_with(quote) {
            return j + quote.len();
        }
        if bytes[j] == b'\n' && !multiline {
            return j;
        }
        j += 1;
    }
    bytes.len()
}

fn number_end(bytes: &[u8], i: usize) -> usize {
    let mut j = i;
    while j < bytes.len()
        && (bytes[j].is_ascii_alphanumeric() || bytes[j] == b'_' || bytes[j] == b'.')
    {
        // Stop at "1..2" ranges.
        if bytes[j] == b'.' && bytes.get(j + 1) == Some(&b'.') {
            break;
        }
        j += 1;
    }
    j
}

/// Shared scanner for Rust, Python, Shell and TOML.
fn code(text: &str, syntax: Syntax) -> Vec<Span> {
    let bytes = text.as_bytes();
    let keywords = match syntax {
        Syntax::Rust => RUST_KW,
        Syntax::Python => PYTHON_KW,
        Syntax::Shell => SHELL_KW,
        _ => TOML_KW,
    };
    let hash_comments = syntax != Syntax::Rust;
    let mut out = Vec::new();
    let mut i = 0;
    let mut line_start = true;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'\n' {
            line_start = true;
            i += 1;
            continue;
        }
        if b == b' ' || b == b'\t' {
            i += 1;
            continue;
        }
        let at_line_start = std::mem::replace(&mut line_start, false);
        let prev = if i > 0 { bytes[i - 1] } else { b' ' };
        // Comments.
        let comment_here = if hash_comments {
            // In shell, `#` only starts a comment at the beginning of a word.
            b == b'#' && (syntax != Syntax::Shell || !is_ident(prev) && prev != b'$')
        } else {
            bytes[i..].starts_with(b"//")
        };
        if comment_here {
            let end = text[i..].find('\n').map_or(bytes.len(), |n| i + n);
            push(&mut out, i, end, Kind::Comment);
            i = end;
            continue;
        }
        if syntax == Syntax::Rust && bytes[i..].starts_with(b"/*") {
            let end = text[i + 2..]
                .find("*/")
                .map_or(bytes.len(), |n| i + 2 + n + 2);
            push(&mut out, i, end, Kind::Comment);
            i = end;
            continue;
        }
        // TOML tables and keys.
        if syntax == Syntax::Toml && at_line_start {
            if b == b'[' {
                let end = text[i..].find('\n').map_or(bytes.len(), |n| i + n);
                let close = text[i..end].rfind(']').map_or(end, |n| i + n + 1);
                push(&mut out, i, close, Kind::Heading);
                i = close;
                continue;
            }
            let line_end = text[i..].find('\n').map_or(bytes.len(), |n| i + n);
            if let Some(eq) = text[i..line_end].find('=') {
                let key = text[i..i + eq].trim_end();
                if !key.is_empty() && !key.starts_with(['"', '\'']) {
                    push(&mut out, i, i + key.len(), Kind::Key);
                    i += key.len();
                    continue;
                }
            }
        }
        // Strings.
        let triple = matches!(syntax, Syntax::Python | Syntax::Toml)
            && (bytes[i..].starts_with(b"\"\"\"") || bytes[i..].starts_with(b"'''"));
        if triple {
            let quote = &bytes[i..i + 3];
            let escapes = quote[0] == b'"' || syntax == Syntax::Python;
            let end = string_end(bytes, i, quote, escapes, true);
            push(&mut out, i, end, Kind::String);
            i = end;
            continue;
        }
        if b == b'"' {
            let multiline = matches!(syntax, Syntax::Rust | Syntax::Shell);
            let end = string_end(bytes, i, b"\"", true, multiline);
            push(&mut out, i, end, Kind::String);
            i = end;
            continue;
        }
        if b == b'\'' {
            if syntax == Syntax::Rust {
                // Char literal ('a', '\n', '\u{..}') versus lifetime ('a).
                let end = string_end(bytes, i, b"'", true, false);
                let closed = end >= i + 2 && bytes[end - 1] == b'\'';
                let is_char = closed && {
                    let inner = &text[i + 1..end - 1];
                    inner.chars().count() == 1 || inner.starts_with('\\')
                };
                if is_char {
                    push(&mut out, i, end, Kind::String);
                    i = end;
                } else {
                    i += 1;
                }
                continue;
            }
            let escapes = syntax == Syntax::Python;
            let multiline = syntax == Syntax::Shell;
            let end = string_end(bytes, i, b"'", escapes, multiline);
            push(&mut out, i, end, Kind::String);
            i = end;
            continue;
        }
        // Shell variables.
        if syntax == Syntax::Shell && b == b'$' {
            let end = if bytes.get(i + 1) == Some(&b'{') {
                text[i..].find('}').map_or(bytes.len(), |n| i + n + 1)
            } else {
                let mut j = i + 1;
                while j < bytes.len()
                    && (is_ident(bytes[j]) || (j == i + 1 && b"#?@*!$-".contains(&bytes[j])))
                {
                    j += 1;
                }
                j
            };
            push(&mut out, i, end.max(i + 1), Kind::Key);
            i = end.max(i + 1);
            continue;
        }
        // Python decorators and Rust attributes.
        if (syntax == Syntax::Python && b == b'@' && at_line_start)
            || (syntax == Syntax::Rust
                && b == b'#'
                && matches!(bytes.get(i + 1), Some(b'[' | b'!')))
        {
            let end = text[i..].find('\n').map_or(bytes.len(), |n| i + n);
            push(&mut out, i, end, Kind::Heading);
            i = end;
            continue;
        }
        // Numbers.
        if b.is_ascii_digit() && !is_ident(prev) {
            let end = number_end(bytes, i);
            push(&mut out, i, end, Kind::Number);
            i = end;
            continue;
        }
        // Words: keywords, Rust macros.
        if is_ident(b) {
            let mut j = i;
            while j < bytes.len()
                && (is_ident(bytes[j]) || (syntax == Syntax::Shell && bytes[j] == b'-'))
            {
                j += 1;
            }
            let word = &text[i..j];
            let standalone = prev != b'.' && (syntax != Syntax::Shell || prev != b'-');
            if standalone && keywords.contains(&word) {
                push(&mut out, i, j, Kind::Keyword);
            } else if syntax == Syntax::Rust
                && bytes.get(j) == Some(&b'!')
                && bytes.get(j + 1) != Some(&b'=')
            {
                push(&mut out, i, j + 1, Kind::Keyword);
                j += 1;
            }
            i = j;
            continue;
        }
        i += 1;
    }
    out
}

fn json(text: &str) -> Vec<Span> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'"' {
            let end = string_end(bytes, i, b"\"", true, false);
            let after = text[end..].trim_start();
            let kind = if after.starts_with(':') {
                Kind::Key
            } else {
                Kind::String
            };
            push(&mut out, i, end, kind);
            i = end;
        } else if bytes[i..].starts_with(b"//") {
            // JSONC comments.
            let end = text[i..].find('\n').map_or(bytes.len(), |n| i + n);
            push(&mut out, i, end, Kind::Comment);
            i = end;
        } else if b == b'-' || b.is_ascii_digit() {
            let mut j = i + 1;
            while j < bytes.len() && (bytes[j].is_ascii_digit() || b".eE+-".contains(&bytes[j])) {
                j += 1;
            }
            push(&mut out, i, j, Kind::Number);
            i = j;
        } else if b.is_ascii_alphabetic() {
            let mut j = i;
            while j < bytes.len() && bytes[j].is_ascii_alphabetic() {
                j += 1;
            }
            if matches!(&text[i..j], "true" | "false" | "null") {
                push(&mut out, i, j, Kind::Keyword);
            }
            i = j;
        } else {
            i += 1;
        }
    }
    out
}

fn markdown(text: &str) -> Vec<Span> {
    let mut out = Vec::new();
    let mut in_fence = false;
    let mut offset = 0;
    for line in text.split_inclusive('\n') {
        let start = offset;
        offset += line.len();
        let content = line.trim_end_matches('\n');
        let end = start + content.len();
        let trimmed = content.trim_start();
        let indent = content.len() - trimmed.len();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            in_fence = !in_fence;
            push(&mut out, start, end, Kind::Code);
            continue;
        }
        if in_fence {
            push(&mut out, start, end, Kind::Code);
            continue;
        }
        if trimmed.starts_with('#') && trimmed.trim_start_matches('#').starts_with([' ', '\t'])
            || trimmed.chars().all(|c| c == '#') && !trimmed.is_empty()
        {
            push(&mut out, start, end, Kind::Heading);
            continue;
        }
        if trimmed.starts_with('>') {
            push(&mut out, start, end, Kind::Comment);
            continue;
        }
        let mut pos = start + indent;
        let list_marker = ["- ", "* ", "+ "].iter().find(|m| trimmed.starts_with(**m));
        if let Some(marker) = list_marker {
            push(&mut out, pos, pos + 1, Kind::Keyword);
            pos += marker.len();
        } else {
            let digits = trimmed.bytes().take_while(u8::is_ascii_digit).count();
            if digits > 0 && trimmed[digits..].starts_with(". ") {
                push(&mut out, pos, pos + digits + 1, Kind::Keyword);
                pos += digits + 2;
            }
        }
        markdown_inline(text, pos, end, &mut out);
    }
    out
}

fn markdown_inline(text: &str, from: usize, to: usize, out: &mut Vec<Span>) {
    let bytes = text.as_bytes();
    let mut i = from;
    while i < to {
        let b = bytes[i];
        let rest = &text[i..to];
        if b == b'`' {
            if let Some(n) = rest[1..].find('`') {
                push(out, i, i + n + 2, Kind::Code);
                i += n + 2;
                continue;
            }
        } else if b == b'*' || b == b'_' {
            let double = rest.len() > 1 && bytes[i + 1] == b;
            let marker = if double { &rest[..2] } else { &rest[..1] };
            let body = &rest[marker.len()..];
            if !body.starts_with(' ')
                && let Some(n) = body.find(marker)
                && n > 0
            {
                let end = i + marker.len() * 2 + n;
                push(out, i, end, Kind::Emphasis);
                i = end;
                continue;
            }
        } else if b == b'['
            && let Some(close) = rest.find("](")
            && let Some(paren) = rest[close..].find(')')
        {
            let end = i + close + paren + 1;
            push(out, i, end, Kind::Link);
            i = end;
            continue;
        }
        i += text[i..].chars().next().map_or(1, char::len_utf8);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(text: &str, syntax: Syntax) -> Vec<(&str, Kind)> {
        tokenize(text, syntax)
            .into_iter()
            .map(|s| (&text[s.start..s.end], s.kind))
            .collect()
    }

    #[test]
    fn detects_formats_and_leaves_txt_plain() {
        let syn = |p: &str| Syntax::from_path(Some(Path::new(p)));
        assert_eq!(syn("/a/README.md"), Some(Syntax::Markdown));
        assert_eq!(syn("x.JSON"), Some(Syntax::Json));
        assert_eq!(syn("Cargo.toml"), Some(Syntax::Toml));
        assert_eq!(syn("run.sh"), Some(Syntax::Shell));
        assert_eq!(syn(".bashrc"), Some(Syntax::Shell));
        assert_eq!(syn("app.py"), Some(Syntax::Python));
        assert_eq!(syn("main.rs"), Some(Syntax::Rust));
        assert_eq!(syn("notes.txt"), None);
        assert_eq!(syn("Makefile"), None);
        assert_eq!(Syntax::from_path(None), None);
    }

    #[test]
    fn rust_tokens() {
        let got = kinds(
            "// hi\nfn main() { let s = \"a\\\"b\"; 42; 'x'; println!(); }",
            Syntax::Rust,
        );
        assert!(got.contains(&("// hi", Kind::Comment)));
        assert!(got.contains(&("fn", Kind::Keyword)));
        assert!(got.contains(&("let", Kind::Keyword)));
        assert!(got.contains(&("\"a\\\"b\"", Kind::String)));
        assert!(got.contains(&("42", Kind::Number)));
        assert!(got.contains(&("'x'", Kind::String)));
        assert!(got.contains(&("println!", Kind::Keyword)));
        assert!(!got.iter().any(|(t, _)| *t == "main"));
        // Lifetimes are not strings.
        let life = kinds("fn f<'a>(x: &'a str) {}", Syntax::Rust);
        assert!(!life.iter().any(|(_, k)| *k == Kind::String), "{life:?}");
        assert!(kinds("/* a\nb */ x", Syntax::Rust).contains(&("/* a\nb */", Kind::Comment)));
    }

    #[test]
    fn python_and_shell_tokens() {
        let py = kinds(
            "def f():\n    \"\"\"doc\nmore\"\"\"\n    return 1 # c\n",
            Syntax::Python,
        );
        assert!(py.contains(&("def", Kind::Keyword)));
        assert!(py.contains(&("\"\"\"doc\nmore\"\"\"", Kind::String)));
        assert!(py.contains(&("# c", Kind::Comment)));
        let sh = kinds(
            "if [ \"$x\" ]; then echo ${HOME} $#; fi # end\nurl=a#b",
            Syntax::Shell,
        );
        assert!(sh.contains(&("if", Kind::Keyword)));
        assert!(sh.contains(&("${HOME}", Kind::Key)));
        assert!(sh.contains(&("$#", Kind::Key)));
        assert!(sh.contains(&("# end", Kind::Comment)));
        assert!(!sh.iter().any(|(t, _)| *t == "#b"), "{sh:?}");
    }

    #[test]
    fn json_and_toml_tokens() {
        let js = kinds(
            "{\"name\": \"x\", \"n\": -1.5e3, \"ok\": true, \"z\": null}",
            Syntax::Json,
        );
        assert!(js.contains(&("\"name\"", Kind::Key)));
        assert!(js.contains(&("\"x\"", Kind::String)));
        assert!(js.contains(&("-1.5e3", Kind::Number)));
        assert!(js.contains(&("true", Kind::Keyword)));
        assert!(js.contains(&("null", Kind::Keyword)));
        let toml = kinds(
            "[package]\nname = \"rp\" # c\nversion = 2\nok = true\n",
            Syntax::Toml,
        );
        assert!(toml.contains(&("[package]", Kind::Heading)));
        assert!(toml.contains(&("name", Kind::Key)));
        assert!(toml.contains(&("\"rp\"", Kind::String)));
        assert!(toml.contains(&("# c", Kind::Comment)));
        assert!(toml.contains(&("2", Kind::Number)));
        assert!(toml.contains(&("true", Kind::Keyword)));
    }

    #[test]
    fn markdown_tokens() {
        let md = kinds(
            "# Title\n- item with `code` and **bold**\n```\nlet x;\n```\n> quote\n[a](b)",
            Syntax::Markdown,
        );
        assert!(md.contains(&("# Title", Kind::Heading)));
        assert!(md.contains(&("-", Kind::Keyword)));
        assert!(md.contains(&("`code`", Kind::Code)));
        assert!(md.contains(&("**bold**", Kind::Emphasis)));
        assert!(md.contains(&("let x;", Kind::Code)));
        assert!(md.contains(&("> quote", Kind::Comment)));
        assert!(md.contains(&("[a](b)", Kind::Link)));
        assert!(
            !kinds("#hashtag", Syntax::Markdown)
                .iter()
                .any(|(_, k)| *k == Kind::Heading)
        );
    }

    #[test]
    fn spans_are_sorted_on_char_boundaries_and_big_text_is_skipped() {
        let text = "ä = \"ö\" # ü\n[ß]\nkey = 'é'\n";
        for syntax in [
            Syntax::Toml,
            Syntax::Python,
            Syntax::Shell,
            Syntax::Rust,
            Syntax::Markdown,
            Syntax::Json,
        ] {
            let spans = tokenize(text, syntax);
            let mut last = 0;
            for s in &spans {
                assert!(s.start >= last && s.end > s.start, "{syntax:?} {spans:?}");
                assert!(text.is_char_boundary(s.start) && text.is_char_boundary(s.end));
                last = s.end;
            }
        }
        let big = "x = 1\n".repeat(MAX_HIGHLIGHT_BYTES / 6 + 1);
        assert!(tokenize(&big, Syntax::Toml).is_empty());
        // Unterminated strings do not panic.
        for syntax in [
            Syntax::Toml,
            Syntax::Python,
            Syntax::Shell,
            Syntax::Rust,
            Syntax::Json,
        ] {
            let _ = tokenize("\"open", syntax);
            let _ = tokenize("'", syntax);
            let _ = tokenize("'''", syntax);
        }
    }
}
