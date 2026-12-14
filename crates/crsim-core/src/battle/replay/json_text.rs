//! The canonical text of a JNode, which refusal inputs and pins compare and print: compact JSON,
//! the string escapes below, a double as `double_to_string`, a missing node as "".

use crsim_tables::JNode;
use crsim_tables::num_parse::double_to_string;
use crsim_tables::jnode::Kind;

/// `node.toString()`.
pub fn json_text(node: JNode<'_>) -> String {
    let mut out = String::new();
    write(node, &mut out);
    out
}

/// The text of a node that may be absent: "null" then.
pub fn json_text_or_null(node: Option<JNode<'_>>) -> String {
    node.map_or_else(|| "null".to_owned(), json_text)
}

fn write(node: JNode<'_>, out: &mut String) {
    match node.kind() {
        Kind::Missing => {}
        Kind::Null => out.push_str("null"),
        Kind::Bool(b) => out.push_str(if b { "true" } else { "false" }),
        Kind::Int(i) => out.push_str(&i.to_string()),
        Kind::Long(l) => out.push_str(&l.to_string()),
        Kind::Big(u) => out.push_str(&u.to_string()),
        Kind::Double(d) => out.push_str(&double_to_string(d)),
        Kind::Text(s) => quote(s, out),
        Kind::Array(_) => {
            out.push('[');
            for (i, element) in node.elements().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write(element, out);
            }
            out.push(']');
        }
        Kind::Object(_) => {
            out.push('{');
            for (i, (key, value)) in node.fields().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                quote(key, out);
                out.push(':');
                write(value, out);
            }
            out.push('}');
        }
    }
}

// Escapes: the five short forms, other controls as \u00XX in upper-case hex.
fn quote(s: &str, out: &mut String) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{8}' => out.push_str("\\b"),
            '\t' => out.push_str("\\t"),
            '\u{c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04X}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}
