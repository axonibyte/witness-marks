//! What a `.scad` file REACHES, read lexically: its `include` and `use`
//! lines, where each resolves beside the model, what the resolved file
//! assigns at top level, and whether it DRAWS there.
//!
//! # Why this exists
//!
//! The first day of outside use (2026-12-31) produced a family of findings
//! about scope, all of them true statements about OpenSCAD or about the
//! provider's wrapper that the envelope said nothing about:
//!
//! * **Issue 65.** The provider hoists every `include`/`use` line to file
//!   scope and wraps the rest of the model in a module; a cut is
//!   `projection(cut = true) __model();`. An include that DRAWS is then
//!   instantiated at file scope, in 3-D, beside the 2-D projection, and
//!   OpenSCAD refuses the mix -- naming the user's file for source it never
//!   wrote (quill-008).
//! * **trace's third door (main/168).** The same hoist separates a model's
//!   `x = 42;` written after `include <f.scad>` from the modules `f.scad`
//!   defines: the assignment lands inside the module, the modules stay at
//!   file scope with their own `x`, and one file answers two tools two ways.
//! * **Issue 67.** `use` imports modules and functions and NOT variables, so
//!   a module reached through `use` reads its own file's assignments; an
//!   override at the model's scope never reaches it. A claim evaluated at
//!   file scope passed on 1.2 while the geometry cut 0.6 (ibis t1-008).
//!
//! # Lexical, one level deep, and said so
//!
//! Like [`crate::source`], this reads lines, not a parse tree, and it
//! follows a reference ONE level: the model's own includes and uses, each
//! resolved relative to the model's directory. A reference that does not
//! resolve there (a library on `OPENSCADPATH`, a missing file) is kept with
//! `resolved: None` and nothing is claimed about it. A reached file's own
//! `include`s are read ONE level further for their assignments alone (the
//! `use`d library that takes its constants from an include of its own is
//! the shape of ibis's t1-008); nothing deeper, and no drawing is counted
//! past the model's direct includes. A reader that claimed more would be
//! the thing §05 warns about.

use std::path::{Path, PathBuf};

use crate::source::{parameters, Parameter};

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum RefKind {
    Include,
    Use,
    /// `import("file")` -- a mesh or drawing OpenSCAD reads.
    Import,
    /// `surface(file = "file")` -- a heightmap OpenSCAD reads.
    Surface,
}

/// One `include <...>` or `use <...>` at brace depth zero.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct FileRef {
    pub kind: RefKind,
    /// The path as written between the angle brackets.
    pub path: String,
    pub line: usize,
}

/// A reference and what was read at the other end of it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Reached {
    pub reference: FileRef,
    /// Where it resolved beside the model; `None` for a library or a file
    /// that is not there, about which nothing further is claimed.
    pub resolved: Option<PathBuf>,
    /// Top-level assignments of the reached file and of its own includes,
    /// one level further (names only).
    pub assigns: Vec<String>,
    /// Lines of the reached file that instantiate geometry at depth zero.
    pub draws: Vec<usize>,
}

/// The model and everything it reaches one level out.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Scope {
    pub model: PathBuf,
    /// The model's own top-level assignments (names).
    pub assigns: Vec<String>,
    pub reached: Vec<Reached>,
}

fn strip_comment(line: &str) -> &str {
    // The same rule source.rs uses: a `//` outside a string ends the code.
    let bytes = line.as_bytes();
    let mut in_str = false;
    let mut i = 0;
    while i + 1 < bytes.len() {
        match bytes[i] {
            b'"' => in_str = !in_str,
            b'/' if !in_str && bytes[i + 1] == b'/' => return &line[..i],
            _ => {}
        }
        i += 1;
    }
    line
}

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

/// Walk the depth-zero code lines of a source, comments and block comments
/// removed, calling `f(line_no, code)` for each.
fn depth_zero(source: &str, mut f: impl FnMut(usize, &str)) {
    let mut depth: i32 = 0;
    let mut in_block = false;
    for (idx, raw) in source.lines().enumerate() {
        let mut line = raw.to_string();
        if in_block {
            match line.find("*/") {
                Some(end) => {
                    line = line[end + 2..].to_string();
                    in_block = false;
                }
                None => continue,
            }
        }
        // Inline block comments on one line are blanked; one that opens and
        // does not close ends the code for this line and the next ones.
        while let Some(start) = line.find("/*") {
            match line[start..].find("*/") {
                Some(len) => {
                    line = format!("{}{}", &line[..start], &line[start + len + 2..]);
                }
                None => {
                    line = line[..start].to_string();
                    in_block = true;
                    break;
                }
            }
        }
        let code = strip_comment(&line);
        if depth == 0 && !code.trim().is_empty() {
            f(idx + 1, code.trim());
        }
        depth += depth_delta(code);
    }
}

