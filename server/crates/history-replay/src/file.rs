//! Reads a history file, written by `lambda/history` (or, in 2023, by pandas).

use bytes::Bytes;
use game_core::progress::GameWrite;
use game_core::{GameError, Result};
use parquet::file::reader::{FileReader, SerializedFileReader};
use serde_json::Value;

fn bad(e: impl std::fmt::Display) -> GameError {
    GameError::Invalid(format!("unreadable history file: {e}"))
}

/// Pandas stored a column of whole numbers as floats if any were missing: 3.0 is 3.
fn whole(v: Value) -> Value {
    match v {
        Value::Number(n) => match n.as_f64() {
            Some(f) if n.is_f64() && f.fract() == 0.0 => (f as i64).into(),
            _ => n.into(),
        },
        Value::Array(a) => a.into_iter().map(whole).collect(),
        Value::Object(o) => o.into_iter().map(|(k, v)| (k, whole(v))).collect(),
        other => other,
    }
}

/// Every game version in the file. One that can't be read fails the lot: leaving it out would quietly
/// lose somebody's rounds.
pub fn game_writes(file: Bytes) -> Result<Vec<GameWrite>> {
    let reader = SerializedFileReader::new(file).map_err(bad)?;
    reader
        .get_row_iter(None)
        .map_err(bad)?
        .map(|row| {
            let row = whole(row.map_err(bad)?.to_json_value());
            serde_json::from_value(row).map_err(bad)
        })
        .collect()
}
