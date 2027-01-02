//! The trust boundary: one root, and the provider told about it (issue 72,
//! Layer P phase 6a).
//!
//! # What a caller could do before this
//!
//! MEASURED 2027-01-02 on the first remote deployment: `provider/PROVIDER.toml`
//! pins `env_MCP_ALLOWED_PATHS = ""`, must-be-unset, for the reproducibility
//! of figures, and the provider's own banner says "no path validation is
//! performed". A submitted model could `include </etc/anything.scad>` or
//! `surface(file = ...)` anything OpenSCAD can open, spend unbounded time and
//! memory, and every tool took a path anywhere on the server's disk.
//!
//! # The boundary
//!
//! `WM_ROOT` names one directory. When it is set, every `model` argument must
//! resolve inside it, every file the model reaches (`include`, `use`,
//! `import`, `surface`) that resolves beside the model must resolve inside it
//! too, and the provider is started with `MCP_ALLOWED_PATHS` set from it so
//! the same rule holds for every file OpenSCAD actually reads -- the provider
//! enforces that on the dependency closure when the knob is set. A reference
//! that resolves nowhere beside the model is a library name, which the
//! provider resolves in its library directories and which its own check
//! covers. `WM_RENDER_TIMEOUT` and `WM_MAX_MEMORY_MB` bound the work the same
//! way, through the provider's knobs.
//!
//! When `WM_ROOT` is unset the server runs OPEN, as before, and says so on
//! stderr at start. That is the shape of a local single-user run on the box
//! the files live on, where the Unix account is the door; it is not a valid
//! shape for anything reachable by a second party, and `docs/using.md` says
//! so. The distinction is said rather than enforced because the server cannot
//! tell a gateway from a terminal, and a refusal to start would break the one
//! shape that is legitimately open.
//!
//! # Why the pin stays "unset"
//!
//! The pin says the OPERATOR's environment must not set these knobs, because
//! a knob set there is a statement about a binary the record never saw. The
//! server sets them on the CHILD, from `WM_ROOT`, and unions an operator
//! value if one is present; `tools/provider-verify.py` reads the operator's
//! environment and is unaffected. The axes record says which side owns each.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use wm_provider::scope::{RefKind, Scope};

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Boundary {
    /// The root every path must resolve inside; `None` is open.
    pub root: Option<PathBuf>,
    pub render_timeout_s: Option<u64>,
    pub max_memory_mb: Option<u64>,
    /// `WM_IDENTITY`: who every call on this deployment is from, as the
    /// operator set it. One process per identity is the shape; the
    /// gateway's bearer token is the door in front of it.
    pub identity: Option<String>,
}

static BOUNDARY: OnceLock<Boundary> = OnceLock::new();

/// The process's boundary, read from the environment once.
pub fn boundary() -> &'static Boundary {
    BOUNDARY.get_or_init(Boundary::from_env)
}

