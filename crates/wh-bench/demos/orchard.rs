use std::collections::HashMap;

#[derive(Debug, Clone)]
pub struct Tree {
    pub variety: String,
    pub planted: u16,
    pub crates_picked: u32,
}

#[derive(Debug, Default)]
pub struct Orchard {
    rows: Vec<Tree>,
    notes: HashMap<String, String>,
}

impl Orchard {
    pub fn plant(&mut self, variety: &str, year: u16) {
        self.rows.push(Tree {
            variety: variety.to_string(),
            planted: year,
            crates_picked: 0,
        });
    }

    pub fn annotate(&mut self, key: &str, note: &str) {
        self.notes.insert(key.to_string(), note.to_string());
    }

    pub fn oldest(&self) -> Option<&Tree> {
        self.rows.iter().min_by_key(|t| t.planted)
    }

    pub fn graft_from_oldest(&mut self, year: u16) {
        let parent = &self.rows[0];
        self.plant("graft", year);
        println!("grafted from {}", parent.variety);
    }

    pub fn harvest(&mut self) -> u32 {
        self.rows.iter().map(|t| t.crates_picked).sum()
    }
}

pub fn season_label(year: u16) -> String {
    format!("season {year}")
}
