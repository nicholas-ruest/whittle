//! Synthetic, original programs. The held-out templates differ from dev.

const DEV: &[(&str, &str, &str)] = &[
    ("E0308", "", "pub fn fault() -> u32 {\n    let label = \"seven\";\n    label\n}\n"),
    ("E0425", "", "pub fn fault(total: u32) -> u32 {\n    total + missing_offset\n}\n"),
    ("E0599", "pub struct Crate;\n", "pub fn fault(c: Crate) {\n    c.unpack();\n}\n"),
    ("E0382", "pub struct Ticket;\npub fn consume(_t: Ticket) {}\n", "pub fn fault(t: Ticket) {\n    consume(t);\n    consume(t);\n}\n"),
];

const HELD_OUT: &[(&str, &str, &str)] = &[
    ("E0502", "", "pub fn fault(queue: &mut Vec<u32>) {\n    let head = &queue[0];\n    queue.push(4);\n    let _seen = *head;\n}\n"),
    ("E0499", "pub struct Ledger {\n    pub rows: Vec<u32>,\n}\n", "pub fn fault(l: &mut Ledger) {\n    let a = &mut l.rows;\n    let b = &mut l.rows;\n    a.push(b.len() as u32);\n}\n"),
    ("E0277", "pub trait Render {}\npub struct Plain;\npub fn show<T: Render>(_t: T) {}\n", "pub fn fault() {\n    show(Plain);\n}\n"),
    ("E0384", "", "pub fn fault() -> u32 {\n    let count = 1;\n    count = 2;\n    count\n}\n"),
    ("E0061", "pub fn scale(a: u32, b: u32) -> u32 {\n    a * b\n}\n", "pub fn fault() -> u32 {\n    scale(3)\n}\n"),
    ("E0505", "pub struct Lease {\n    pub id: u32,\n}\npub fn release(_l: Lease) {}\n", "pub fn fault(l: Lease) -> u32 {\n    let r = &l;\n    release(l);\n    r.id\n}\n"),
];

/// Unrelated code a real file would carry around the failure.
fn noise(i: usize) -> String {
    match i % 4 {
        0 => format!("#[derive(Debug, Clone)]\npub struct Record{i} {{\n    pub id: u64,\n    pub name: String,\n    pub active: bool,\n}}\nimpl Record{i} {{\n    pub fn label(&self) -> String {{\n        format!(\"{{}}:{{}}\", self.id, self.name)\n    }}\n}}\n"),
        1 => format!("pub fn total{i}(values: &[u64]) -> u64 {{\n    let mut sum = 0;\n    for v in values {{\n        sum += v;\n    }}\n    sum\n}}\n"),
        2 => format!("pub enum Phase{i} {{\n    Queued,\n    Running,\n    Done,\n}}\npub fn describe{i}(p: Phase{i}) -> &'static str {{\n    match p {{\n        Phase{i}::Queued => \"queued\",\n        Phase{i}::Running => \"running\",\n        Phase{i}::Done => \"done\",\n    }}\n}}\n"),
        _ => format!("pub mod util{i} {{\n    pub const LIMIT: usize = {i} + 8;\n    pub fn clamp(x: usize) -> usize {{\n        x.min(LIMIT)\n    }}\n}}\n"),
    }
}

/// Cases for `dev` or anything else meaning held-out.
pub fn split(which: &str) -> Vec<(String, String)> {
    let (templates, sizes): (_, &[usize]) = if which == "dev" { (DEV, &[4, 8, 12]) } else { (HELD_OUT, &[5, 9, 13, 17]) };
    let mut out = Vec::new();
    for (t, (code, support, fault)) in templates.iter().enumerate() {
        for &n in sizes {
            let at = (t * 3 + n) % n;
            let mut src = String::from(*support);
            for i in 0..n {
                if i == at {
                    src.push_str(fault);
                }
                src.push_str(&noise(i + t));
            }
            out.push((format!("{code}-{n}"), src));
        }
    }
    out
}

/// Programs recorded for the public demo.
pub fn demos() -> [(&'static str, &'static str); 3] {
    [
        ("orchard-inventory", include_str!("../demos/orchard.rs")),
        ("print-shop-queue", include_str!("../demos/print_shop.rs")),
        ("tide-station", include_str!("../demos/tide.rs")),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn splits_are_disjoint_and_sized() {
        let (dev, held) = (split("dev"), split("held-out"));
        assert_eq!((dev.len(), held.len()), (12, 24));
        assert!(dev.iter().all(|(n, _)| !held.iter().any(|(m, _)| m[..5] == n[..5])));
    }
}
