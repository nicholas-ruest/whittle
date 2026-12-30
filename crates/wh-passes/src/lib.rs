//! Transformation context: which edits are worth asking the compiler about.
use wh_edit::Edit;
use wh_source::Span;
use wh_tree::{Unit, UnitKind};

/// Independent edits searched together.
#[derive(Debug)]
pub struct Pass {
    /// Name shown in the trace.
    pub name: &'static str,
    /// Edits.
    pub edits: Vec<Edit>,
}

/// Comment removal.
pub fn comments(spans: &[Span]) -> Pass {
    Pass {
        name: "comments",
        edits: spans.iter().copied().map(Edit::delete).collect(),
    }
}

/// Deletion of units of one kind at one depth, highest rank first.
pub fn delete_units(units: &[Unit], kind: UnitKind, depth: usize, rank: &[u32]) -> Pass {
    let mut picked: Vec<(u32, Span)> = units
        .iter()
        .enumerate()
        .filter(|(_, u)| u.kind == kind && u.depth == depth)
        .map(|(i, u)| (rank.get(i).copied().unwrap_or(0), u.span))
        .collect();
    picked.sort_by_key(|p| std::cmp::Reverse(p.0));
    let name = match kind {
        UnitKind::Item => "items",
        UnitKind::Member => "members",
        UnitKind::Statement => "statements",
    };
    Pass {
        name,
        edits: picked.into_iter().map(|p| Edit::delete(p.1)).collect(),
    }
}

/// Replaces function bodies with `loop {}`, which fits any return type.
pub fn hollow_bodies(text: &str, units: &[Unit]) -> Pass {
    let edits = units
        .iter()
        .filter_map(|u| u.body)
        .filter(|b| {
            text.get(b.start..b.end)
                .is_some_and(|t| !t.trim().is_empty() && t.trim() != "loop {}")
        })
        .map(|span| Edit {
            span,
            with: " loop {} ".to_string(),
        })
        .collect();
    Pass {
        name: "hollow-bodies",
        edits,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn passes_select_and_order() {
        let src = "fn a() { one(); }\nfn b() {}\n";
        let u = wh_tree::units(src).unwrap();
        let p = delete_units(&u, UnitKind::Item, 0, &[0, 0, 9]);
        assert_eq!(p.edits.len(), 2);
        assert!(src[p.edits[0].span.start..].starts_with("fn b"));
        assert_eq!(hollow_bodies(src, &u).edits.len(), 1);
    }
}
