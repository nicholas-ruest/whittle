//! Search context: the order in which candidates are proposed.
use wh_ddmin::maximise;
use wh_edit::{apply, Edit};
use wh_lex::{lex, Kind};
use wh_passes::{comments, delete_units, hollow_bodies, Pass};
use wh_source::Span;
use wh_tree::{units, UnitKind};

/// Which search to run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Strategy {
    /// Delta debugging over lines. The comparison baseline.
    Lines,
    /// Syntax passes without dependency ordering (ablation arm).
    Syntax,
    /// Syntax passes ordered by distance from the diagnostic.
    Anchored,
    /// One nomination gate on the diagnostic's neighbourhood, then `Anchored`.
    Gated,
}

/// Port: `Some(spans)` means the candidate fails the same way, at `spans`.
pub trait Judge {
    /// Judges a candidate produced by `pass`.
    fn judge(&mut self, pass: &'static str, candidate: &str) -> Option<Vec<Span>>;
}

struct Run<'j> {
    text: String,
    anchors: Vec<Span>,
    judge: &'j mut dyn Judge,
}

impl Run<'_> {
    fn pass(&mut self, pass: &Pass) {
        if pass.edits.is_empty() {
            return;
        }
        let base = self.text.clone();
        let mut best: Option<(String, Vec<Span>)> = None;
        let judge = &mut self.judge;
        maximise(pass.edits.len(), |set| {
            let edits: Vec<Edit> = set.iter().map(|&i| pass.edits[i].clone()).collect();
            let Some(candidate) = apply(&base, &edits) else {
                return false;
            };
            if candidate.len() >= best.as_ref().map_or(base.len(), |b| b.0.len()) {
                return false;
            }
            match judge.judge(pass.name, &candidate) {
                Some(a) => {
                    best = Some((candidate, a));
                    true
                }
                None => false,
            }
        });
        if let Some((text, anchors)) = best {
            self.text = text;
            self.anchors = anchors;
        }
    }

    /// Tries to drop everything outside the diagnostic's neighbourhood in one
    /// compile, widening once. Refusal costs at most two compiles.
    fn gate(&mut self, names: &[String]) {
        for hops in [1, 2] {
            let Ok(u) = units(&self.text) else { return };
            let outside =
                wh_deps::outside_neighbourhood(&self.text, &u, &self.anchors, names, hops);
            if outside.is_empty() {
                return;
            }
            let edits: Vec<Edit> = outside.into_iter().map(Edit::delete).collect();
            let Some(candidate) = apply(&self.text, &edits) else {
                return;
            };
            if let Some(anchors) = self.judge.judge("nominate", &candidate) {
                self.text = candidate;
                self.anchors = anchors;
                return;
            }
        }
    }

    fn lines(&mut self) {
        let mut at = 0;
        let edits = self
            .text
            .split_inclusive('\n')
            .map(|l| {
                let s = Span::new(at, at + l.len());
                at = s.end;
                Edit::delete(s)
            })
            .collect();
        self.pass(&Pass {
            name: "lines",
            edits,
        });
    }

    fn syntax(&mut self, ordered: bool) {
        let spans: Vec<Span> = lex(&self.text)
            .unwrap_or_default()
            .iter()
            .filter(|t| t.kind == Kind::Comment)
            .map(|t| t.span)
            .collect();
        self.pass(&comments(&spans));
        for (kind, max_depth) in [
            (UnitKind::Item, 3),
            (UnitKind::Member, 4),
            (UnitKind::Statement, 6),
        ] {
            for depth in 0..=max_depth {
                let Ok(u) = units(&self.text) else { return };
                let rank = if ordered {
                    wh_deps::distances(&self.text, &u, &self.anchors)
                } else {
                    vec![0; u.len()]
                };
                self.pass(&delete_units(&u, kind, depth, &rank));
            }
        }
        if let Ok(u) = units(&self.text) {
            self.pass(&hollow_bodies(&self.text, &u));
        }
    }
}

/// Repeats rounds until one makes no progress. Terminates because every
/// accepted candidate is strictly shorter.
pub fn search(
    strategy: Strategy,
    text: &str,
    anchors: Vec<Span>,
    names: &[String],
    judge: &mut dyn Judge,
) -> String {
    let mut run = Run {
        text: text.to_string(),
        anchors,
        judge,
    };
    if strategy == Strategy::Gated {
        run.gate(names);
    }
    loop {
        let before = run.text.len();
        match strategy {
            Strategy::Lines => run.lines(),
            Strategy::Syntax => run.syntax(false),
            Strategy::Anchored | Strategy::Gated => run.syntax(true),
        }
        if run.text.len() >= before {
            return run.text;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Needs(&'static str);
    impl Judge for Needs {
        fn judge(&mut self, _: &'static str, c: &str) -> Option<Vec<Span>> {
            c.contains(self.0).then(Vec::new)
        }
    }
    #[test]
    fn every_strategy_shrinks_and_preserves() {
        let src = "// note\nfn a() {}\nfn b() {\n    keep();\n    other();\n}\n";
        for s in [
            Strategy::Lines,
            Strategy::Syntax,
            Strategy::Anchored,
            Strategy::Gated,
        ] {
            let out = search(s, src, vec![], &[], &mut Needs("keep()"));
            assert!(
                out.contains("keep()") && out.len() < src.len(),
                "{s:?} {out}"
            );
        }
        assert!(
            !search(Strategy::Anchored, src, vec![], &[], &mut Needs("keep()")).contains("other")
        );
    }
}
