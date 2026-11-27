//! Small helpers for reading the commands' JSON the way the prototype did:
//! a missing key, `null`, `""`, `[]` and `{}` all read as "nothing".

use serde_json::{Map, Value};

pub(crate) static NULL: Value = Value::Null;

pub(crate) trait J {
    /// The value at `key`, or `null`.
    fn at(&self, key: &str) -> &Value;
    /// The value at a path of keys, or `null`.
    fn path(&self, keys: &[&str]) -> &Value;
    /// A non-empty string.
    fn s(&self) -> Option<&str>;
    /// The `id` of a reference object, when it is a non-empty string.
    fn rid(&self) -> Option<&str>;
    /// The items of an array, or none.
    fn arr(&self) -> &[Value];
    /// Python truthiness: not null, false, 0, "", [] or {}.
    fn truthy(&self) -> bool;
    fn i(&self) -> Option<i64>;
}

impl J for Value {
    fn at(&self, key: &str) -> &Value {
        self.get(key).unwrap_or(&NULL)
    }

    fn path(&self, keys: &[&str]) -> &Value {
        keys.iter().fold(self, |value, key| value.at(key))
    }

    fn s(&self) -> Option<&str> {
        self.as_str().filter(|text| !text.is_empty())
    }

    fn rid(&self) -> Option<&str> {
        self.at("id").s()
    }

    fn arr(&self) -> &[Value] {
        self.as_array().map(Vec::as_slice).unwrap_or(&[])
    }

    fn truthy(&self) -> bool {
        match self {
            Value::Null => false,
            Value::Bool(value) => *value,
            Value::Number(number) => number.as_f64().is_some_and(|value| value != 0.0),
            Value::String(text) => !text.is_empty(),
            Value::Array(items) => !items.is_empty(),
            Value::Object(map) => !map.is_empty(),
        }
    }

    fn i(&self) -> Option<i64> {
        self.as_i64()
    }
}

/// `str(value)` as Python prints a JSON value inside running text.
pub(crate) fn pystr(value: &Value) -> String {
    match value {
        // Python printed "None"; the page shows nothing for a missing value.
        Value::Null => String::new(),
        Value::Bool(true) => "True".into(),
        Value::Bool(false) => "False".into(),
        Value::Number(number) => number.to_string(),
        Value::String(text) => text.clone(),
        other => dumps(other, true),
    }
}

/// `json.dumps(value)` with Python's default separators; `ascii` escapes
/// every character outside ASCII, as `ensure_ascii=True` does.
pub(crate) fn dumps(value: &Value, ascii: bool) -> String {
    let mut out = String::new();
    write(&mut out, value, ascii);
    out
}

fn write(out: &mut String, value: &Value, ascii: bool) {
    match value {
        Value::Array(items) => {
            out.push('[');
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    out.push_str(", ");
                }
                write(out, item, ascii);
            }
            out.push(']');
        }
        Value::Object(map) => {
            out.push('{');
            for (index, (key, item)) in map.iter().enumerate() {
                if index > 0 {
                    out.push_str(", ");
                }
                string(out, key, ascii);
                out.push_str(": ");
                write(out, item, ascii);
            }
            out.push('}');
        }
        Value::String(text) => string(out, text, ascii),
        other => out.push_str(&other.to_string()),
    }
}

fn string(out: &mut String, text: &str, ascii: bool) {
    out.push('"');
    for character in text.chars() {
        match character {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 || (ascii && !c.is_ascii()) => {
                let mut units = [0u16; 2];
                for unit in c.encode_utf16(&mut units) {
                    out.push_str(&format!("\\u{unit:04x}"));
                }
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

/// An object from key and value pairs, leaving out nothing.
pub(crate) fn obj(pairs: Vec<(&str, Value)>) -> Value {
    let mut map = Map::new();
    for (key, value) in pairs {
        map.insert(key.into(), value);
    }
    Value::Object(map)
}

/// Keep the first copy of each item, in order (Python's `dict.fromkeys`).
pub(crate) fn dedupe<T: PartialEq + Clone>(items: impl IntoIterator<Item = T>) -> Vec<T> {
    let mut out: Vec<T> = Vec::new();
    for item in items {
        if !out.contains(&item) {
            out.push(item);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn dumps_matches_python() {
        let value = json!({"a": 1, "b": [true, null, "x"], "c": "é"});
        assert_eq!(
            dumps(&value, true),
            r#"{"a": 1, "b": [true, null, "x"], "c": "\u00e9"}"#
        );
        assert_eq!(
            dumps(&value, false),
            r#"{"a": 1, "b": [true, null, "x"], "c": "é"}"#
        );
        assert_eq!(pystr(&json!(null)), "");
        assert_eq!(pystr(&json!(5.5)), "5.5");
    }

    #[test]
    fn truthiness_follows_python() {
        for falsy in [
            json!(null),
            json!(""),
            json!([]),
            json!({}),
            json!(0),
            json!(false),
        ] {
            assert!(!falsy.truthy());
        }
        assert!(json!("x").truthy() && json!([1]).truthy() && json!(2).truthy());
    }
}