/// The `import(...)` and `surface(file = ...)` references of a source, at
/// any depth: a string literal argument to either. Lexical; a path built
/// from an expression is not seen and is the provider's `allowed_paths`
/// check's to catch on the files OpenSCAD actually read.
pub fn file_refs(source: &str) -> Vec<FileRef> {
    let mut out = Vec::new();
    let mut in_block = false;
    for (idx, raw) in source.lines().enumerate() {
        let mut line = raw.to_string();
        if in_block {
            match line.find("*/") {
                Some(end) => {
                    line = line[end + 2..].to_string();
                    in_block = false;
                }
                None => continue,
            }
        }
        while let Some(start) = line.find("/*") {
            match line[start..].find("*/") {
                Some(len) => line = format!("{}{}", &line[..start], &line[start + len + 2..]),
                None => {
                    line = line[..start].to_string();
                    in_block = true;
                    break;
                }
            }
        }
        let code = strip_comment(&line);
        for (word, kind) in [("import", RefKind::Import), ("surface", RefKind::Surface)] {
            let mut from = 0;
            while let Some(pos) = code[from..].find(word) {
                let at = from + pos;
                let alone =
                    at == 0 || !is_ident_char(code[..at].chars().next_back().unwrap_or(' '));
                let after = code[at + word.len()..].trim_start();
                if alone && after.starts_with('(') {
                    // the first string literal inside the call
                    let inner = &after[1..];
                    if let Some(q) = inner.find('"') {
                        if let Some(end) = inner[q + 1..].find('"') {
                            out.push(FileRef {
                                kind,
                                path: inner[q + 1..q + 1 + end].to_string(),
                                line: idx + 1,
                            });
                        }
                    }
                }
                from = at + word.len();
            }
        }
    }
    out
}

/// The `include` and `use` references of a source, at depth zero.
pub fn refs(source: &str) -> Vec<FileRef> {
    let mut out = Vec::new();
    depth_zero(source, |line, code| {
        // Several statements may share a line; each reference is its own.
        let mut rest = code;
        while let Some(pos) = rest.find('<') {
            let head = rest[..pos].trim_end();
            let kind = if head.ends_with("include") {
                Some(RefKind::Include)
            } else if head.ends_with("use") {
                Some(RefKind::Use)
            } else {
                None
            };
            let after = &rest[pos + 1..];
            let Some(close) = after.find('>') else { break };
            if let Some(kind) = kind {
                // The word must stand alone: `reuse <` is not `use <`.
                let word_start = head.len() - if kind == RefKind::Include { 7 } else { 3 };
                let alone = head[..word_start]
                    .chars()
                    .next_back()
                    .is_none_or(|c| !(c.is_alphanumeric() || c == '_'));
                if alone {
                    out.push(FileRef {
                        kind,
                        path: after[..close].trim().to_string(),
                        line,
                    });
                }
            }
            rest = &after[close + 1..];
        }
    });
    out
}

fn is_ident_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_' || c == '$'
}

/// Is this depth-zero statement an assignment `name = ...`?
fn is_assignment(code: &str) -> bool {
    let name_len = code.chars().take_while(|c| is_ident_char(*c)).count();
    if name_len == 0 {
        return false;
    }
    let rest = code[name_len..].trim_start();
    rest.starts_with('=') && !rest.starts_with("==")
}

/// Lines at depth zero that INSTANTIATE GEOMETRY: a module call, a
/// transformation, a control statement, with or without a modifier. Not
/// geometry: assignments, `module`/`function` definitions, `include`/`use`,
/// `echo` and `assert`, and bare braces.
///
/// Lexical: a line that continues a statement begun above (the `cube()`
/// under a `translate()` on its own line) is counted as well, which is
/// right -- it draws -- and a call to a function used as a statement would
/// be counted too, which OpenSCAD itself warns about.
pub fn draws(source: &str) -> Vec<usize> {
    let mut out = Vec::new();
    depth_zero(source, |line, code| {
        let code = code.trim_start_matches(['%', '#', '!', '*']);
        let code = code.trim_start();
        if code.is_empty() || code.starts_with('{') || code.starts_with('}') {
            return;
        }
        let word: String = code.chars().take_while(|c| is_ident_char(*c)).collect();
        if word.is_empty() {
            return;
        }
        if matches!(
            word.as_str(),
            "module" | "function" | "include" | "use" | "echo" | "assert" | "else"
        ) {
            // `else` belongs to an `if` already counted.
            return;
        }
        if is_assignment(code) {
            return;
        }
        let after = code[word.len()..].trim_start();
        if after.starts_with('(') || after.starts_with('{') || after.starts_with(';') {
            out.push(line);
        }
    });
    out
}

