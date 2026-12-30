//! Search primitive: delta debugging over "which changes can we apply".

/// Finds a large subset of `0..n` that can be applied together. `test` gets a
/// sorted index set and returns true when applying it keeps the failure. With a
/// deterministic test no single further index can be added on return.
/// Worst case O(n²) tests.
pub fn maximise(n: usize, mut test: impl FnMut(&[usize]) -> bool) -> Vec<usize> {
    let mut applied: Vec<usize> = Vec::new();
    let mut remaining: Vec<usize> = (0..n).collect();
    let mut chunk = n;
    while chunk > 0 && !remaining.is_empty() {
        chunk = chunk.min(remaining.len());
        let mut start = 0;
        let mut progressed = false;
        while start < remaining.len() {
            let end = (start + chunk).min(remaining.len());
            let mut trial: Vec<usize> = applied
                .iter()
                .chain(&remaining[start..end])
                .copied()
                .collect();
            trial.sort_unstable();
            if test(&trial) {
                applied = trial;
                remaining.drain(start..end);
                progressed = true;
            } else {
                start = end;
            }
        }
        if chunk > 1 {
            chunk /= 2;
        } else if !progressed {
            break;
        }
    }
    applied
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn keeps_exactly_the_blockers() {
        let mut calls = 0;
        let got = maximise(64, |s| {
            calls += 1;
            !s.contains(&17) && !s.contains(&40)
        });
        assert_eq!(got.len(), 62);
        assert!(calls < 40, "{calls}");
    }
    #[test]
    fn dependency_chains_resolve_by_repetition() {
        assert_eq!(
            maximise(2, |s| !s.contains(&0) || s.contains(&1)),
            vec![0, 1]
        );
        assert!(maximise(0, |_| true).is_empty());
    }
}
