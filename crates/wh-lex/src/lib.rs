//! A small Rust lexer: it only needs delimiters, identifiers and the extents of
//! literals and comments so that edits never split a token.
use wh_source::Span;

/// Token class.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Identifier or keyword.
    Ident,
    /// Number, string or character.
    Literal,
    /// Lifetime or label.
    Lifetime,
    /// Comment.
    Comment,
    /// Opening delimiter.
    Open(u8),
    /// Closing delimiter.
    Close(u8),
    /// Other punctuation byte.
    Punct(u8),
}

/// One token.
#[derive(Clone, Copy, Debug)]
pub struct Token {
    /// Class.
    pub kind: Kind,
    /// Extent.
    pub span: Span,
}

/// Lexing failure at an offset.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LexError(pub usize);

fn ident_start(c: u8) -> bool {
    c == b'_' || c.is_ascii_alphabetic() || c >= 0x80
}
fn ident_continue(c: u8) -> bool {
    ident_start(c) || c.is_ascii_digit()
}
fn word_end(b: &[u8], mut i: usize) -> usize {
    while i < b.len() && ident_continue(b[i]) {
        i += 1;
    }
    i
}

fn quoted(b: &[u8], mut i: usize, q: u8) -> Result<usize, LexError> {
    let start = i;
    i += 1;
    while i < b.len() {
        if b[i] == b'\\' {
            i += 2;
        } else if b[i] == q {
            return Ok(i + 1);
        } else {
            i += 1;
        }
    }
    Err(LexError(start))
}

fn raw_string(b: &[u8], i: usize) -> Option<Result<usize, LexError>> {
    let hashes = b[i..].iter().take_while(|&&c| c == b'#').count();
    let mut j = i + hashes;
    if b.get(j) != Some(&b'"') {
        return None;
    }
    j += 1;
    while j < b.len() {
        if b[j] == b'"' && b[j + 1..].iter().take_while(|&&c| c == b'#').count() >= hashes {
            return Some(Ok(j + 1 + hashes));
        }
        j += 1;
    }
    Some(Err(LexError(i)))
}

fn block_comment(b: &[u8], mut i: usize) -> Result<usize, LexError> {
    let start = i;
    let mut depth = 0usize;
    while i < b.len() {
        match (b[i], b.get(i + 1)) {
            (b'/', Some(b'*')) => {
                depth += 1;
                i += 2;
            }
            (b'*', Some(b'/')) => {
                depth -= 1;
                i += 2;
                if depth == 0 {
                    return Ok(i);
                }
            }
            _ => i += 1,
        }
    }
    Err(LexError(start))
}

/// Splits `text` into tokens, skipping whitespace.
pub fn lex(text: &str) -> Result<Vec<Token>, LexError> {
    let b = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        let start = i;
        let next = b.get(i + 1).copied();
        let kind = if c.is_ascii_whitespace() {
            i += 1;
            continue;
        } else if c == b'/' && next == Some(b'/') {
            while i < b.len() && b[i] != b'\n' {
                i += 1;
            }
            Kind::Comment
        } else if c == b'/' && next == Some(b'*') {
            i = block_comment(b, i)?;
            Kind::Comment
        } else if c == b'"' {
            i = quoted(b, i, b'"')?;
            Kind::Literal
        } else if c == b'\'' {
            // `'a` is a lifetime unless a quote closes it after one character.
            let width = text[i + 1..].chars().next().map_or(0, char::len_utf8);
            if next.is_some_and(ident_start) && b.get(i + 1 + width) != Some(&b'\'') {
                i = word_end(b, i + 1);
                Kind::Lifetime
            } else {
                i = quoted(b, i, b'\'')?;
                Kind::Literal
            }
        } else if c.is_ascii_digit() {
            while i < b.len() && (ident_continue(b[i]) || (b[i] == b'.' && b.get(i + 1).is_some_and(u8::is_ascii_digit))) {
                i += 1;
            }
            Kind::Literal
        } else if ident_start(c) {
            i = word_end(b, i);
            let word = &text[start..i];
            if matches!(word, "r" | "br" | "cr") && matches!(b.get(i), Some(b'"' | b'#')) {
                if let Some(end) = raw_string(b, i) {
                    i = end?;
                    Kind::Literal
                } else {
                    i = word_end(b, i + 1);
                    Kind::Ident
                }
            } else if matches!(word, "b" | "c") && matches!(b.get(i), Some(b'"' | b'\'')) {
                i = quoted(b, i, b[i])?;
                Kind::Literal
            } else {
                Kind::Ident
            }
        } else {
            i += 1;
            match c {
                b'(' | b'[' | b'{' => Kind::Open(c),
                b')' | b']' | b'}' => Kind::Close(c),
                _ => Kind::Punct(c),
            }
        };
        out.push(Token { kind, span: Span::new(start, i) });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn braces_inside_literals_and_comments_are_hidden() {
        for s in [r#""{""#, "// {", "/* /* { */ } */", r##"r#"}"#"##, "'{'", "b'}'"] {
            assert_eq!(lex(s).unwrap().len(), 1, "{s}");
        }
    }
    #[test]
    fn lifetimes_chars_and_raw_identifiers_differ() {
        assert_eq!(lex("'a").unwrap()[0].kind, Kind::Lifetime);
        assert_eq!(lex("'a'").unwrap()[0].kind, Kind::Literal);
        assert_eq!(lex("r#type").unwrap()[0].kind, Kind::Ident);
    }
    #[test]
    fn unterminated_input_is_an_error() {
        assert!(lex("\"abc").is_err());
        assert!(lex("/* x").is_err());
    }
}
