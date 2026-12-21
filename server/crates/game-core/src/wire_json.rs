//! The JSON text format of messages, events and the `diceValue` string inside `gameState`:
//! `", "` and `": "` separators, and non-ASCII escaped as `\uXXXX`.
//!
//! Clients and the history pipeline already handle exactly this text, so it stays byte-for-byte fixed.

use serde_json::Value;

pub fn to_string(value: &Value) -> String {
    let mut out = String::new();
    write(value, &mut out);
    out
}

fn write(value: &Value, out: &mut String) {
    match value {
        Value::Null => out.push_str("null"),
        Value::Bool(true) => out.push_str("true"),
        Value::Bool(false) => out.push_str("false"),
        Value::Number(n) => out.push_str(&n.to_string()),
        Value::String(s) => write_str(s, out),
        Value::Array(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                write(item, out);
            }
            out.push(']');
        }
        Value::Object(map) => {
            out.push('{');
            for (i, (k, v)) in map.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                write_str(k, out);
                out.push_str(": ");
                write(v, out);
            }
            out.push('}');
        }
    }
}

fn write_str(s: &str, out: &mut String) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            ' '..='~' => out.push(c),
            _ => {
                let mut buf = [0u16; 2];
                for unit in c.encode_utf16(&mut buf) {
                    out.push_str(&format!("\\u{unit:04x}"));
                }
            }
        }
    }
    out.push('"');
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn uses_spaced_separators() {
        let v = json!([{"id": "D6", "value": 5, "is_death_dice": false}, {"a": null, "b": [], "c": {}}]);
        assert_eq!(
            to_string(&v),
            r#"[{"id": "D6", "value": 5, "is_death_dice": false}, {"a": null, "b": [], "c": {}}]"#
        );
    }

    #[test]
    fn escapes_non_ascii_and_control_characters() {
        assert_eq!(
            to_string(&json!("Å \"q\" \\ \n \u{7f} 🎲")),
            r#""\u00c5 \"q\" \\ \n \u007f \ud83c\udfb2""#
        );
    }
}
