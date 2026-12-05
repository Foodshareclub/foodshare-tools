//! Small shared helpers for the `update` command.

/// Count keys in a nested JSON object
pub(crate) fn count_keys(value: &serde_json::Value) -> usize {
    match value {
        serde_json::Value::Object(map) => {
            let mut count = 0;
            for v in map.values() {
                if v.is_object() {
                    count += count_keys(v);
                } else {
                    count += 1;
                }
            }
            count
        }
        _ => 0,
    }
}
