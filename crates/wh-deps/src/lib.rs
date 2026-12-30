//! Dependency context: how far is each item from the code the compiler named?
//! Far items are tried for deletion first.
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use wh_lex::{lex, Kind};
use wh_source::Span;
use wh_tree::{Unit, UnitKind};

/// Distance of items with no reference path to the failure.
pub const UNREACHED: u32 = u32::MAX;

/// Undirected name-reference distance from the anchors, one entry per unit
/// (nested units inherit from their top-level item). Name matching is textual,
/// so it over-approximates; that only affects ordering, never correctness.
pub fn distances(text: &str, units: &[Unit], anchors: &[Span]) -> Vec<u32> {
    let tops = top_items(units);
    let dist = spread(text, &tops, |_, u| {
        anchors.iter().any(|a| u.span.overlaps(*a))
    });
    units
        .iter()
        .map(|u| {
            tops.iter()
                .position(|t| t.span.contains(u.span))
                .map_or(UNREACHED, |i| dist[i])
        })
        .collect()
}

/// Trace-guided nomination, adapted from arXiv 2612.45127: independent signals
/// nominate suspect top-level items, their neighbours within `hops` are kept,
/// and the rest are returned for one bulk deletion. Signals: (1) items the
/// primary or secondary spans touch, (2) items declaring a name the message
/// quotes. Empty when nothing is nominated.
pub fn outside_neighbourhood(
    text: &str,
    units: &[Unit],
    spans: &[Span],
    names: &[String],
    hops: u32,
) -> Vec<Span> {
    let tops = top_items(units);
    let dist = spread(text, &tops, |_, u| {
        spans.iter().any(|a| u.span.overlaps(*a))
            || u.name.as_ref().is_some_and(|n| names.contains(n))
    });
    if !dist.contains(&0) {
        return Vec::new();
    }
    tops.iter()
        .zip(dist)
        .filter(|(_, d)| *d > hops)
        .map(|(u, _)| u.span)
        .collect()
}

fn top_items(units: &[Unit]) -> Vec<&Unit> {
    units
        .iter()
        .filter(|u| u.depth == 0 && u.kind == UnitKind::Item)
        .collect()
}

fn spread(text: &str, tops: &[&Unit], seed: impl Fn(usize, &Unit) -> bool) -> Vec<u32> {
    let tokens = lex(text).unwrap_or_default();
    let words = |span: Span| -> BTreeSet<&str> {
        tokens
            .iter()
            .filter(|t| t.kind == Kind::Ident && span.contains(t.span))
            .map(|t| &text[t.span.start..t.span.end])
            .collect()
    };
    let mut owner: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for (i, u) in tops.iter().enumerate() {
        if let Some(n) = &u.name {
            owner.entry(n.as_str()).or_default().push(i);
        } else {
            let header = text[u.span.start..u.span.end]
                .find('{')
                .map_or(u.span.end, |p| u.span.start + p);
            for w in words(Span::new(u.span.start, header)) {
                if !matches!(w, "impl" | "for" | "use" | "where" | "dyn" | "std") {
                    owner.entry(w).or_default().push(i);
                }
            }
        }
    }
    let mut edges = vec![BTreeSet::new(); tops.len()];
    for (i, u) in tops.iter().enumerate() {
        for w in words(u.span) {
            for &j in owner.get(w).into_iter().flatten() {
                if i != j {
                    edges[i].insert(j);
                    edges[j].insert(i);
                }
            }
        }
    }
    let mut dist = vec![UNREACHED; tops.len()];
    let mut queue = VecDeque::new();
    for (i, u) in tops.iter().enumerate() {
        if seed(i, u) {
            dist[i] = 0;
            queue.push_back(i);
        }
    }
    while let Some(i) = queue.pop_front() {
        for &j in &edges[i] {
            if dist[j] == UNREACHED {
                dist[j] = dist[i] + 1;
                queue.push_back(j);
            }
        }
    }
    dist
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unrelated_items_are_farthest() {
        let src = "struct A;\nfn use_a(_: A) { bad(); }\nfn lonely() {}\n";
        let u = wh_tree::units(src).unwrap();
        let at = src.find("bad").unwrap();
        let d = distances(src, &u, &[Span::new(at, at + 3)]);
        let top: Vec<u32> = u
            .iter()
            .zip(&d)
            .filter(|(u, _)| u.depth == 0)
            .map(|(_, d)| *d)
            .collect();
        assert_eq!(top, vec![1, 0, UNREACHED]);
    }
    #[test]
    fn nomination_keeps_neighbours_and_drops_the_rest() {
        let src = "struct A;\nfn use_a(_: A) { bad(); }\nfn lonely() {}\nfn quoted() {}\n";
        let u = wh_tree::units(src).unwrap();
        let at = src.find("bad").unwrap();
        let cut = |names: &[String], hops| {
            outside_neighbourhood(src, &u, &[Span::new(at, at + 3)], names, hops).len()
        };
        assert_eq!(cut(&[], 1), 2);
        assert_eq!(cut(&["quoted".to_string()], 1), 1);
        assert_eq!(cut(&[], 0), 3);
        assert!(outside_neighbourhood(src, &u, &[], &[], 1).is_empty());
    }
}
