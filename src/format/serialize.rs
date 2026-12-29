//! Zapis dokumentu z powrotem do własnego formatu COLA/RDZA.
//!
//! Potrzebne tam, gdzie COLA pisze config (np. bloki transport /
//! trusted_keys w config.rdza): zapis robi `serialize`, a odczyt `parse`.
//! Roundtrip: `parse(&serialize(&doc))` daje ten sam dokument
//! (poza numerami linii).

use super::parser::{Block, Document, Value};

pub fn serialize(document: &Document) -> String {
    let mut out = String::new();
    for (i, block) in document.blocks.iter().enumerate() {
        if i > 0 {
            out.push('\n');
        }
        write_block(&mut out, block, 0);
    }
    out
}

fn write_block(out: &mut String, block: &Block, depth: usize) {
    let pad = "    ".repeat(depth);
    out.push_str(&pad);
    out.push_str(&block.name);
    out.push_str(" {\n");
    for assignment in &block.assignments {
        out.push_str(&pad);
        out.push_str("    ");
        out.push_str(&assignment.key);
        out.push_str(" = ");
        write_value(out, &assignment.value);
        out.push('\n');
    }
    for child in &block.children {
        write_block(out, child, depth + 1);
    }
    out.push_str(&pad);
    out.push_str("}\n");
}

fn write_value(out: &mut String, value: &Value) {
    match value {
        Value::String(s) => write_string(out, s),
        Value::Number(n) => out.push_str(n),
        Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Value::Ident(name) => out.push_str(name),
        Value::List(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                write_value(out, item);
            }
            out.push(']');
        }
    }
}

fn write_string(out: &mut String, s: &str) {
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => out.push_str("\\r"),
            other => out.push(other),
        }
    }
    out.push('"');
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::parser::parse;

    fn strip_lines(doc: &Document) -> Document {
        fn block(b: &Block) -> Block {
            Block {
                name: b.name.clone(),
                assignments: b
                    .assignments
                    .iter()
                    .map(|a| crate::format::parser::Assignment {
                        key: a.key.clone(),
                        value: a.value.clone(),
                        line: 0,
                    })
                    .collect(),
                children: b.children.iter().map(block).collect(),
                line: 0,
            }
        }
        Document {
            blocks: doc.blocks.iter().map(block).collect(),
        }
    }

    #[test]
    fn roundtrip_manifest_like() {
        let source = "package {\n    name = \"my-app\"\n    version = \"1.0.0\"\n    private = false\n    keywords = [\"rust\", \"cli\"]\n}\n\ndependencies {\n    some-library = \"^1.2\"\n}\n";
        let doc = parse(source).unwrap();
        let again = parse(&serialize(&doc)).unwrap();
        assert_eq!(strip_lines(&doc), strip_lines(&again));
    }

    #[test]
    fn roundtrip_nested_and_escapes() {
        let source = "transport {\n    tor = true\n    proxy = \"socks5h://127.0.0.1:9050\"\n    note = \"a \\\"quote\\\" and \\\\ slash\\nline\"\n    inner {\n        retries = 3\n        mode = fast\n    }\n}\n";
        let doc = parse(source).unwrap();
        let again = parse(&serialize(&doc)).unwrap();
        assert_eq!(strip_lines(&doc), strip_lines(&again));
    }

    #[test]
    fn empty_document_serializes_empty() {
        assert_eq!(serialize(&Document { blocks: vec![] }), "");
    }
}
