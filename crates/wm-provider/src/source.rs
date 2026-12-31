//! What a `.scad` file DECLARES, read lexically: its top-level parameters and
//! its modules. Layer E's `model.parameters` and `model.modules` are built on
//! this.
//!
//! # Lexical, and said so
//!
//! This reads lines, not a parse tree. It finds `name = value; // comment` at
//! brace depth zero, the Customizer group each sits under, and `module
//! name(args)` with the names of the file's own modules its body calls. It
//! does not evaluate anything, follow an `include`, or see a module defined
//! inside another. The provider's own `trace` makes the same admission of
//! itself ("lexical, file-scope constants only"), and a reader that claimed
//! more would be the thing §05 warns about: a plausible answer with nothing
//! behind it.

/// One top-level assignment.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Parameter {
    pub name: String,
    /// The right-hand side, verbatim, without the `;`.
    pub value: String,
    pub line: usize,
    /// The Customizer group (`/* [Name] */`) in force, if any.
    pub group: Option<String>,
    /// The `//` comment on the same line, trimmed, if any.
    pub comment: Option<String>,
    /// What the value looks like: `number`, `bool`, `string`, `vector`, or
    /// `expr` for anything this reader does not evaluate.
    pub kind: &'static str,
}

/// One `module` definition.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Module {
    pub name: String,
    /// The parameter list, verbatim, without the parentheses. Named for what
    /// it is: a client read `params`, found nothing, and reported the module
    /// parameterless (ibis, t4-007).
    pub params: String,
    pub line: usize,
    /// The file's own modules this body instantiates, in first-seen order.
    /// Only names defined in this file: a call to a library module is not
    /// known to be a module from here.
    pub calls: Vec<String>,
}

fn is_ident_start(c: char) -> bool {
    c.is_ascii_alphabetic() || c == '_' || c == '$'
}

fn is_ident(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_' || c == '$'
}

/// Strip a trailing `//` comment, returning (code, comment).
fn split_comment(line: &str) -> (&str, Option<&str>) {
    let mut in_str = false;
    let bytes = line.as_bytes();
    let mut i = 0;
    while i + 1 < bytes.len() {
        match bytes[i] {
            b'"' => in_str = !in_str,
            b'/' if !in_str && bytes[i + 1] == b'/' => {
                let c = line[i + 2..].trim();
                return (&line[..i], (!c.is_empty()).then_some(c));
            }
            _ => {}
        }
        i += 1;
    }
    (line, None)
}

fn kind_of(value: &str) -> &'static str {
    let v = value.trim();
    if v == "true" || v == "false" {
        "bool"
    } else if v.starts_with('"') {
        "string"
    } else if v.starts_with('[') {
        "vector"
    } else if v.parse::<f64>().is_ok() {
        "number"
    } else {
        "expr"
    }
}

/// Brace depth change of a code fragment, ignoring braces inside strings.
fn depth_delta(code: &str) -> i32 {
    let mut d = 0;
    let mut in_str = false;
    for c in code.chars() {
        match c {
            '"' => in_str = !in_str,
            '{' if !in_str => d += 1,
            '}' if !in_str => d -= 1,
            _ => {}
        }
    }
    d
}

/// The top-level parameters, in file order.
pub fn parameters(source: &str) -> Vec<Parameter> {
    let mut out = Vec::new();
    let mut depth: i32 = 0;
    let mut group: Option<String> = None;
    let mut in_block_comment = false;
    for (idx, raw) in source.lines().enumerate() {
        let line_no = idx + 1;
        let trimmed = raw.trim();
        if in_block_comment {
            if trimmed.contains("*/") {
                in_block_comment = false;
            }
            continue;
        }
        // `/* [Name] */`, `/*[Name]*/`, `/*[ Name ]*/`: the Customizer takes
        // every spelling, and a reader that took one of them missed two of
        // five headers in a stock example (ibis, t4-002).
        if let Some(rest) = trimmed
            .strip_prefix("/*")
            .map(str::trim_start)
            .and_then(|r| r.strip_prefix('['))
        {
            if let Some(label) = rest.split(']').next() {
                let label = label.trim();
                // `/* [Hidden] */` ends a group in the Customizer; here it is
                // a group like any other, named as written.
                group = (!label.is_empty()).then(|| label.to_string());
            }
            if !trimmed.contains("*/") {
                in_block_comment = true;
            }
            continue;
        }
        if trimmed.starts_with("/*") {
            if !trimmed.contains("*/") {
                in_block_comment = true;
            }
            continue;
        }
        let (code, comment) = split_comment(raw);
        let code_t = code.trim();
        if depth == 0 && !code_t.is_empty() {
            if let Some(p) = assignment(code_t, line_no, group.as_deref(), comment) {
                out.push(p);
            }
        }
        depth += depth_delta(code);
    }
    out
}