impl Boundary {
    /// `WM_ROOT`, `WM_RENDER_TIMEOUT` (seconds), `WM_MAX_MEMORY_MB`. A root
    /// that does not exist or cannot be canonicalized is kept as written, so
    /// that every path then fails to resolve inside it and the refusal names
    /// the root the operator set rather than silently running open.
    pub fn from_env() -> Boundary {
        let root = std::env::var("WM_ROOT")
            .ok()
            .filter(|r| !r.trim().is_empty())
            .map(|r| std::fs::canonicalize(&r).unwrap_or_else(|_| PathBuf::from(r)));
        let num = |k: &str| {
            std::env::var(k)
                .ok()
                .and_then(|v| v.trim().parse::<u64>().ok())
        };
        Boundary {
            root,
            render_timeout_s: num("WM_RENDER_TIMEOUT"),
            max_memory_mb: num("WM_MAX_MEMORY_MB"),
            identity: std::env::var("WM_IDENTITY")
                .ok()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty()),
        }
    }

    /// Put the deployment's identity on an envelope's provenance, in place.
    /// Called once, where every reply is assembled, so no tool can forget
    /// and no tool can lie. A value with no `provenance` object (a claim
    /// answer, a refusal at the door) is left as it is.
    pub fn stamp_caller(&self, envelope: &mut serde_json::Value) {
        let Some(id) = &self.identity else { return };
        if let Some(p) = envelope
            .get_mut("provenance")
            .and_then(|p| p.as_object_mut())
        {
            p.insert("caller".to_string(), serde_json::Value::String(id.clone()));
        }
    }

    pub fn is_open(&self) -> bool {
        self.root.is_none()
    }

    /// One line for stderr at start.
    pub fn announce(&self) -> String {
        match &self.root {
            None => "witness-marks: boundary OPEN (WM_ROOT unset): every path on this box is reachable by a caller; fit only for a local single-user run. See docs/using.md.".to_string(),
            Some(r) => format!(
                "witness-marks: boundary root {} (render timeout {}, memory {}); identity {}",
                r.display(),
                self.render_timeout_s.map_or("provider default".to_string(), |t| format!("{t} s")),
                self.max_memory_mb.map_or("provider default".to_string(), |m| format!("{m} MB")),
                self.identity.as_deref().unwrap_or("NONE (no caller in provenance)"),
            ),
        }
    }

    /// A canonical path, inside the root or refused naming both. The path is
    /// canonicalized FIRST so a symlink or a `..` that leaves the root is
    /// judged by where it lands, not by how it is spelled.
    pub fn admit(&self, path: &Path) -> Result<PathBuf, String> {
        let Some(root) = &self.root else {
            return Ok(path.to_path_buf());
        };
        let real = std::fs::canonicalize(path).map_err(|e| {
            format!(
                "{} cannot be resolved ({e}); the boundary root is {}",
                path.display(),
                root.display()
            )
        })?;
        if real.starts_with(root) {
            Ok(real)
        } else {
            Err(format!(
                "{} resolves to {}, outside the boundary root {}; a model and everything it reads must live inside the root",
                path.display(),
                real.display(),
                root.display()
            ))
        }
    }

    /// Every file the model reaches that resolved beside it and landed
    /// outside the root. A reference that resolved nowhere is a library name
    /// and is left to the provider's own check.
    pub fn admit_reaches(&self, scope: &Scope) -> Vec<String> {
        let Some(root) = &self.root else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for r in &scope.reached {
            let Some(p) = &r.resolved else { continue };
            let real = std::fs::canonicalize(p).unwrap_or_else(|_| p.clone());
            if !real.starts_with(root) {
                let kind = match r.reference.kind {
                    RefKind::Include => "include",
                    RefKind::Use => "use",
                    RefKind::Import => "import",
                    RefKind::Surface => "surface",
                };
                out.push(format!(
                    "{kind} <{}> (line {}) resolves to {}, outside the boundary root {}",
                    r.reference.path,
                    r.reference.line,
                    real.display(),
                    root.display()
                ));
            }
        }
        out
    }

    /// The provider's knobs, set on the CHILD from this boundary. An operator
    /// value already in the environment is kept and unioned, never replaced.
    pub fn provider_env(&self, operator_allowed: Option<&str>) -> Vec<(String, String)> {
        let mut env = Vec::new();
        if let Some(root) = &self.root {
            let mut paths = vec![root.to_string_lossy().into_owned()];
            if let Some(op) = operator_allowed {
                for p in op.split(':').map(str::trim).filter(|p| !p.is_empty()) {
                    if !paths.iter().any(|x| x == p) {
                        paths.push(p.to_string());
                    }
                }
            }
            env.push(("MCP_ALLOWED_PATHS".to_string(), paths.join(":")));
        }
        if let Some(t) = self.render_timeout_s {
            env.push(("MCP_RENDER_TIMEOUT".to_string(), t.to_string()));
        }
        if let Some(m) = self.max_memory_mb {
            env.push(("MCP_MAX_MEMORY_MB".to_string(), m.to_string()));
        }
        env
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("wm-boundary-{}-{}", std::process::id(), name));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("root/sub")).expect("mkdir");
        std::fs::create_dir_all(d.join("outside")).expect("mkdir");
        std::fs::write(d.join("root/in.scad"), "cube(1);\n").expect("write");
        std::fs::write(d.join("root/sub/deep.scad"), "cube(2);\n").expect("write");
        std::fs::write(d.join("outside/out.scad"), "cube(3);\n").expect("write");
        d
    }

    fn rooted(d: &Path) -> Boundary {
        Boundary {
            root: Some(std::fs::canonicalize(d.join("root")).expect("root")),
            render_timeout_s: Some(120),
            max_memory_mb: Some(2048),
            identity: Some("rook".into()),
        }
    }

    #[test]
    fn the_caller_is_stamped_on_provenance_and_nowhere_else_and_not_when_there_is_none() {
        let d = tmp("stamp");
        let b = rooted(&d);
        let mut env =
            serde_json::json!({"status": "ok", "provenance": {"kernel": "k"}, "value": 1});
        b.stamp_caller(&mut env);
        assert_eq!(env["provenance"]["caller"], "rook", "{env}");
        let mut bare = serde_json::json!({"status": "refused", "value": null, "warnings": ["x"]});
        b.stamp_caller(&mut bare);
        assert!(
            bare.get("caller").is_none() && bare.get("provenance").is_none(),
            "nothing invented: {bare}"
        );
        let open = Boundary::default();
        let mut env2 = serde_json::json!({"provenance": {"kernel": "k"}});
        open.stamp_caller(&mut env2);
        assert!(
            env2["provenance"].get("caller").is_none(),
            "no identity, no caller: {env2}"
        );
    }

    #[test]
    fn open_admits_anything_and_says_so() {
        let b = Boundary::default();
        assert!(b.is_open());
        assert!(
            b.admit(Path::new("/nonexistent/x.scad")).is_ok(),
            "open checks nothing, by design"
        );
        assert!(b.announce().contains("OPEN"));
        assert!(
            b.provider_env(None).is_empty(),
            "open sets no knob on the child"
        );
    }

    #[test]
    fn a_path_inside_the_root_is_admitted_canonical_and_one_outside_is_refused_naming_both() {
        let d = tmp("admit");
        let b = rooted(&d);
        let inside = b.admit(&d.join("root/sub/deep.scad")).expect("inside");
        assert!(inside.is_absolute() && inside.ends_with("root/sub/deep.scad"));
        let err = b.admit(&d.join("outside/out.scad")).expect_err("outside");
        assert!(err.contains("outside the boundary root"), "{err}");
        assert!(
            err.contains("out.scad") && err.contains("/root"),
            "names both: {err}"
        );
    }

    #[test]
    fn a_dot_dot_that_leaves_the_root_is_judged_by_where_it_lands() {
        let d = tmp("dotdot");
        let b = rooted(&d);
        let err = b
            .admit(&d.join("root/sub/../../outside/out.scad"))
            .expect_err("it lands outside");
        assert!(err.contains("outside the boundary root"), "{err}");
    }

    #[cfg(unix)]
    #[test]
    fn a_symlink_inside_the_root_pointing_out_is_refused() {
        let d = tmp("symlink");
        std::os::unix::fs::symlink(d.join("outside/out.scad"), d.join("root/link.scad"))
            .expect("ln");
        let b = rooted(&d);
        let err = b
            .admit(&d.join("root/link.scad"))
            .expect_err("the link lands outside");
        assert!(err.contains("outside the boundary root"), "{err}");
    }

    #[test]
    fn a_model_whose_include_lands_outside_the_root_is_named_with_its_line() {
        let d = tmp("reach");
        std::fs::write(
            d.join("root/m.scad"),
            "include <../outside/out.scad>\nuse <lib.scad>\ncube(1);\n",
        )
        .expect("write");
        let b = rooted(&d);
        let scope = Scope::read(&d.join("root/m.scad")).expect("reads");
        let bad = b.admit_reaches(&scope);
        assert_eq!(bad.len(), 1, "{bad:?}");
        assert!(
            bad[0].starts_with("include <../outside/out.scad> (line 1) resolves to"),
            "{}",
            bad[0]
        );
        assert!(bad[0].contains("outside the boundary root"));
    }

    #[test]
    fn a_reference_that_resolves_nowhere_is_a_library_and_is_left_to_the_provider() {
        let d = tmp("lib");
        std::fs::write(
            d.join("root/m.scad"),
            "include <BOSL2/std.scad>\ncube(1);\n",
        )
        .expect("write");
        let b = rooted(&d);
        let scope = Scope::read(&d.join("root/m.scad")).expect("reads");
        assert!(b.admit_reaches(&scope).is_empty());
    }

    #[test]
    fn the_child_gets_the_knobs_from_the_root_and_the_operator_value_is_kept() {
        let d = tmp("env");
        let b = rooted(&d);
        let env = b.provider_env(Some("/usr/local/share/openscad/libraries"));
        let allowed = env
            .iter()
            .find(|(k, _)| k == "MCP_ALLOWED_PATHS")
            .map(|(_, v)| v.clone())
            .expect("set");
        assert!(
            allowed.starts_with(
                &b.root
                    .as_ref()
                    .expect("rooted")
                    .to_string_lossy()
                    .into_owned()
            ),
            "{allowed}"
        );
        assert!(
            allowed.ends_with(":/usr/local/share/openscad/libraries"),
            "unioned, not replaced: {allowed}"
        );
        assert!(env.contains(&("MCP_RENDER_TIMEOUT".to_string(), "120".to_string())));
        assert!(env.contains(&("MCP_MAX_MEMORY_MB".to_string(), "2048".to_string())));
    }
}
