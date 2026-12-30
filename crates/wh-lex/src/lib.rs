//! Anti-corruption layer over rust-lang's own lexer (`rustc_lexer`, published
//! as `ra-ap-rustc_lexer`), so token boundaries agree with the compiler's.
use ra_ap_rustc_lexer::{tokenize, FrontmatterAllowed, LiteralKind, TokenKind};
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

fn class(kind: TokenKind, first: u8) -> Result<Option<Kind>, ()> {
    use TokenKind as T;
    let terminated = |ok: bool| if ok { Ok(()) } else { Err(()) };
    Ok(Some(match kind {
        T::Whitespace => return Ok(None),
        T::LineComment { .. } => Kind::Comment,
        T::BlockComment { terminated: t, .. } => {
            terminated(t)?;
            Kind::Comment
        }
        T::Ident | T::RawIdent | T::InvalidIdent | T::ForcedKeywordIdent => Kind::Ident,
        T::Lifetime { .. } | T::RawLifetime => Kind::Lifetime,
        T::Literal { kind, .. } => {
            use LiteralKind as L;
            match kind {
                L::Char { terminated: t }
                | L::Byte { terminated: t }
                | L::Str { terminated: t }
                | L::ByteStr { terminated: t }
                | L::CStr { terminated: t } => terminated(t)?,
                L::RawStr { n_hashes } | L::RawByteStr { n_hashes } | L::RawCStr { n_hashes } => {
                    terminated(n_hashes.is_some())?
                }
                L::Int { .. } | L::Float { .. } => {}
            }
            Kind::Literal
        }
        T::OpenParen | T::OpenBracket | T::OpenBrace => Kind::Open(first),
        T::CloseParen | T::CloseBracket | T::CloseBrace => Kind::Close(first),
        _ => Kind::Punct(first),
    }))
}

/// Splits `text` into tokens, skipping whitespace. Unterminated literals and
/// comments are errors.
pub fn lex(text: &str) -> Result<Vec<Token>, LexError> {
    let mut out = Vec::new();
    let mut start = 0;
    for t in tokenize(text, FrontmatterAllowed::No) {
        let end = start + t.len as usize;
        let first = text.as_bytes().get(start).copied().unwrap_or_default();
        if let Some(kind) = class(t.kind, first).map_err(|()| LexError(start))? {
            out.push(Token {
                kind,
                span: Span::new(start, end),
            });
        }
        start = end;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn braces_inside_literals_and_comments_are_hidden() {
        for s in [
            r#""{""#,
            "// {",
            "/* /* { */ } */",
            r##"r#"}"#"##,
            "'{'",
            "b'}'",
        ] {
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
