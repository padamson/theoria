//! Lightweight Rust syntax highlighter for the gallery's "Show code" view.
//!
//! Splits classification ([`tokenize`]) from HTML rendering ([`to_html`]) so
//! each decision is tested directly and rendered spans use theoria's own
//! `theoria-hl-*` classes.

/// Semantic class of a highlighted Rust token.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TokenKind {
    Plain,
    Keyword,
    Type,
    Macro,
    String,
    Number,
    Comment,
    Lifetime,
    Attribute,
}

impl TokenKind {
    /// Every highlighted kind in display order, for stylesheet checks.
    #[cfg(test)]
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) const HIGHLIGHTED: &[Self] = &[
        Self::Keyword,
        Self::Type,
        Self::Macro,
        Self::String,
        Self::Number,
        Self::Comment,
        Self::Lifetime,
        Self::Attribute,
    ];

    /// CSS class for this token kind, or `None` for plain text.
    pub(crate) const fn class(self) -> Option<&'static str> {
        match self {
            Self::Plain => None,
            Self::Keyword => Some("theoria-hl-kw"),
            Self::Type => Some("theoria-hl-type"),
            Self::Macro => Some("theoria-hl-macro"),
            Self::String => Some("theoria-hl-str"),
            Self::Number => Some("theoria-hl-num"),
            Self::Comment => Some("theoria-hl-cmt"),
            Self::Lifetime => Some("theoria-hl-lt"),
            Self::Attribute => Some("theoria-hl-attr"),
        }
    }
}

/// One slice of the input source tagged with its [`TokenKind`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Token<'a> {
    pub(crate) kind: TokenKind,
    pub(crate) text: &'a str,
}

/// Split Rust source into lossless tokens whose texts concatenate back to `source`.
pub(crate) fn tokenize(source: &str) -> Vec<Token<'_>> {
    let mut tokens = Vec::new();
    let mut rest = source;
    while let Some(ch) = rest.chars().next() {
        let (kind, len) = scan_token(rest, ch);
        // Always advance by at least the first character so a broken scanner
        // branch cannot spin the loop.
        let step = len.max(ch.len_utf8());
        let (text, tail) = rest.split_at(step);
        tokens.push(Token { kind, text });
        rest = tail;
    }
    tokens
}

/// Highlight Rust source into HTML with `theoria-hl-*` spans.
pub(crate) fn to_html(source: &str) -> String {
    let mut out = String::with_capacity(source.len());
    for token in tokenize(source) {
        if let Some(cls) = token.kind.class() {
            out.push_str("<span class=\"");
            out.push_str(cls);
            out.push_str("\">");
            push_escaped(&mut out, token.text);
            out.push_str("</span>");
        } else {
            push_escaped(&mut out, token.text);
        }
    }
    out
}

fn scan_token(rest: &str, ch: char) -> (TokenKind, usize) {
    if rest.starts_with("//") {
        let len = rest.find('\n').unwrap_or(rest.len());
        return (TokenKind::Comment, len);
    }
    if rest.starts_with("/*") {
        return (TokenKind::Comment, scan_block_comment(rest));
    }
    if rest.starts_with("#[") || rest.starts_with("#![") {
        return (TokenKind::Attribute, scan_attribute(rest));
    }
    if let Some(len) = scan_string_or_char(rest, ch) {
        return (TokenKind::String, len);
    }
    if ch == '\''
        && let Some(next) = rest[1..].chars().next()
        && is_ident_start(next)
    {
        return (TokenKind::Lifetime, 1 + scan_ident(&rest[1..]));
    }
    if ch.is_ascii_digit() {
        return (TokenKind::Number, scan_number(rest));
    }
    if is_ident_start(ch) {
        let len = scan_ident(rest);
        let ident = &rest[..len];
        if rest[len..].starts_with('!') && !rest[len..].starts_with("!=") {
            return (TokenKind::Macro, len + 1);
        }
        if is_keyword(ident) {
            return (TokenKind::Keyword, len);
        }
        if is_pascal_case(ident) || is_primitive_type(ident) {
            return (TokenKind::Type, len);
        }
        return (TokenKind::Plain, len);
    }
    (TokenKind::Plain, ch.len_utf8())
}

fn scan_string_or_char(rest: &str, ch: char) -> Option<usize> {
    if let Some(len) = scan_raw_string(rest) {
        return Some(len);
    }
    if ch == '"' {
        return Some(scan_quoted(rest, 1));
    }
    if rest.starts_with("b\"") || rest.starts_with("c\"") {
        return Some(scan_quoted(rest, 2));
    }
    if rest.starts_with("b'")
        && let Some(len) = scan_char_literal(&rest[1..])
    {
        return Some(1 + len);
    }
    if ch == '\'' {
        return scan_char_literal(rest);
    }
    None
}

fn scan_block_comment(rest: &str) -> usize {
    let mut chars = rest[2..].char_indices().peekable();
    let mut depth = 1usize;
    while let Some((_, ch)) = chars.next() {
        if ch == '/' && chars.peek().is_some_and(|&(_, next)| next == '*') {
            chars.next();
            depth += 1;
        } else if ch == '*'
            && let Some(&(slash_i, '/')) = chars.peek()
        {
            chars.next();
            depth -= 1;
            if depth == 0 {
                return 2 + slash_i + 1;
            }
        }
    }
    rest.len()
}

