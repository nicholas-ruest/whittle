use std::fmt;

pub struct Reading {
    pub minute: u32,
    pub height_cm: i32,
}

pub struct Station {
    pub name: &'static str,
    pub readings: Vec<Reading>,
}

impl Station {
    pub fn high_water(&self) -> Option<&Reading> {
        self.readings.iter().max_by_key(|r| r.height_cm)
    }

    pub fn span_minutes(&self) -> u32 {
        match (self.readings.first(), self.readings.last()) {
            (Some(a), Some(b)) => b.minute - a.minute,
            _ => 0,
        }
    }
}

pub struct Bulletin<T>(pub T);

impl<T: fmt::Display> Bulletin<T> {
    pub fn publish(&self) -> String {
        format!("NOTICE: {}", self.0)
    }
}

pub fn daily_bulletin(station: Station) -> String {
    Bulletin(station).publish()
}