/// The identifiers an expression names, for asking whether a `use`d file
/// assigns any of them. Lexical: words that are not numbers or keywords.
pub fn identifiers(expr: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut in_str = false;
    let flush = |cur: &mut String, out: &mut Vec<String>| {
        if !cur.is_empty() {
            let first = cur.chars().next().unwrap_or('0');
            if !first.is_ascii_digit()
                && !matches!(
                    cur.as_str(),
                    "true" | "false" | "undef" | "let" | "each" | "for" | "if" | "else"
                )
                && !out.contains(cur)
            {
                out.push(cur.clone());
            }
            cur.clear();
        }
    };
    for c in expr.chars() {
        if c == '"' {
            in_str = !in_str;
            flush(&mut cur, &mut out);
            continue;
        }
        if in_str {
            continue;
        }
        if is_ident_char(c)
            || (c == '.' && !cur.is_empty() && cur.chars().all(|x| x.is_ascii_digit()))
        {
            cur.push(c);
        } else {
            flush(&mut cur, &mut out);
        }
    }
    flush(&mut cur, &mut out);
    out
}

fn names(params: &[Parameter]) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    for p in params {
        if !v.contains(&p.name) {
            v.push(p.name.clone());
        }
    }
    v
}

impl Scope {
    /// Read a model and what it reaches one level out. The model must be
    /// readable; a reached file that is not leaves `resolved: None`.
    pub fn read(model: &Path) -> std::io::Result<Scope> {
        let source = std::fs::read_to_string(model)?;
        Ok(Self::from_source(model, &source))
    }

    /// The same, for a model whose text is already in hand. `model` still
    /// decides where relative references resolve.
    pub fn from_source(model: &Path, source: &str) -> Scope {
        let dir = model.parent().map(Path::to_path_buf).unwrap_or_default();
        let mut all = refs(source);
        all.extend(file_refs(source));
        let reached = all
            .into_iter()
            .map(|reference| {
                let candidate = dir.join(&reference.path);
                match std::fs::read_to_string(&candidate) {
                    Ok(text) => {
                        // A reached file's OWN includes are read for their
                        // assignments, one level further, because that is
                        // exactly the shape of ibis's t1-008: the `use`d
                        // library reads its constants from an include of its
                        // own, and those are the values its modules build
                        // with. Resolved relative to the reached file, not
                        // the model. Their drawing is not counted: only the
                        // model's direct includes are hoisted beside a cut.
                        let mut assigns = names(&parameters(&text));
                        let own_dir = candidate
                            .parent()
                            .map(Path::to_path_buf)
                            .unwrap_or_default();
                        for nested in refs(&text) {
                            if nested.kind != RefKind::Include {
                                continue;
                            }
                            if let Ok(inner) = std::fs::read_to_string(own_dir.join(&nested.path)) {
                                for n in names(&parameters(&inner)) {
                                    if !assigns.contains(&n) {
                                        assigns.push(n);
                                    }
                                }
                            }
                        }
                        Reached {
                            reference,
                            resolved: Some(candidate),
                            assigns,
                            draws: draws(&text),
                        }
                    }
                    Err(_) => Reached {
                        reference,
                        resolved: None,
                        assigns: Vec::new(),
                        draws: Vec::new(),
                    },
                }
            })
            .collect();
        Scope {
            model: model.to_path_buf(),
            assigns: names(&parameters(source)),
            reached,
        }
    }

    fn shown(r: &Reached) -> String {
        match &r.resolved {
            Some(p) => p
                .file_name()
                .map(|f| f.to_string_lossy().into_owned())
                .unwrap_or_else(|| r.reference.path.clone()),
            None => r.reference.path.clone(),
        }
    }

    /// Issue 65: includes that DRAW, which the provider's wrapper hoists to
    /// file scope beside a cut. One line per offending include, with the
    /// lines that draw and the remedy.
    pub fn hoisted_drawing(&self) -> Vec<String> {
        self.reached
            .iter()
            .filter(|r| r.reference.kind == RefKind::Include && !r.draws.is_empty())
            .map(|r| {
                let lines: Vec<String> = r.draws.iter().take(5).map(|l| l.to_string()).collect();
                format!(
                    "include <{}> (line {}) draws at its top level (line{} {}{}); the provider hoists every include to file scope and wraps the rest of the model in a module, so that geometry lands in 3-D beside the 2-D cut and OpenSCAD refuses the mix. Wrap {}'s drawing in a module, or bring it in with `use`",
                    r.reference.path,
                    r.reference.line,
                    if r.draws.len() == 1 { "" } else { "s" },
                    lines.join(", "),
                    if r.draws.len() > 5 { ", ..." } else { "" },
                    Self::shown(r),
                )
            })
            .collect()
    }

