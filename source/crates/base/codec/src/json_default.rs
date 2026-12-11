use serde_json::Value;

/// A member a JSON document may leave out, as its schema gives it this value when it is absent:
/// its path from the root, `*` standing for each element of an array, and the value as JSON
/// text, its numbers compared by value, so `-0.0` is `0` and `1` is `1.0`.
#[derive(Debug, Clone, Copy)]
pub struct JsonDefault {
    pub path: &'static [&'static str],
    pub value: &'static str,
}

impl JsonDefault {
    /// Removes from `document` each member of `defaults` that holds its default, in the order
    /// given, so a default of `{}` after its object's members removes the object they emptied.
    pub(crate) fn prune(document: &mut Value, defaults: &[Self]) {
        for default in defaults {
            let value: Value =
                serde_json::from_str(default.value).expect("a schema's default is JSON text");
            let (key, parents) = default.path.split_last().expect("a default names a member");
            Self::prune_at(document, parents, key, &value);
        }
    }

    /// Removes `key` from each object `parents` leads to from `node` that holds `default` there.
    fn prune_at(node: &mut Value, parents: &[&str], key: &str, default: &Value) {
        let Some((first, rest)) = parents.split_first() else {
            if let Value::Object(object) = node
                && object.get(key).is_some_and(|value| same(value, default))
            {
                object.remove(key);
            }
            return;
        };
        match (node, *first) {
            (Value::Array(elements), "*") => {
                for element in elements {
                    Self::prune_at(element, rest, key, default);
                }
            }
            (Value::Object(object), name) => {
                if let Some(child) = object.get_mut(name) {
                    Self::prune_at(child, rest, key, default);
                }
            }
            _ => {}
        }
    }
}

/// Whether `value` is `default`: numbers by their value, arrays and objects member by member.
fn same(value: &Value, default: &Value) -> bool {
    match (value, default) {
        (Value::Number(value), Value::Number(default)) => value.as_f64() == default.as_f64(),
        (Value::Array(values), Value::Array(defaults)) => {
            values.len() == defaults.len()
                && values
                    .iter()
                    .zip(defaults)
                    .all(|(value, default)| same(value, default))
        }
        (Value::Object(values), Value::Object(defaults)) => {
            values.len() == defaults.len()
                && values.iter().all(|(key, value)| {
                    defaults
                        .get(key)
                        .is_some_and(|default| same(value, default))
                })
        }
        _ => value == default,
    }
}
