use std::{fs, path::Path};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Lang { C, Node, Python, Rust, Kotlin }

impl Lang {
    fn parse(s: &str) -> Result<Self, String> {
        match s.to_ascii_lowercase().as_str() {
            "c" => Ok(Self::C),
            "node" | "nodejs" | "javascript" | "js" => Ok(Self::Node),
            "python" | "py" => Ok(Self::Python),
            "rust" | "rs" => Ok(Self::Rust),
            "kotlin" | "kt" => Ok(Self::Kotlin),
            _ => Err(format!("unsupported language '{s}' (choose c, node, python, rust, kotlin)")),
        }
    }
    fn name(self) -> &'static str {
        match self { Self::C => "c", Self::Node => "node", Self::Python => "python", Self::Rust => "rust", Self::Kotlin => "kotlin" }
    }
}

#[derive(Debug)]
enum Stmt { Let { name: String, mutable: bool, value: String, ty: Option<String> }, Print(String), Return(Option<String>), Comment(String) }

fn ident(s: &str) -> bool {
    let mut chars = s.chars();
    matches!(chars.next(), Some(c) if c == '_' || c.is_ascii_alphabetic())
        && chars.all(|c| c == '_' || c.is_ascii_alphanumeric())
}

fn clean_expr(s: &str, line: usize) -> Result<String, String> {
    let e = s.trim().trim_end_matches(';').trim();
    if e.is_empty() { return Err(format!("line {line}: missing expression")); }
    if e.contains(';') || e.contains('{') || e.contains('}') || e.contains('\n') {
        return Err(format!("line {line}: compound expressions and statement blocks are outside the portable subset"));
    }
    Ok(e.to_string())
}

fn parse(source: &str, lang: Lang) -> Result<Vec<Stmt>, String> {
    let mut out = Vec::new();
    for (idx, raw) in source.lines().enumerate() {
        let n = idx + 1;
        let s = raw.trim();
        if s.is_empty() { continue; }
        if s.starts_with("//") || (lang == Lang::Python && s.starts_with('#')) {
            out.push(Stmt::Comment(s.trim_start_matches('/').trim_start_matches('#').trim().to_string()));
            continue;
        }
        if let Some(rest) = s.strip_prefix("return") {
            if rest.is_empty() || rest.starts_with(';') { out.push(Stmt::Return(None)); }
            else { out.push(Stmt::Return(Some(clean_expr(rest, n)?))); }
            continue;
        }
        let print_arg = match lang {
            Lang::Node if s.starts_with("console.log(") && s.ends_with(");") => Some(&s[12..s.len()-2]),
            Lang::Python if s.starts_with("print(") && s.ends_with(')') => Some(&s[6..s.len()-1]),
            Lang::Rust if s.starts_with("println!(") && s.ends_with(");") => {
                let inside = &s[9..s.len()-2];
                if let Some((format, value)) = inside.split_once(',') {
                    if format.trim() == "\"{}\""
                    { Some(value.trim()) }
                    else { return Err(format!("line {n}: Rust println! supports only the portable {{}} format placeholder")); }
                } else { Some(inside) }
            },
            Lang::Kotlin if s.starts_with("println(") && s.ends_with(')') => Some(&s[8..s.len()-1]),
            Lang::C if s.starts_with("printf(") && s.ends_with(");") => {
                let inside = &s[7..s.len()-2];
                if inside.starts_with('"') && inside.ends_with('"') && !inside.contains("%") { Some(inside) } else { return Err(format!("line {n}: portable C printf supports only a plain string literal")); }
            }
            _ => None,
        };
        if let Some(arg) = print_arg { out.push(Stmt::Print(clean_expr(arg, n)?)); continue; }

        let mut declaration = s;
        let mut mutable = true;
        let mut explicit_ty = None;
        match lang {
            Lang::Node => {
                if let Some(v) = declaration.strip_prefix("const ") { declaration = v; mutable = false; }
                else if let Some(v) = declaration.strip_prefix("let ") { declaration = v; }
                else if let Some(v) = declaration.strip_prefix("var ") { declaration = v; }
            }
            Lang::Rust => {
                if let Some(v) = declaration.strip_prefix("let mut ") { declaration = v; }
                else if let Some(v) = declaration.strip_prefix("let ") { declaration = v; mutable = false; }
            }
            Lang::Kotlin => {
                if let Some(v) = declaration.strip_prefix("val ") { declaration = v; mutable = false; }
                else if let Some(v) = declaration.strip_prefix("var ") { declaration = v; }
            }
            Lang::C => {
                for t in ["int ", "long ", "double ", "float ", "bool ", "char* ", "char *"] {
                    if let Some(v) = declaration.strip_prefix(t) { explicit_ty = Some(t.trim().to_string()); declaration = v; break; }
                }
            }
            Lang::Python => {}
        }
        if let Some((lhs, rhs)) = declaration.split_once('=') {
            let lhs = lhs.trim();
            let name = if lang == Lang::Rust || lang == Lang::Kotlin {
                lhs.split(':').next().unwrap_or(lhs).trim()
            } else { lhs };
            if !ident(name) { return Err(format!("line {n}: unsupported statement; expected a simple variable declaration or assignment")); }
            if explicit_ty.is_none() {
                if let Some((_, ty)) = lhs.split_once(':') { explicit_ty = Some(ty.trim().to_string()); }
            }
            out.push(Stmt::Let { name: name.into(), mutable, value: clean_expr(rhs, n)?, ty: explicit_ty });
            continue;
        }
        if lang == Lang::Python && declaration.split_whitespace().count() == 1 && ident(declaration) {
            return Err(format!("line {n}: unsupported Python statement"));
        }
        return Err(format!("line {n}: unsupported {} syntax; supported subset: variable assignments, print/println, return, comments", lang.name()));
    }
    Ok(out)
}

