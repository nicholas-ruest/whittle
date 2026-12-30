//! Persistence context: one versioned document, replaced atomically.
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::path::PathBuf;

const SCHEMA: u32 = 1;

#[derive(Serialize, Deserialize)]
struct Envelope<T> {
    schema: u32,
    value: T,
}

/// Repository for the last accepted workspace.
#[derive(Clone, Debug)]
pub struct Store {
    path: PathBuf,
}

impl Store {
    /// Document location.
    pub fn at(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    /// Writes a sibling file, syncs, then renames over the old one.
    pub fn save<T: Serialize>(&self, value: &T) -> Result<(), String> {
        use std::io::Write;
        let bytes = serde_json::to_vec(&Envelope {
            schema: SCHEMA,
            value,
        })
        .map_err(|e| e.to_string())?;
        if let Some(dir) = self.path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let tmp = self.path.with_extension("tmp");
        let mut f = std::fs::File::create(&tmp).map_err(|e| e.to_string())?;
        f.write_all(&bytes)
            .and_then(|()| f.sync_all())
            .map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, &self.path).map_err(|e| e.to_string())
    }

    /// `Ok(None)` if nothing was saved; an error for unreadable or foreign data.
    pub fn load<T: DeserializeOwned>(&self) -> Result<Option<T>, String> {
        let bytes = match std::fs::read(&self.path) {
            Ok(b) => b,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e.to_string()),
        };
        let env: Envelope<serde_json::Value> = serde_json::from_slice(&bytes)
            .map_err(|e| format!("saved workspace is corrupt: {e}"))?;
        if env.schema != SCHEMA {
            return Err(format!(
                "saved workspace uses unknown schema {}",
                env.schema
            ));
        }
        serde_json::from_value(env.value)
            .map(Some)
            .map_err(|e| format!("saved workspace is corrupt: {e}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn round_trip_and_refusal() {
        let dir = std::env::temp_dir().join(format!("wh-store-{}", std::process::id()));
        let s = Store::at(dir.join("w.json"));
        assert_eq!(s.load::<u8>().unwrap(), None);
        s.save(&7u8).unwrap();
        assert_eq!(s.load::<u8>().unwrap(), Some(7));
        std::fs::write(dir.join("w.json"), "{\"schema\":9,\"value\":1}").unwrap();
        assert!(s.load::<u8>().unwrap_err().contains("schema 9"));
        std::fs::write(dir.join("w.json"), "{").unwrap();
        assert!(s.load::<u8>().is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
