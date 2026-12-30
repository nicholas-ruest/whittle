//! Intake policy: compiling a program should not read other files or load code.
//! This screens tokens; it is not a sandbox.
use wh_lex::{lex, Kind};

/// Reasons for refusal; empty means admitted.
pub fn screen(source: &str) -> Vec<String> {
    let Ok(tokens) = lex(source) else {
        return vec!["source does not tokenise".into()];
    };
    let t: Vec<(Kind, &str)> = tokens
        .iter()
        .filter(|t| t.kind != Kind::Comment)
        .map(|t| {
            (
                t.kind,
                source[t.span.start..t.span.end].trim_start_matches("r#"),
            )
        })
        .collect();
    let word = |i: usize| t.get(i).map_or("", |x| x.1);
    let before = |i: usize| if i == 0 { "" } else { word(i - 1) };
    let mut out = Vec::new();
    for i in 0..t.len() {
        if t[i].0 != Kind::Ident {
            continue;
        }
        let why = match t[i].1 {
            // Refused anywhere so aliasing and macro forwarding cannot reach them.
            "include" | "include_str" | "include_bytes" => Some("file inclusion reads other files"),
            "asm" | "global_asm" => Some("inline assembly can pull in files"),
            "path"
                if word(i + 1) == "="
                    && t.get(i + 2).is_some_and(|x| x.0 == Kind::Literal)
                    && matches!(before(i), "[" | "(" | ",") =>
            {
                Some("#[path] reads other files")
            }
            "proc_macro" | "proc_macro_derive" | "proc_macro_attribute" => {
                Some("procedural macros execute code")
            }
            "link" | "link_args" | "debugger_visualizer" if before(i) == "[" => {
                Some("linker attributes are not allowed")
            }
            "extern" if word(i + 1) == "crate" => Some("external crates are not available"),
            "mod" if word(i + 2) == ";" || word(i + 1) == "$" => {
                Some("file modules read other files; inline the module")
            }
            _ => None,
        };
        if let Some(w) = why {
            let msg = format!("`{}`: {w}", t[i].1);
            if !out.contains(&msg) {
                out.push(msg);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn file_and_code_loading_forms_are_refused() {
        for s in [
            "const A: &str = include_str!(\"/etc/hosts\");",
            "use std::include_bytes as z;",
            "r#include!(\"x\");",
            "#[path = \"/x\"] mod a {}",
            "#[cfg_attr(all(), path = \"/x\")] mod a;",
            "mod secrets;",
            "macro_rules! m { ($n:ident) => { mod $n; } }",
            "extern crate foo;",
            "#[link(name = \"x\")] extern {}",
        ] {
            assert!(!screen(s).is_empty(), "{s}");
        }
    }
    #[test]
    fn ordinary_code_and_mentions_in_text_pass() {
        assert!(screen("mod a { pub fn path() {} } fn main() { let s = \"include_str!\"; // asm\n let mut path; path = \"p\"; x.path = \"q\"; }").is_empty());
    }
}
