use serde_json::Value;

pub fn text(value: &Value, names: &[&str]) -> Option<String> {
    names.iter().find_map(|name| match value.get(name)? {
        Value::String(text) if !text.trim().is_empty() => Some(text.trim().to_string()),
        Value::Number(number) => Some(number.to_string()),
        _ => None,
    })
}

pub fn number(value: &Value, names: &[&str]) -> Option<i64> {
    names.iter().find_map(|name| whole(value.get(name)?))
}

pub fn whole(value: &Value) -> Option<i64> {
    match value {
        Value::Number(number) => number.as_i64().or_else(|| number.as_f64().map(|number| number as i64)),
        Value::String(text) => text.trim().parse().ok(),
        _ => None,
    }
}

pub fn yes(value: &Value, names: &[&str]) -> bool {
    names.iter().any(|name| match value.get(name) {
        Some(Value::Bool(on)) => *on,
        Some(Value::String(text)) => text == "1" || text == "true",
        Some(Value::Number(number)) => number.as_i64() == Some(1),
        _ => false,
    })
}

pub fn list<'a>(value: &'a Value, names: &[&str]) -> &'a [Value] {
    let found = value.as_array().or_else(|| names.iter().find_map(|name| value.get(name)?.as_array()));
    found.map_or(&[], Vec::as_slice)
}
