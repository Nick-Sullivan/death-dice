//! DynamoDB attribute values, in DynamoDB's JSON shape (`{"S": "..."}`).
//!
//! Keeping this in the core (rather than using the AWS SDK's type) means the item format is
//! tested without AWS, and the AWS crate only has to translate one enum into another.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::error::{GameError, Result};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Attr {
    S(String),
    N(String),
    #[serde(rename = "BOOL")]
    Bool(bool),
    #[serde(rename = "NULL")]
    Null(bool),
    L(Vec<Attr>),
    M(BTreeMap<String, Attr>),
}

pub type Item = BTreeMap<String, Attr>;

impl Attr {
    pub fn s(v: impl Into<String>) -> Self {
        Attr::S(v.into())
    }
    pub fn n(v: i64) -> Self {
        Attr::N(v.to_string())
    }
    pub fn opt_s(v: &Option<String>) -> Self {
        match v {
            Some(s) => Attr::S(s.clone()),
            None => Attr::Null(true),
        }
    }
}

/// Reads fields out of an item, with errors that say which field was wrong.
pub struct Reader<'a> {
    item: &'a Item,
    what: &'static str,
}

impl<'a> Reader<'a> {
    pub fn new(item: &'a Item, what: &'static str) -> Self {
        Self { item, what }
    }

    fn bad(&self, key: &str) -> GameError {
        GameError::Invalid(format!(
            "{}: missing or invalid attribute '{key}'",
            self.what
        ))
    }

    pub fn s(&self, key: &str) -> Result<String> {
        match self.item.get(key) {
            Some(Attr::S(s)) => Ok(s.clone()),
            _ => Err(self.bad(key)),
        }
    }

    /// A string that may be NULL or missing (None).
    pub fn opt_s(&self, key: &str) -> Result<Option<String>> {
        match self.item.get(key) {
            Some(Attr::S(s)) => Ok(Some(s.clone())),
            Some(Attr::Null(_)) | None => Ok(None),
            _ => Err(self.bad(key)),
        }
    }

    pub fn n(&self, key: &str) -> Result<i64> {
        match self.item.get(key) {
            Some(Attr::N(n)) => parse_number(n).ok_or_else(|| self.bad(key)),
            _ => Err(self.bad(key)),
        }
    }

    /// A number that may be NULL or missing (None).
    pub fn opt_n(&self, key: &str) -> Result<Option<i64>> {
        match self.item.get(key) {
            None | Some(Attr::Null(_)) => Ok(None),
            _ => self.n(key).map(Some),
        }
    }

    pub fn n_or(&self, key: &str, default: i64) -> Result<i64> {
        match self.item.get(key) {
            None | Some(Attr::Null(_)) => Ok(default),
            _ => self.n(key),
        }
    }

    pub fn bool(&self, key: &str) -> Result<bool> {
        match self.item.get(key) {
            Some(Attr::Bool(b)) => Ok(*b),
            _ => Err(self.bad(key)),
        }
    }

    pub fn list(&self, key: &str) -> Result<&'a [Attr]> {
        match self.item.get(key) {
            Some(Attr::L(l)) => Ok(l),
            _ => Err(self.bad(key)),
        }
    }

    pub fn list_or_empty(&self, key: &str) -> Result<&'a [Attr]> {
        match self.item.get(key) {
            None | Some(Attr::Null(_)) => Ok(&[]),
            _ => self.list(key),
        }
    }
}

/// DynamoDB numbers arrive as strings, either "3" or "3.0" in items already stored.
fn parse_number(n: &str) -> Option<i64> {
    n.parse::<i64>().ok().or_else(|| {
        let f = n.parse::<f64>().ok()?;
        (f.fract() == 0.0).then_some(f as i64)
    })
}

pub fn as_map<'a>(a: &'a Attr, what: &'static str) -> Result<&'a Item> {
    match a {
        Attr::M(m) => Ok(m),
        _ => Err(GameError::Invalid(format!("{what}: expected a map"))),
    }
}
