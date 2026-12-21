//! Converts the core's DynamoDB attribute enum to and from the AWS SDK's.

use std::collections::HashMap;

use aws_sdk_dynamodb::types::AttributeValue;
use game_core::GameError;
use game_core::attr::{Attr, Item};

pub fn to_sdk(a: &Attr) -> AttributeValue {
    match a {
        Attr::S(s) => AttributeValue::S(s.clone()),
        Attr::N(n) => AttributeValue::N(n.clone()),
        Attr::Bool(b) => AttributeValue::Bool(*b),
        Attr::Null(b) => AttributeValue::Null(*b),
        Attr::L(l) => AttributeValue::L(l.iter().map(to_sdk).collect()),
        Attr::M(m) => AttributeValue::M(m.iter().map(|(k, v)| (k.clone(), to_sdk(v))).collect()),
    }
}

pub fn item_to_sdk(item: &Item) -> HashMap<String, AttributeValue> {
    item.iter().map(|(k, v)| (k.clone(), to_sdk(v))).collect()
}

pub fn from_sdk(a: &AttributeValue) -> Result<Attr, GameError> {
    Ok(match a {
        AttributeValue::S(s) => Attr::S(s.clone()),
        AttributeValue::N(n) => Attr::N(n.clone()),
        AttributeValue::Bool(b) => Attr::Bool(*b),
        AttributeValue::Null(b) => Attr::Null(*b),
        AttributeValue::L(l) => Attr::L(l.iter().map(from_sdk).collect::<Result<_, _>>()?),
        AttributeValue::M(m) => Attr::M(
            m.iter()
                .map(|(k, v)| Ok((k.clone(), from_sdk(v)?)))
                .collect::<Result<_, GameError>>()?,
        ),
        other => {
            return Err(GameError::Invalid(format!(
                "unsupported attribute type {other:?}"
            )));
        }
    })
}

pub fn item_from_sdk(item: &HashMap<String, AttributeValue>) -> Result<Item, GameError> {
    item.iter()
        .map(|(k, v)| Ok((k.clone(), from_sdk(v)?)))
        .collect()
}
