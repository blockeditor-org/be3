//! The one way the dependency files are written: keys sorted, two spaces of indent, one value
//! per line, which is also what `json.dumps(value, indent=2, sort_keys=True)` writes, so a file
//! edited by hand or by another tool is easy to bring back to it.

use serde_json::Value;

pub fn render(value: &Value) -> String {
    let mut out = String::new();
    write(value, 0, &mut out);
    out.push('\n');
    out
}

fn write(value: &Value, indent: usize, out: &mut String) {
    let inner = " ".repeat(indent + 2);
    match value {
        Value::Object(object) if !object.is_empty() => {
            let mut keys: Vec<&String> = object.keys().collect();
            keys.sort();
            out.push_str("{\n");
            for (index, key) in keys.iter().enumerate() {
                out.push_str(&inner);
                out.push_str(&Value::from(key.as_str()).to_string());
                out.push_str(": ");
                write(&object[key.as_str()], indent + 2, out);
                out.push_str(if index + 1 < keys.len() { ",\n" } else { "\n" });
            }
            out.push_str(&" ".repeat(indent));
            out.push('}');
        }
        Value::Array(values) if !values.is_empty() => {
            out.push_str("[\n");
            for (index, each) in values.iter().enumerate() {
                out.push_str(&inner);
                write(each, indent + 2, out);
                out.push_str(if index + 1 < values.len() {
                    ",\n"
                } else {
                    "\n"
                });
            }
            out.push_str(&" ".repeat(indent));
            out.push(']');
        }
        other => out.push_str(&other.to_string()),
    }
}