fn assignment(
    code: &str,
    line: usize,
    group: Option<&str>,
    comment: Option<&str>,
) -> Option<Parameter> {
    let mut chars = code.chars();
    let first = chars.next()?;
    if !is_ident_start(first) {
        return None;
    }
    let name_len = code.chars().take_while(|c| is_ident(*c)).count();
    let name = &code[..name_len];
    if name == "module" || name == "function" || name == "include" || name == "use" {
        return None;
    }
    let rest = code[name_len..].trim_start();
    let rest = rest.strip_prefix('=')?;
    if rest.starts_with('=') {
        return None; // a comparison, not an assignment
    }
    let value = rest.trim().strip_suffix(';')?.trim();
    Some(Parameter {
        name: name.to_string(),
        value: value.to_string(),
        line,
        group: group.map(str::to_string),
        comment: comment.map(str::to_string),
        kind: kind_of(value),
    })
}

/// The modules defined at the top level, with the file's own modules each
/// body calls.
pub fn modules(source: &str) -> Vec<Module> {
    // Pass one: the names, so a call can be recognized as a module of THIS
    // file and not a library's.
    let mut heads: Vec<(usize, String, String)> = Vec::new();
    let mut depth: i32 = 0;
    for (idx, raw) in source.lines().enumerate() {
        let (code, _) = split_comment(raw);
        let t = code.trim();
        if depth == 0 {
            if let Some(rest) = t.strip_prefix("module ") {
                let name_len = rest.chars().take_while(|c| is_ident(*c)).count();
                let name = rest[..name_len].to_string();
                let params = rest[name_len..]
                    .trim_start()
                    .strip_prefix('(')
                    .and_then(|a| a.split(')').next())
                    .unwrap_or("")
                    .trim()
                    .to_string();
                if !name.is_empty() {
                    heads.push((idx, name, params));
                }
            }
        }
        depth += depth_delta(code);
    }
    let names: Vec<String> = heads.iter().map(|h| h.1.clone()).collect();
    // Pass two: each body, from its head to the line that closes it.
    let lines: Vec<&str> = source.lines().collect();
    heads
        .into_iter()
        .map(|(start, name, params)| {
            let mut calls: Vec<String> = Vec::new();
            let mut d: i32 = 0;
            let mut opened = false;
            for raw in &lines[start..] {
                let (code, _) = split_comment(raw);
                for other in &names {
                    if *other == name {
                        continue;
                    }
                    if calls_name(code, other) && !calls.contains(other) {
                        calls.push(other.clone());
                    }
                }
                d += depth_delta(code);
                if d > 0 {
                    opened = true;
                }
                if opened && d <= 0 {
                    break;
                }
                if !opened && code.contains(';') {
                    break; // a module with no body
                }
            }
            Module {
                name,
                params,
                line: start + 1,
                calls,
            }
        })
        .collect()
}

