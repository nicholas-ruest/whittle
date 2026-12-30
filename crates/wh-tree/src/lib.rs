//! Syntax context: nested removable units (items, members, statements). This is
//! a heuristic splitter, not a parser; the compiler rejects wrong boundaries.
use wh_lex::{lex, Kind, LexError, Token};
use wh_source::Span;

/// Unit category.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnitKind {
    /// Item.
    Item,
    /// Field, variant or match arm.
    Member,
    /// Statement.
    Statement,
}

/// A removable piece of source.
#[derive(Clone, Debug)]
pub struct Unit {
    /// Extent including attributes and separator.
    pub span: Span,
    /// Category.
    pub kind: UnitKind,
    /// Declared name, if any.
    pub name: Option<String>,
    /// Nesting depth.
    pub depth: usize,
    /// Interior of a `fn` body.
    pub body: Option<Span>,
}

fn matching(tokens: &[Token], open: usize) -> usize {
    let mut depth = 0usize;
    for (i, t) in tokens.iter().enumerate().skip(open) {
        match t.kind {
            Kind::Open(_) => depth += 1,
            Kind::Close(_) => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return i;
                }
            }
            _ => {}
        }
    }
    tokens.len().saturating_sub(1)
}

/// Deepest brace nesting that is split further.
const MAX_DEPTH: usize = 16;

struct Walker<'a> {
    text: &'a str,
    tokens: Vec<Token>,
    units: Vec<Unit>,
}

impl Walker<'_> {
    fn word(&self, i: usize) -> &str {
        self.tokens
            .get(i)
            .map_or("", |t| &self.text[t.span.start..t.span.end])
    }

    fn walk(&mut self, from: usize, to: usize, mode: UnitKind, depth: usize) {
        let mut i = from;
        while i < to {
            let first = i;
            let mut keyword = String::new();
            let mut name = None;
            let mut brace: Option<(usize, usize)> = None;
            while i < to {
                let t = self.tokens[i];
                match t.kind {
                    Kind::Open(c) => {
                        let close = matching(&self.tokens, i).min(to - 1);
                        if c == b'{' {
                            brace = Some((i, close));
                        }
                        i = close + 1;
                        if c == b'{' && self.ends_after_brace(i, to, mode, &keyword) {
                            break;
                        }
                        continue;
                    }
                    Kind::Punct(b';') if mode != UnitKind::Member => {
                        i += 1;
                        break;
                    }
                    Kind::Punct(b',') if mode == UnitKind::Member => {
                        i += 1;
                        break;
                    }
                    Kind::Ident => {
                        let w = self.word(i);
                        // `const fn`, `const unsafe fn`: a qualifier, not a constant.
                        let qualifier = w == "const"
                            && matches!(self.word(i + 1), "fn" | "unsafe" | "async" | "extern");
                        if keyword.is_empty()
                            && !qualifier
                            && matches!(
                                w,
                                "fn" | "struct"
                                    | "enum"
                                    | "union"
                                    | "trait"
                                    | "impl"
                                    | "mod"
                                    | "const"
                                    | "static"
                                    | "type"
                                    | "match"
                                    | "macro_rules"
                            )
                        {
                            keyword = w.to_string();
                            let n = i + if w == "macro_rules" { 2 } else { 1 };
                            if !matches!(w, "impl" | "match")
                                && self.tokens.get(n).is_some_and(|t| t.kind == Kind::Ident)
                            {
                                name = Some(self.word(n).to_string());
                            }
                        }
                    }
                    _ => {}
                }
                i += 1;
            }
            let span = Span::new(self.tokens[first].span.start, self.tokens[i - 1].span.end);
            let inner = match keyword.as_str() {
                "impl" | "trait" | "mod" => Some(UnitKind::Item),
                "struct" | "enum" | "union" | "match" => Some(UnitKind::Member),
                "macro_rules" => None,
                _ => Some(UnitKind::Statement),
            };
            let body = brace
                .filter(|&(o, c)| keyword == "fn" && c > o)
                .map(|(o, c)| Span::new(self.tokens[o].span.end, self.tokens[c].span.start));
            self.units.push(Unit {
                span,
                kind: mode,
                name,
                depth,
                body,
            });
            if let (Some((open, close)), Some(inner)) = (brace, inner) {
                if depth < MAX_DEPTH {
                    self.walk(open + 1, close, inner, depth + 1);
                }
            }
        }
    }

    fn ends_after_brace(&self, next: usize, to: usize, mode: UnitKind, keyword: &str) -> bool {
        if next >= to {
            return true;
        }
        if mode == UnitKind::Member
            || keyword == "const"
            || keyword == "static"
            || self.word(next) == "else"
        {
            return false;
        }
        !matches!(
            self.tokens[next].kind,
            Kind::Punct(b';' | b'.' | b'?' | b',' | b'=' | b'+' | b'-' | b'*' | b'/' | b'&' | b'|')
        )
    }
}

/// Every unit, parents before children.
pub fn units(text: &str) -> Result<Vec<Unit>, LexError> {
    let tokens: Vec<Token> = lex(text)?
        .into_iter()
        .filter(|t| t.kind != Kind::Comment)
        .collect();
    let n = tokens.len();
    let mut w = Walker {
        text,
        tokens,
        units: Vec::new(),
    };
    w.walk(0, n, UnitKind::Item, 0);
    Ok(w.units)
}

#[cfg(test)]
mod tests {
    use super::*;
    const SRC: &str = "#[derive(Clone)]\nstruct A { x: u8, y: u8 }\nimpl A { fn f(&self) { let a = 1; if a > 0 { } else { } a; } }\nfn main() {}";
    #[test]
    fn items_keep_attributes_and_nest() {
        let u = units(SRC).unwrap();
        let top: Vec<_> = u.iter().filter(|u| u.depth == 0).collect();
        assert_eq!(top.len(), 3);
        assert!(SRC[top[0].span.start..].starts_with("#[derive"));
        assert_eq!(top[0].name.as_deref(), Some("A"));
        assert_eq!(u.iter().filter(|u| u.kind == UnitKind::Member).count(), 2);
    }
    #[test]
    fn else_chains_stay_one_statement() {
        let u = units(SRC).unwrap();
        let st: Vec<_> = u
            .iter()
            .filter(|u| u.kind == UnitKind::Statement && u.depth == 2)
            .collect();
        assert_eq!(st.len(), 3);
        assert!(SRC[st[1].span.start..st[1].span.end].contains("else"));
    }
    #[test]
    fn const_fn_is_one_item_not_a_constant() {
        let u =
            units("const fn a() -> u8 { 1 }\nfn b() {}\nconst N: u8 = { 1 };\nfn c() {}").unwrap();
        let names: Vec<_> = u
            .iter()
            .filter(|u| u.depth == 0)
            .map(|u| u.name.clone().unwrap_or_default())
            .collect();
        assert_eq!(names, ["a", "b", "N", "c"]);
    }
    #[test]
    fn unbalanced_or_deep_input_does_not_crash() {
        for s in ["fn a( {", "}}}", "fn a() { let x = (", "{"] {
            units(s).unwrap();
        }
        units(&"{".repeat(30_000)).unwrap();
    }
}