fn scan_attribute(rest: &str) -> usize {
    let prefix = if rest.starts_with("#![") { 3 } else { 2 };
    let mut depth = 1usize;
    let mut skip_until = prefix;
    for (offset, ch) in rest[prefix..].char_indices() {
        let pos = prefix + offset;
        if pos < skip_until {
            continue;
        }
        if let Some(len) = scan_string_or_char(&rest[pos..], ch) {
            skip_until = pos + len;
            continue;
        }
        match ch {
            '[' => depth += 1,
            ']' => {
                depth -= 1;
                if depth == 0 {
                    return pos + 1;
                }
            }
            _ => {}
        }
    }
    rest.len()
}

fn scan_raw_string(rest: &str) -> Option<usize> {
    let after_prefix = rest
        .strip_prefix("br")
        .or_else(|| rest.strip_prefix("cr"))
        .or_else(|| rest.strip_prefix('r'))?;
    let hashes = after_prefix.bytes().take_while(|&b| b == b'#').count();
    let body = after_prefix[hashes..].strip_prefix('"')?;
    let prefix_len = rest.len() - body.len();
    for (i, b) in body.bytes().enumerate() {
        if b == b'"'
            && body.as_bytes()[i + 1..]
                .get(..hashes)
                .is_some_and(|s| s.iter().all(|&h| h == b'#'))
        {
            return Some(prefix_len + i + 1 + hashes);
        }
    }
    Some(rest.len())
}

fn scan_quoted(rest: &str, start: usize) -> usize {
    let mut escaped = false;
    for (i, ch) in rest[start..].char_indices() {
        if escaped {
            escaped = false;
        } else if ch == '\\' {
            escaped = true;
        } else if ch == '"' {
            return start + i + 1;
        }
    }
    rest.len()
}

fn scan_char_literal(rest: &str) -> Option<usize> {
    let body = rest.strip_prefix('\'')?;
    if let Some(after_slash) = body.strip_prefix('\\') {
        for (i, ch) in after_slash.char_indices() {
            if ch == '\n' {
                return None;
            }
            if ch == '\'' && i > 0 {
                return Some(2 + i + 1);
            }
        }
        return None;
    }
    let ch = body.chars().next()?;
    if ch == '\'' || ch == '\n' {
        return None;
    }
    let after = &body[ch.len_utf8()..];
    after.starts_with('\'').then_some(1 + ch.len_utf8() + 1)
}

fn scan_number(rest: &str) -> usize {
    let is_hex = rest.starts_with("0x") || rest.starts_with("0X");
    let bytes = rest.as_bytes();
    let mut end = 1;
    let mut iter = bytes.iter().copied().enumerate().skip(1).peekable();
    while let Some((i, b)) = iter.next() {
        if b.is_ascii_alphanumeric() || b == b'_' {
            end = i + 1;
            if !is_hex
                && (b == b'e' || b == b'E')
                && iter
                    .peek()
                    .is_some_and(|&(_, sign)| sign == b'+' || sign == b'-')
                && bytes.get(i + 2).is_some_and(u8::is_ascii_digit)
            {
                iter.next();
            }
        } else if b == b'.' && iter.peek().is_some_and(|&(_, next)| next.is_ascii_digit()) {
            // The peeked digit advances `end` on the next iteration.
        } else {
            break;
        }
    }
    end
}

fn scan_ident(rest: &str) -> usize {
    rest.bytes()
        .take_while(|b| b.is_ascii_alphanumeric() || *b == b'_')
        .count()
}

const fn is_ident_start(ch: char) -> bool {
    ch.is_ascii_alphabetic() || ch == '_'
}

fn is_pascal_case(ident: &str) -> bool {
    ident.as_bytes().first().is_some_and(u8::is_ascii_uppercase)
        && ident.bytes().any(|b| b.is_ascii_lowercase())
}

fn is_primitive_type(ident: &str) -> bool {
    matches!(
        ident,
        "bool"
            | "char"
            | "str"
            | "i8"
            | "i16"
            | "i32"
            | "i64"
            | "i128"
            | "isize"
            | "u8"
            | "u16"
            | "u32"
            | "u64"
            | "u128"
            | "usize"
            | "f32"
            | "f64"
    )
}

fn is_keyword(ident: &str) -> bool {
    matches!(
        ident,
        "as" | "async"
            | "await"
            | "break"
            | "const"
            | "continue"
            | "crate"
            | "dyn"
            | "else"
            | "enum"
            | "extern"
            | "false"
            | "fn"
            | "for"
            | "if"
            | "impl"
            | "in"
            | "let"
            | "loop"
            | "match"
            | "mod"
            | "move"
            | "mut"
            | "pub"
            | "ref"
            | "return"
            | "self"
            | "Self"
            | "static"
            | "struct"
            | "super"
            | "trait"
            | "true"
            | "type"
            | "unsafe"
            | "use"
            | "where"
            | "while"
    )
}

fn push_escaped(out: &mut String, text: &str) {
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            _ => out.push(ch),
        }
    }
}

#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
#[path = "highlight.native.tests.rs"]
mod tests;