    /// trace's third door and quill-004: a name the model assigns at its top
    /// level that an included file ALSO assigns. In plain OpenSCAD the later
    /// assignment wins at file scope; under the provider's wrapper the
    /// include is hoisted first and the model's assignment lands inside the
    /// module, so the included file's modules read THEIR value either way.
    pub fn reassigned_includes(&self) -> Vec<String> {
        let mut out = Vec::new();
        for r in &self.reached {
            if r.reference.kind != RefKind::Include {
                continue;
            }
            for name in &r.assigns {
                if self.assigns.contains(name) {
                    out.push(format!(
                        "{name} is assigned both in this model and in include <{}> (line {}); modules defined in {} read the value {} assigns, not this model's -- the provider's wrapper hoists the include apart from the model's assignment. Pass {name} as a parameter instead: parameters reach both scopes",
                        r.reference.path,
                        r.reference.line,
                        Self::shown(r),
                        Self::shown(r),
                    ));
                }
            }
        }
        out
    }

    /// Issue 67: names (a claim's inputs, the identifiers of its expression)
    /// that a `use`d file assigns. A module reached through `use` reads its
    /// own file's value; an override at the model's scope never reaches it,
    /// so a claim evaluated on the override describes a variable and not the
    /// geometry that module builds.
    pub fn shadowed_by_use(&self, names: &[&str]) -> Vec<String> {
        let mut out = Vec::new();
        for r in &self.reached {
            if r.reference.kind != RefKind::Use {
                continue;
            }
            for name in names {
                if r.assigns.iter().any(|a| a == name) {
                    out.push(format!(
                        "{name} is also assigned in use <{}> (line {}): `use` imports modules and functions and not variables, so geometry built by {}'s modules reads ITS {name}, and an override of {name} here reaches the expression but never that geometry",
                        r.reference.path,
                        r.reference.line,
                        Self::shown(r),
                    ));
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MODEL: &str = r#"// a model that reaches two files
include <drawn.scad>   // the include that draws
use <lib.scad>
d_div = 1.2;
/* include <not_this.scad> */
wall = 2; // not an assignment of interest
module body() { cube([10, 10, wall]); }
body();
cgs();
"#;

    #[test]
    fn refs_are_read_at_depth_zero_and_not_in_comments() {
        let r = refs(MODEL);
        assert_eq!(r.len(), 2, "{r:?}");
        assert_eq!(
            r[0],
            FileRef {
                kind: RefKind::Include,
                path: "drawn.scad".into(),
                line: 2
            }
        );
        assert_eq!(
            r[1],
            FileRef {
                kind: RefKind::Use,
                path: "lib.scad".into(),
                line: 3
            }
        );
    }

    #[test]
    fn a_word_that_merely_ends_in_use_is_not_a_reference() {
        assert!(refs("reuse <x.scad>;\n").is_empty());
        assert_eq!(
            refs("include<a.scad> use <b.scad>\n").len(),
            2,
            "two on one line"
        );
    }

    #[test]
    fn drawing_is_a_depth_zero_instantiation_and_nothing_else() {
        let d = draws(MODEL);
        assert_eq!(
            d,
            vec![8, 9],
            "body(); and cgs(); draw; definitions and assignments do not: {d:?}"
        );
        assert_eq!(
            draws("%translate([1,2,3]) cube(1);\n"),
            vec![1],
            "a modifier still draws"
        );
        assert!(draws(
            "echo(\"x\");\nassert(true);\nx = 1;\nmodule m() { cube(1); }\nfunction f() = 1;\n"
        )
        .is_empty());
        assert_eq!(
            draws("if (x) {\n  cube(1);\n} else {\n  sphere(1);\n}\n"),
            vec![1],
            "a control statement draws, once"
        );
        assert_eq!(
            draws("translate([0,0,1])\n  cube(1);\n"),
            vec![1, 2],
            "a continuation line counts too, and says so in the doc"
        );
    }

    #[test]
    fn import_and_surface_file_arguments_are_read_at_any_depth_and_not_in_comments() {
        let src = "module m() {\n  import(\"parts/wheel.stl\");\n}\n// import(\"no.stl\")\nsurface(file = \"h.dat\", center = true);\n/* surface(file=\"no.dat\") */\nimportant = 1;\n";
        let r = file_refs(src);
        assert_eq!(r.len(), 2, "{r:?}");
        assert_eq!(
            r[0],
            FileRef {
                kind: RefKind::Import,
                path: "parts/wheel.stl".into(),
                line: 2
            }
        );
        assert_eq!(
            r[1],
            FileRef {
                kind: RefKind::Surface,
                path: "h.dat".into(),
                line: 5
            }
        );
    }

    #[test]
    fn an_import_is_reached_beside_an_include_and_resolved_beside_the_model() {
        let d = std::env::temp_dir().join(format!("wm-scope-import-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).expect("mkdir");
        std::fs::write(d.join("wheel.stl"), "solid x\nendsolid x\n").expect("write");
        let s = Scope::from_source(
            &d.join("m.scad"),
            "include <lib.scad>\nimport(\"wheel.stl\");\n",
        );
        assert_eq!(s.reached.len(), 2, "{s:?}");
        assert_eq!(s.reached[1].reference.kind, RefKind::Import);
        assert!(
            s.reached[1].resolved.is_some(),
            "the mesh beside the model resolves: {:?}",
            s.reached[1]
        );
    }

    #[test]
    fn identifiers_of_an_expression() {
        assert_eq!(
            identifiers("d_div / 2 + wall*1.5e3 - f(x, \"s\")"),
            vec!["d_div", "wall", "f", "x"]
        );
        assert_eq!(identifiers("$fn"), vec!["$fn"]);
    }

    fn fixture_dir() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR").trim_end_matches("/crates/wm-provider"))
            .join("tests/fixtures/scope")
    }

    #[test]
    fn the_scope_fixture_reaches_a_drawing_include_and_a_used_library() {
        let s = Scope::read(&fixture_dir().join("model.scad")).expect("the fixture is there");
        assert_eq!(s.reached.len(), 2, "{s:?}");
        let inc = &s.reached[0];
        assert_eq!(inc.reference.kind, RefKind::Include);
        assert!(inc.resolved.is_some(), "drawn.scad is beside the model");
        assert!(!inc.draws.is_empty(), "drawn.scad draws at its top level");
        assert!(inc.assigns.contains(&"d_div".to_string()));
        let used = &s.reached[1];
        assert_eq!(used.reference.kind, RefKind::Use);
        assert!(
            used.assigns.contains(&"d_div".to_string()),
            "lib.scad assigns d_div for itself: {used:?}"
        );
    }

    #[test]
    fn hoisted_drawing_names_the_include_its_lines_and_the_remedy() {
        let s = Scope::read(&fixture_dir().join("model.scad")).expect("fixture");
        let w = s.hoisted_drawing();
        assert_eq!(w.len(), 1, "{w:?}");
        assert!(
            w[0].contains("drawn.scad") && w[0].contains("hoists") && w[0].contains("`use`"),
            "{}",
            w[0]
        );
    }

    #[test]
    fn a_name_assigned_in_model_and_include_is_said_with_the_mechanism() {
        let s = Scope::read(&fixture_dir().join("model.scad")).expect("fixture");
        let w = s.reassigned_includes();
        assert_eq!(w.len(), 1, "{w:?}");
        assert!(w[0].starts_with("d_div is assigned both"), "{}", w[0]);
        assert!(w[0].contains("hoists the include apart"), "{}", w[0]);
    }

    #[test]
    fn a_name_a_used_file_assigns_is_said_and_one_it_does_not_is_not() {
        let s = Scope::read(&fixture_dir().join("model.scad")).expect("fixture");
        assert_eq!(
            s.shadowed_by_use(&["d_div", "wall"]).len(),
            1,
            "{:?}",
            s.shadowed_by_use(&["d_div", "wall"])
        );
        assert!(s.shadowed_by_use(&["wall"]).is_empty());
        assert!(s.shadowed_by_use(&["d_div"])[0]
            .contains("`use` imports modules and functions and not variables"));
    }

    #[test]
    fn a_reference_that_resolves_nowhere_beside_the_model_claims_nothing() {
        let s = Scope::from_source(
            Path::new("/nonexistent/dir/m.scad"),
            "include <BOSL2/std.scad>\nx = 1;\ncube(x);\n",
        );
        assert_eq!(s.reached.len(), 1);
        assert!(s.reached[0].resolved.is_none());
        assert!(
            s.hoisted_drawing().is_empty(),
            "nothing is claimed about a library"
        );
        assert!(s.reassigned_includes().is_empty());
    }
}