/// Whether `code` instantiates `name`: the identifier followed by `(`, not
/// preceded by an identifier character and not after `module `.
fn calls_name(code: &str, name: &str) -> bool {
    let mut from = 0;
    while let Some(pos) = code[from..].find(name) {
        let at = from + pos;
        let before_ok = at == 0 || !is_ident(code[..at].chars().last().unwrap_or(' '));
        let after = &code[at + name.len()..];
        let after_ok = after.trim_start().starts_with('(');
        let defining = code[..at].trim_end().ends_with("module");
        if before_ok && after_ok && !defining {
            return true;
        }
        from = at + name.len();
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    const HARNESS: &str = include_str!("../../../tests/fixtures/can_cutter/can_cutter.scad");

    #[test]
    fn the_harnesss_parameters_are_read_with_group_comment_line_and_kind() {
        let ps = parameters(HARNESS);
        let can = ps.iter().find(|p| p.name == "can_dia").expect("can_dia");
        assert_eq!(can.line, 36);
        assert_eq!(can.value, "66");
        assert_eq!(can.kind, "number");
        assert_eq!(can.group.as_deref(), Some("Can"));
        assert_eq!(
            can.comment.as_deref(),
            Some("body diameter of the can (12 oz = 66)")
        );
        let legs = ps.iter().find(|p| p.name == "leg_at").expect("leg_at");
        assert_eq!(legs.kind, "vector");
        assert_eq!(legs.group.as_deref(), Some("Frame"));
        let derived = ps.iter().find(|p| p.name == "bore_r").expect("bore_r");
        assert_eq!(derived.kind, "expr", "{derived:?}");
        assert!(ps.len() > 40, "{}", ps.len());
    }

    #[test]
    fn an_assignment_inside_a_module_body_is_not_a_parameter() {
        let src = "a = 1;\nmodule m() {\n  b = 2;\n  cube(b);\n}\nc = 3;\n";
        let ps = parameters(src);
        let names: Vec<&str> = ps.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["a", "c"]);
    }

    #[test]
    fn a_comparison_and_a_commented_out_assignment_are_not_parameters() {
        let src = "a == 1;\n// b = 2;\n/* c = 3; */\nd = \"x // not a comment\"; // real\n";
        let ps = parameters(src);
        assert_eq!(ps.len(), 1, "{ps:?}");
        assert_eq!(ps[0].name, "d");
        assert_eq!(ps[0].kind, "string");
        assert_eq!(ps[0].comment.as_deref(), Some("real"));
    }

    /// t4-002: a stock example's headers were `/*[ Candle Stand ]*/` and
    /// `/*[Properties of support]*/`; a reader that took only `/* [` put one
    /// parameter in no group and two in the wrong one.
    #[test]
    fn every_customizer_header_spelling_names_a_group() {
        let src = "/*[ Candle Stand ]*/\nlength = 10;\n/* [ Candle Holder ]*/\nwidth = 4;\n/*[Properties of support]*/\nheightOfSupport = 3;\n";
        let ps = parameters(src);
        let groups: Vec<Option<&str>> = ps.iter().map(|p| p.group.as_deref()).collect();
        assert_eq!(
            groups,
            [
                Some("Candle Stand"),
                Some("Candle Holder"),
                Some("Properties of support")
            ],
            "{ps:?}"
        );
    }

    /// t4-007: a module head with a vector default, the brace on the next
    /// line and a function defined inside its body.
    #[test]
    fn a_module_with_a_vector_default_and_the_brace_on_the_next_line_keeps_its_params() {
        let src = "module jigsaw_puzzle_cuts(piece_size=50, pieces=[5,5], kerf=0.2, seed=8889)\n{\n    function js_sect(size, shift) = size + shift;\n    square(1);\n}\n";
        let ms = modules(src);
        assert_eq!(ms.len(), 1, "{ms:?}");
        assert_eq!(
            ms[0].params,
            "piece_size=50, pieces=[5,5], kerf=0.2, seed=8889"
        );
        assert_eq!(ms[0].line, 1);
    }

    #[test]
    fn modules_are_read_with_their_lines_args_and_own_calls() {
        let src = "module post(h, r = 2) {\n  cylinder(h = h, r = r);\n}\nmodule frame() {\n  post(10);\n  translate([5, 0, 0]) post(4);\n  cube(2);\n}\nmodule lonely();\n";
        let ms = modules(src);
        let names: Vec<&str> = ms.iter().map(|m| m.name.as_str()).collect();
        assert_eq!(names, ["post", "frame", "lonely"]);
        assert_eq!(ms[0].params, "h, r = 2");
        assert_eq!(ms[0].line, 1);
        assert!(
            ms[0].calls.is_empty(),
            "cylinder is not a module of this file"
        );
        assert_eq!(ms[1].calls, ["post"], "once, in first-seen order");
        assert_eq!(ms[2].line, 9);
    }

    #[test]
    fn the_harness_has_its_twenty_eight_modules() {
        let ms = modules(HARNESS);
        assert_eq!(
            ms.len(),
            28,
            "{:?}",
            ms.iter().map(|m| &m.name).collect::<Vec<_>>()
        );
        let cutter = ms.iter().find(|m| m.name == "cutter").expect("cutter");
        assert_eq!(cutter.line, 529);
        assert!(
            !cutter.calls.is_empty(),
            "the top-level assembly calls other modules: {cutter:?}"
        );
    }

    #[test]
    fn a_name_that_merely_contains_a_module_name_is_not_a_call() {
        let src = "module post() { cube(1); }\nmodule outpost() { cube(2); }\nmodule frame() {\n  outpost();\n}\n";
        let ms = modules(src);
        let frame = ms.iter().find(|m| m.name == "frame").expect("frame");
        assert_eq!(frame.calls, ["outpost"], "{frame:?}");
    }
}