fn replace_words(expr: &str, pairs: &[(&str, &str)]) -> String {
    let chars: Vec<char> = expr.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '_' || chars[i].is_ascii_alphabetic() {
            let begin = i;
            i += 1;
            while i < chars.len() && (chars[i] == '_' || chars[i].is_ascii_alphanumeric()) { i += 1; }
            let word: String = chars[begin..i].iter().collect();
            out.push_str(pairs.iter().find(|(from, _)| *from == word).map(|(_, to)| *to).unwrap_or(&word));
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    out
}

fn expr_for(expr: &str, target: Lang) -> String {
    let e = expr.trim().trim_end_matches(';');
    let pairs: &[(&str, &str)] = match target {
        Lang::Python => &[("true", "True"), ("false", "False"), ("null", "None"), ("nil", "None")],
        Lang::Rust => &[("null", "None"), ("nil", "None")],
        Lang::C | Lang::Node | Lang::Kotlin => &[("True", "true"), ("False", "false"), ("None", "null")],
    };
    replace_words(e, pairs)
}

fn emit(stmts: &[Stmt], target: Lang) -> String {
    let mut lines = Vec::new();
    if target == Lang::C {
        lines.push("#include <stdio.h>".to_string());
        lines.push("#include <stdbool.h>".to_string());
        lines.push("#define COLA_PRINT(value) _Generic((value), char*: printf(\"%s\\n\", (value)), const char*: printf(\"%s\\n\", (value)), default: printf(\"%g\\n\", (double)(value)))".to_string());
        lines.push("int main(void) {".to_string());
    }
    for st in stmts {
        let line = match st {
            Stmt::Comment(c) => match target { Lang::Python => format!("# {c}"), _ => format!("// {c}") },
            Stmt::Let { name, mutable, value, ty } => {
                let v = expr_for(value, target);
                match target {
                    Lang::Python => format!("{name} = {v}"),
                    Lang::Node => format!("{} {name} = {v};", if *mutable { "let" } else { "const" }),
                    Lang::Rust => format!("let {}{name} = {v};", if *mutable { "mut " } else { "" }),
                    Lang::Kotlin => format!("{} {name} = {v}", if *mutable { "var" } else { "val" }),
                    Lang::C => {
                        let inferred = if v.starts_with('"') { "const char*" } else if v == "true" || v == "false" { "bool" } else if v.contains('.') { "double" } else { "int" };
                        let cty = ty.as_deref().map(|t| match t { "char*" | "char *" => "const char*", "bool" => "bool", "float" => "float", "double" => "double", "long" => "long", _ => "int" }).unwrap_or(inferred);
                        format!("{cty} {name} = {v};")
                    }
                }
            }
            Stmt::Print(v) => {
                let v = expr_for(v, target);
                match target {
                    Lang::Python => format!("print({v})"),
                    Lang::Node => format!("console.log({v});"),
                    Lang::Rust => format!("println!(\"{{}}\", {v});"),
                    Lang::Kotlin => format!("println({v})"),
                    Lang::C => format!("COLA_PRINT({v});"),
                }
            }
            Stmt::Return(v) => match (target, v) {
                (Lang::Python, Some(v)) => format!("return {}", expr_for(v, target)),
                (Lang::Python, None) => "return".into(),
                (_, Some(v)) => format!("return {};", expr_for(v, target)),
                (_, None) => "return;".into(),
            },
        };
        lines.push(line);
    }
    if target == Lang::C { lines.push("    return 0;".into()); lines.push("}".into()); }
    if target == Lang::Rust {
        lines.insert(0, "fn main() {".into());
        lines.push("}".into());
    }
    if target == Lang::Kotlin {
        lines.insert(0, "fun main() {".into());
        lines.push("}".into());
    }
    if target == Lang::Node { lines.insert(0, "'use strict';".into()); }
    lines.join("\n") + "\n"
}

pub fn run(args: &[String]) -> Result<(), String> {
    let mut from = None;
    let mut to = None;
    let mut input = None;
    let mut output = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--from" | "-f" => { i += 1; from = Some(args.get(i).ok_or("missing value for --from")?.as_str()); }
            "--to" | "-t" => { i += 1; to = Some(args.get(i).ok_or("missing value for --to")?.as_str()); }
            "--output" | "-o" => { i += 1; output = Some(args.get(i).ok_or("missing value for --output")?.as_str()); }
            "--help" | "-h" => { println!("Usage: cola translate --from <c|node|python|rust|kotlin> --to <language> <input-file> [--output <file>]"); return Ok(()); }
            x if x.starts_with('-') => return Err(format!("unknown option '{x}'")),
            x => { if input.replace(x).is_some() { return Err("only one input file is accepted".into()); } }
        }
        i += 1;
    }
    let from = Lang::parse(from.ok_or("required: --from <language>")?)?;
    let to = Lang::parse(to.ok_or("required: --to <language>")?)?;
    if from == to { return Err("source and target languages are identical".into()); }
    let input = input.ok_or("required: input file")?;
    let source = fs::read_to_string(input).map_err(|e| format!("cannot read {}: {e}", Path::new(input).display()))?;
    let ir = parse(&source, from)?;
    let translated = emit(&ir, to);
    if let Some(path) = output {
        fs::write(path, translated).map_err(|e| format!("cannot write {}: {e}", Path::new(path).display()))?;
        println!("Translated {} -> {}: {}", from.name(), to.name(), path);
    } else { print!("{translated}"); }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_five_languages_are_registered() {
        for name in ["c", "node", "python", "rust", "kotlin"] { assert!(Lang::parse(name).is_ok()); }
    }
    #[test]
    fn translates_python_to_node_and_back() {
        let ir = parse("count = 3\nprint(count)\n", Lang::Python).unwrap();
        let js = emit(&ir, Lang::Node);
        assert!(js.contains("let count = 3;"));
        assert!(js.contains("console.log(count);"));
        let back = parse("let count = 3;\nconsole.log(count);\n", Lang::Node).unwrap();
        assert!(emit(&back, Lang::Python).contains("count = 3"));
    }
    #[test]
    fn translates_between_rust_and_kotlin() {
        let ir = parse("let mut count = 3;\nprintln!(\"{}\", count);\n", Lang::Rust).unwrap();
        let kotlin = emit(&ir, Lang::Kotlin);
        assert!(kotlin.contains("var count = 3"));
        assert!(kotlin.contains("println(count)"));
    }
    #[test]
    fn every_language_pair_has_a_registered_translation_path() {
        let samples = [
            (Lang::C, "int value = 5;\nprintf(\"ready\");"),
            (Lang::Node, "let value = 5;\nconsole.log(value);"),
            (Lang::Python, "value = 5\nprint(value)"),
            (Lang::Rust, "let mut value = 5;\nprintln!(\"{}\", value);"),
            (Lang::Kotlin, "var value = 5\nprintln(value)"),
        ];
        for (source, text) in samples {
            let ir = parse(text, source).unwrap();
            for target in [Lang::C, Lang::Node, Lang::Python, Lang::Rust, Lang::Kotlin] {
                if source != target {
                    let output = emit(&ir, target);
                    assert!(!output.trim().is_empty(), "{} -> {}", source.name(), target.name());
                }
            }
        }
    }

    #[test]
    fn rejects_unknown_syntax_instead_of_silently_corrupting_it() {
        assert!(parse("while (true) { break; }", Lang::Rust).unwrap_err().contains("unsupported"));
    }
    #[test]
    fn translates_c_typed_declarations() {
        let ir = parse("int count = 7;\nprintf(\"ready\");", Lang::C).unwrap();
        let py = emit(&ir, Lang::Python);
        assert!(py.contains("count = 7"));
        assert!(py.contains("print(\"ready\")"));
    }
}
