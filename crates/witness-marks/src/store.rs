//! The project store: the durable unit under the boundary (Layer P 6c,
//! issue 74).
//!
//! A PROJECT IS THE BIKE, AND IT OUTLIVES EVERY CONNECTION. It lives at
//! `<root>/<identity>/<project>/` as
//!
//! ```text
//! files/<name>               the working copy, which is what OpenSCAD and
//!                            the provider read, so includes between the
//!                            project's files resolve as plain files
//! .wm/blobs/<sha256>         every version of every file, by content
//! .wm/history/<name>.jsonl   append-only: one line per event on the file
//! .wm/pointer/<name>         the version the working copy is at
//! .wm/journal.jsonl          what this project's tools answered, by hash
//! ```
//!
//! Nothing that is the project is held in process memory. A connection, a
//! restart, a month: `open` reads what is there.
//!
//! # Crash-safe by order
//!
//! A blob is written whole to a temporary name and renamed into place before
//! anything names it; the working copy is replaced by rename; the history
//! line is appended; the pointer is written last, by rename. A crash between
//! any two of those leaves a state `open` can read: at worst a blob nobody
//! names, which the operator's reaper may collect.
//!
//! # `if_hash`
//!
//! Every write carries the hash of the bytes the writer last read. A stale
//! one refuses: that is staleness propagation applied to the file itself,
//! and it is what lets two connections share one project without clobbering
//! each other silently. A write with no `if_hash` is allowed only for a file
//! that does not exist yet.
//!
//! # Undo and redo
//!
//! The history is a list of versions; the pointer is an index into it. Undo
//! moves the pointer back and restores the working copy from that version's
//! blob; redo moves it forward. A new write after an undo truncates the
//! versions past the pointer -- and records that it did, as its own event,
//! because a history that silently loses versions is the thing this store
//! exists to refuse. Delete is a version whose blob is absent: the listing
//! loses the name, the history keeps everything, undo brings it back.
//!
//! # Names
//!
//! A file name is relative, has no `..` segment, does not begin with `/` or
//! `.wm`, and names no empty segment. Directories are implicit.

use std::fs;
use std::path::{Path, PathBuf};

use wm_provider::artifact;

use serde::{Deserialize, Serialize};
use wm_envelope::sha256_hex;

/// One event on one file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Event {
    pub version: u64,
    /// The bytes' hash, or `None` for a delete.
    pub hash: Option<String>,
    pub at: String,
    /// The identity that did it, as the deployment knows it.
    pub by: String,
    /// The tool that did it: `model.write`, `model.patch`, `model.undo`...
    pub tool: String,
    /// What happened: `write`, `patch`, `delete`, `undo`, `redo`, `truncate`
    /// (versions past the pointer dropped by a new write after an undo).
    pub op: String,
    /// For `truncate`: the versions that were dropped.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dropped: Vec<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FileState {
    pub file: String,
    pub hash: Option<String>,
    pub version: u64,
}

/// One project on disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Store {
    pub dir: PathBuf,
    pub identity: String,
    pub project: String,
}

fn valid_segment(s: &str) -> bool {
    !s.is_empty() && s != "." && s != ".." && !s.contains('\0')
}

/// A project name: one segment, no dots-only, no slash.
pub fn valid_project_name(name: &str) -> Result<(), String> {
    if !valid_segment(name) || name.contains('/') || name.starts_with('.') {
        return Err(format!(
            "{name:?} is not a project name: one segment, not beginning with a dot"
        ));
    }
    Ok(())
}

/// A file name inside a project.
pub fn valid_file_name(name: &str) -> Result<(), String> {
    if name.is_empty() || name.starts_with('/') {
        return Err(format!(
            "{name:?} is not a file name inside the project: it must be relative"
        ));
    }
    if name.split('/').any(|seg| !valid_segment(seg)) {
        return Err(format!(
            "{name:?} is not a file name inside the project: no empty, `.` or `..` segment"
        ));
    }
    if name == ".wm" || name.starts_with(".wm/") {
        return Err(format!(
            "{name:?} is the store's own directory, not a file of the project"
        ));
    }
    Ok(())
}

fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    artifact::replace_atomic(path, bytes).map_err(|e| format!("{e:#}"))
}

impl Store {
    /// Open or create the project `<root>/<identity>/<project>/`.
    pub fn open(root: &Path, identity: &str, project: &str) -> Result<Store, String> {
        valid_project_name(project)?;
        if !valid_segment(identity) || identity.contains('/') {
            return Err(format!("{identity:?} is not an identity"));
        }
        let dir = root.join(identity).join(project);
        for sub in ["files", ".wm/blobs", ".wm/history", ".wm/pointer"] {
            artifact::ensure_dir(&dir.join(sub)).map_err(|e| format!("{e:#}"))?;
        }
        Ok(Store {
            dir,
            identity: identity.to_string(),
            project: project.to_string(),
        })
    }

    /// The projects an identity holds, by name.
    pub fn list(root: &Path, identity: &str) -> Result<Vec<String>, String> {
        let dir = root.join(identity);
        let mut out = Vec::new();
        if let Ok(rd) = fs::read_dir(&dir) {
            for e in rd.flatten() {
                let name = e.file_name().to_string_lossy().into_owned();
                if e.path().join(".wm").is_dir() && valid_project_name(&name).is_ok() {
                    out.push(name);
                }
            }
        }
        out.sort();
        Ok(out)
    }

    /// Remove a project whole. The owner's act, and the only way one goes.
    pub fn delete_project(root: &Path, identity: &str, project: &str) -> Result<(), String> {
        valid_project_name(project)?;
        let dir = root.join(identity).join(project);
        if !dir.join(".wm").is_dir() {
            return Err(format!("no project {project:?} for {identity}"));
        }
        fs::remove_dir_all(&dir).map_err(|e| format!("cannot delete {}: {e}", dir.display()))
    }

    pub fn working_path(&self, file: &str) -> Result<PathBuf, String> {
        valid_file_name(file)?;
        Ok(self.dir.join("files").join(file))
    }

    fn history_path(&self, file: &str) -> PathBuf {
        self.dir
            .join(".wm/history")
            .join(format!("{}.jsonl", file.replace('/', "%2F")))
    }

    fn pointer_path(&self, file: &str) -> PathBuf {
        self.dir.join(".wm/pointer").join(file.replace('/', "%2F"))
    }

    fn blob_path(&self, hash: &str) -> PathBuf {
        self.dir.join(".wm/blobs").join(hash)
    }

    /// Every event on a file, oldest first.
    pub fn history(&self, file: &str) -> Result<Vec<Event>, String> {
        valid_file_name(file)?;
        let p = self.history_path(file);
        let Ok(text) = fs::read_to_string(&p) else {
            return Ok(Vec::new());
        };
        text.lines()
            .filter(|l| !l.trim().is_empty())
            .map(|l| {
                serde_json::from_str::<Event>(l)
                    .map_err(|e| format!("history of {file} line unreadable: {e}"))
            })
            .collect()
    }

    /// The versions (writes, patches, deletes) in order, without the undo,
    /// redo and truncate events, and minus the versions a truncate dropped.
    fn versions(&self, file: &str) -> Result<Vec<Event>, String> {
        let all = self.history(file)?;
        let mut dropped: Vec<u64> = Vec::new();
        for e in &all {
            if e.op == "truncate" {
                dropped.extend(&e.dropped);
            }
        }
        Ok(all
            .into_iter()
            .filter(|e| matches!(e.op.as_str(), "write" | "patch" | "delete"))
            .filter(|e| !dropped.contains(&e.version))
            .collect())
    }

    /// The pointer: the version the working copy is at, or 0 for none.
    fn pointer(&self, file: &str) -> u64 {
        fs::read_to_string(self.pointer_path(file))
            .ok()
            .and_then(|s| s.trim().parse().ok())
            .unwrap_or(0)
    }

    /// What the working copy is now: its hash and version, or absent.
    pub fn state(&self, file: &str) -> Result<FileState, String> {
        let path = self.working_path(file)?;
        let version = self.pointer(file);
        let hash = fs::read(&path).ok().map(|b| sha256_hex(&b));
        Ok(FileState {
            file: file.to_string(),
            hash,
            version,
        })
    }

    /// Every file in the working copy, with its state.
    pub fn files(&self) -> Result<Vec<FileState>, String> {
        let base = self.dir.join("files");
        let mut names = Vec::new();
        fn walk(base: &Path, dir: &Path, out: &mut Vec<String>) {
            if let Ok(rd) = fs::read_dir(dir) {
                for e in rd.flatten() {
                    let p = e.path();
                    if p.is_dir() {
                        walk(base, &p, out);
                    } else if let Ok(rel) = p.strip_prefix(base) {
                        out.push(rel.to_string_lossy().replace('\\', "/"));
                    }
                }
            }
        }
        walk(&base, &base, &mut names);
        names.sort();
        names.into_iter().map(|n| self.state(&n)).collect()
    }

    /// A hash over the sorted `name:hash` lines: the project's identity.
    pub fn root_hash(&self) -> Result<String, String> {
        let lines: Vec<String> = self
            .files()?
            .into_iter()
            .map(|f| format!("{}:{}", f.file, f.hash.unwrap_or_default()))
            .collect();
        Ok(sha256_hex(lines.join("\n").as_bytes()))
    }

    /// The working copy's text and state.
    pub fn read(&self, file: &str) -> Result<(String, FileState), String> {
        let path = self.working_path(file)?;
        let text =
            fs::read_to_string(&path).map_err(|e| format!("{file} is not in the project: {e}"))?;
        Ok((text, self.state(file)?))
    }

    fn append(&self, file: &str, e: &Event) -> Result<(), String> {
        let line = serde_json::to_string(e).map_err(|x| x.to_string())?;
        artifact::append_line(&self.history_path(file), &line)
            .map_err(|x| format!("history of {file}: {x:#}"))
    }

    fn set_pointer(&self, file: &str, version: u64) -> Result<(), String> {
        write_atomic(&self.pointer_path(file), version.to_string().as_bytes())
    }

    /// The `if_hash` rule: the working copy's hash must be what the writer
    /// last read; a file that does not exist takes a write with none.
    fn check_if_hash(&self, file: &str, if_hash: Option<&str>) -> Result<(), String> {
        let current = self.state(file)?;
        match (current.hash.as_deref(), if_hash) {
            (None, None) => Ok(()),
            (None, Some(h)) => Err(format!("{file} does not exist in the project, yet if_hash {h} was given; a new file takes no if_hash")),
            (Some(_), None) => Err(format!("{file} exists (version {}); a write over it needs if_hash, the hash you last read", current.version)),
            (Some(cur), Some(h)) if cur == h => Ok(()),
            (Some(cur), Some(h)) => Err(format!("{file} has moved: you read {h}, it is now {cur} (version {}); read it again before writing", current.version)),
        }
    }

    /// Drop the versions past the pointer (a write after an undo), recording
    /// what was dropped. Returns the new version number to use.
    fn truncate_redo(&self, file: &str, by: &str, tool: &str, at: &str) -> Result<u64, String> {
        let versions = self.versions(file)?;
        let ptr = self.pointer(file);
        let dropped: Vec<u64> = versions
            .iter()
            .map(|v| v.version)
            .filter(|v| *v > ptr)
            .collect();
        let next = versions.iter().map(|v| v.version).max().unwrap_or(0) + 1;
        if !dropped.is_empty() {
            self.append(
                file,
                &Event {
                    version: next,
                    hash: None,
                    at: at.to_string(),
                    by: by.to_string(),
                    tool: tool.to_string(),
                    op: "truncate".to_string(),
                    dropped,
                },
            )?;
        }
        Ok(next)
    }

    /// Write a file whole. Returns the new state.
    pub fn write(
        &self,
        file: &str,
        bytes: &[u8],
        if_hash: Option<&str>,
        by: &str,
        tool: &str,
        at: &str,
    ) -> Result<FileState, String> {
        self.write_op(
            file,
            bytes,
            if_hash,
            &Meta {
                by,
                tool,
                at,
                op: "write",
            },
        )
    }

    fn write_op(
        &self,
        file: &str,
        bytes: &[u8],
        if_hash: Option<&str>,
        meta: &Meta<'_>,
    ) -> Result<FileState, String> {
        let (by, tool, at, op) = (meta.by, meta.tool, meta.at, meta.op);
        let path = self.working_path(file)?;
        self.check_if_hash(file, if_hash)?;
        let hash = sha256_hex(bytes);
        // 1. the blob, 2. the working copy, 3. the history line, 4. the pointer
        let blob = self.blob_path(&hash);
        if !blob.exists() {
            write_atomic(&blob, bytes)?;
        }
        let version = self.truncate_redo(file, by, tool, at)?;
        write_atomic(&path, bytes)?;
        self.append(
            file,
            &Event {
                version,
                hash: Some(hash.clone()),
                at: at.to_string(),
                by: by.to_string(),
                tool: tool.to_string(),
                op: op.to_string(),
                dropped: Vec::new(),
            },
        )?;
        self.set_pointer(file, version)?;
        Ok(FileState {
            file: file.to_string(),
            hash: Some(hash),
            version,
        })
    }

    /// Anchored replacements over the working copy. Every `find` must occur
    /// exactly once (or `nth` names which occurrence); otherwise nothing is
    /// written and the refusal says how many times it occurred.
    pub fn patch(
        &self,
        file: &str,
        edits: &[Edit],
        if_hash: &str,
        by: &str,
        tool: &str,
        at: &str,
    ) -> Result<FileState, String> {
        let (mut text, _) = self.read(file)?;
        self.check_if_hash(file, Some(if_hash))?;
        if edits.is_empty() {
            return Err("patch carries no edits".to_string());
        }
        for (i, e) in edits.iter().enumerate() {
            if e.find.is_empty() {
                return Err(format!("edit {i}: find is empty"));
            }
            let positions: Vec<usize> = text.match_indices(&e.find).map(|(p, _)| p).collect();
            let pos = match (positions.len(), e.nth) {
                (0, _) => return Err(format!("edit {i}: find {:?} occurs 0 times in {file}; nothing written", e.find)),
                (1, None) => positions[0],
                (n, None) => return Err(format!("edit {i}: find {:?} occurs {n} times in {file}; name which with nth, or anchor more text; nothing written", e.find)),
                (n, Some(k)) if k < n => positions[k],
                (n, Some(k)) => return Err(format!("edit {i}: nth {k} but find {:?} occurs {n} times; nothing written", e.find)),
            };
            text = format!(
                "{}{}{}",
                &text[..pos],
                e.replace,
                &text[pos + e.find.len()..]
            );
        }
        self.write_op(
            file,
            text.as_bytes(),
            Some(if_hash),
            &Meta {
                by,
                tool,
                at,
                op: "patch",
            },
        )
    }

    /// Delete: a version with no blob. The listing loses the name; undo
    /// brings it back.
    pub fn delete(
        &self,
        file: &str,
        if_hash: &str,
        by: &str,
        tool: &str,
        at: &str,
    ) -> Result<FileState, String> {
        let path = self.working_path(file)?;
        self.check_if_hash(file, Some(if_hash))?;
        let version = self.truncate_redo(file, by, tool, at)?;
        fs::remove_file(&path).map_err(|e| format!("cannot delete {file}: {e}"))?;
        self.append(
            file,
            &Event {
                version,
                hash: None,
                at: at.to_string(),
                by: by.to_string(),
                tool: tool.to_string(),
                op: "delete".to_string(),
                dropped: Vec::new(),
            },
        )?;
        self.set_pointer(file, version)?;
        Ok(FileState {
            file: file.to_string(),
            hash: None,
            version,
        })
    }

    /// Restore the working copy to a version's bytes (or absence).
    fn restore(&self, file: &str, v: &Event) -> Result<(), String> {
        let path = self.working_path(file)?;
        match &v.hash {
            Some(h) => {
                let bytes = fs::read(self.blob_path(h)).map_err(|e| {
                    format!("blob {h} for {file} version {} is missing: {e}", v.version)
                })?;
                write_atomic(&path, &bytes)
            }
            None => {
                if path.exists() {
                    fs::remove_file(&path).map_err(|e| e.to_string())?;
                }
                Ok(())
            }
        }
    }

    /// One version back. Refuses at the origin.
    pub fn undo(&self, file: &str, by: &str, at: &str) -> Result<FileState, String> {
        let versions = self.versions(file)?;
        let ptr = self.pointer(file);
        let idx = versions
            .iter()
            .position(|v| v.version == ptr)
            .ok_or_else(|| format!("{file} has no version to undo"))?;
        let target: Option<&Event> = if idx == 0 {
            None
        } else {
            Some(&versions[idx - 1])
        };
        let path = self.working_path(file)?;
        match target {
            Some(v) => self.restore(file, v)?,
            None => {
                // before the first version the file did not exist
                if path.exists() {
                    fs::remove_file(&path).map_err(|e| e.to_string())?;
                }
            }
        }
        let new_ptr = target.map(|v| v.version).unwrap_or(0);
        self.append(
            file,
            &Event {
                version: new_ptr,
                hash: target.and_then(|v| v.hash.clone()),
                at: at.to_string(),
                by: by.to_string(),
                tool: "model.undo".to_string(),
                op: "undo".to_string(),
                dropped: Vec::new(),
            },
        )?;
        self.set_pointer(file, new_ptr)?;
        self.state(file)
    }

    /// One version forward. Refuses at the head.
    pub fn redo(&self, file: &str, by: &str, at: &str) -> Result<FileState, String> {
        let versions = self.versions(file)?;
        let ptr = self.pointer(file);
        let next = versions
            .iter()
            .find(|v| v.version > ptr)
            .ok_or_else(|| format!("{file} is at its newest version ({ptr}); nothing to redo"))?;
        self.restore(file, next)?;
        self.append(
            file,
            &Event {
                version: next.version,
                hash: next.hash.clone(),
                at: at.to_string(),
                by: by.to_string(),
                tool: "model.redo".to_string(),
                op: "redo".to_string(),
                dropped: Vec::new(),
            },
        )?;
        self.set_pointer(file, next.version)?;
        self.state(file)
    }

    /// Append one line to the project's journal.
    pub fn journal(&self, entry: &serde_json::Value) -> Result<(), String> {
        artifact::append_line(&self.dir.join(".wm/journal.jsonl"), &entry.to_string())
            .map_err(|e| format!("{e:#}"))
    }
}

/// Who did a write, with what, when, and what kind it was.
struct Meta<'a> {
    by: &'a str,
    tool: &'a str,
    at: &'a str,
    op: &'a str,
}

/// One anchored replacement.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Edit {
    pub find: String,
    pub replace: String,
    #[serde(default)]
    pub nth: Option<usize>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("wm-store-{}-{}", std::process::id(), name));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).expect("mkdir");
        d
    }

    #[test]
    fn open_creates_the_layout_and_reopening_finds_it_again() {
        let r = root("open");
        let s = Store::open(&r, "rook", "bike").expect("opens");
        assert!(s.dir.join("files").is_dir() && s.dir.join(".wm/blobs").is_dir());
        let st = s
            .write(
                "wheel.scad",
                b"cube(1);\n",
                None,
                "rook",
                "model.write",
                "t1",
            )
            .expect("writes");
        assert_eq!(st.version, 1);
        let again = Store::open(&r, "rook", "bike").expect("reopens");
        let (text, state) = again.read("wheel.scad").expect("reads");
        assert_eq!(text, "cube(1);\n");
        assert_eq!(state, st, "the bike is there after the connection is gone");
        assert_eq!(Store::list(&r, "rook").expect("lists"), vec!["bike"]);
        assert!(
            Store::list(&r, "quill").expect("lists").is_empty(),
            "another identity sees nothing"
        );
    }

    #[test]
    fn if_hash_guards_every_write_over_an_existing_file() {
        let r = root("ifhash");
        let s = Store::open(&r, "rook", "bike").expect("opens");
        let v1 = s
            .write("a.scad", b"1", None, "rook", "model.write", "t")
            .expect("new file, no hash");
        let err = s
            .write("a.scad", b"2", None, "rook", "model.write", "t")
            .expect_err("needs if_hash");
        assert!(err.contains("needs if_hash"), "{err}");
        let err = s
            .write("a.scad", b"2", Some("stale"), "rook", "model.write", "t")
            .expect_err("stale");
        assert!(
            err.contains("has moved") && err.contains("read it again"),
            "{err}"
        );
        let v2 = s
            .write(
                "a.scad",
                b"2",
                v1.hash.as_deref(),
                "rook",
                "model.write",
                "t",
            )
            .expect("fresh hash");
        assert_eq!(v2.version, 2);
        let err = s
            .write("new.scad", b"x", Some("abc"), "rook", "model.write", "t")
            .expect_err("a new file takes none");
        assert!(err.contains("does not exist"), "{err}");
    }

    #[test]
    fn patch_refuses_a_find_that_is_not_unique_and_writes_nothing() {
        let r = root("patch");
        let s = Store::open(&r, "rook", "bike").expect("opens");
        let v1 = s
            .write(
                "a.scad",
                b"r = 5;\nh = 5;\n",
                None,
                "rook",
                "model.write",
                "t",
            )
            .expect("w");
        let h = v1.hash.clone().expect("hash");
        let err = s
            .patch(
                "a.scad",
                &[Edit {
                    find: "5".into(),
                    replace: "6".into(),
                    nth: None,
                }],
                &h,
                "rook",
                "model.patch",
                "t",
            )
            .expect_err("two 5s");
        assert!(
            err.contains("occurs 2 times") && err.contains("nothing written"),
            "{err}"
        );
        assert_eq!(
            s.read("a.scad").expect("r").0,
            "r = 5;\nh = 5;\n",
            "untouched"
        );
        let v2 = s
            .patch(
                "a.scad",
                &[Edit {
                    find: "r = 5".into(),
                    replace: "r = 6".into(),
                    nth: None,
                }],
                &h,
                "rook",
                "model.patch",
                "t",
            )
            .expect("unique");
        assert_eq!(s.read("a.scad").expect("r").0, "r = 6;\nh = 5;\n");
        assert_eq!(v2.version, 2);
        let v3 = s
            .patch(
                "a.scad",
                &[Edit {
                    find: "5".into(),
                    replace: "7".into(),
                    nth: Some(0),
                }],
                v2.hash.as_deref().expect("h"),
                "rook",
                "model.patch",
                "t",
            )
            .expect("nth");
        assert_eq!(s.read("a.scad").expect("r").0, "r = 6;\nh = 7;\n");
        assert_eq!(v3.version, 3);
    }

    #[test]
    fn undo_and_redo_walk_the_versions_and_a_write_after_undo_records_the_truncation() {
        let r = root("undo");
        let s = Store::open(&r, "rook", "bike").expect("opens");
        let v1 = s
            .write("a.scad", b"one", None, "rook", "model.write", "t")
            .expect("1");
        let v2 = s
            .write(
                "a.scad",
                b"two",
                v1.hash.as_deref(),
                "rook",
                "model.write",
                "t",
            )
            .expect("2");
        let _v3 = s
            .write(
                "a.scad",
                b"three",
                v2.hash.as_deref(),
                "rook",
                "model.write",
                "t",
            )
            .expect("3");
        let u = s.undo("a.scad", "rook", "t").expect("undo to 2");
        assert_eq!(u.version, 2);
        assert_eq!(s.read("a.scad").expect("r").0, "two");
        let u = s.undo("a.scad", "rook", "t").expect("undo to 1");
        assert_eq!(
            (u.version, s.read("a.scad").expect("r").0),
            (1, "one".to_string())
        );
        let rd = s.redo("a.scad", "rook", "t").expect("redo to 2");
        assert_eq!(
            (rd.version, s.read("a.scad").expect("r").0),
            (2, "two".to_string())
        );
        // a new write here drops version 3, and says so
        let v4 = s
            .write(
                "a.scad",
                b"four",
                rd.hash.as_deref(),
                "rook",
                "model.write",
                "t",
            )
            .expect("4");
        assert_eq!(v4.version, 4);
        let h = s.history("a.scad").expect("h");
        let trunc = h
            .iter()
            .find(|e| e.op == "truncate")
            .expect("the truncation is recorded");
        assert_eq!(trunc.dropped, vec![3]);
        let err = s.redo("a.scad", "rook", "t").expect_err("nothing past 4");
        assert!(err.contains("nothing to redo"), "{err}");
        // undo to before the first version: the file is gone, the history is not
        for _ in 0..2 {
            s.undo("a.scad", "rook", "t").expect("back");
        }
        let u0 = s.undo("a.scad", "rook", "t").expect("to the origin");
        assert_eq!(u0.version, 0);
        assert!(u0.hash.is_none() && !s.working_path("a.scad").expect("p").exists());
        assert!(
            s.undo("a.scad", "rook", "t").is_err(),
            "refused at the origin"
        );
        assert!(s.history("a.scad").expect("h").len() >= 8, "nothing lost");
    }

    #[test]
    fn delete_is_a_version_undo_restores_and_the_listing_follows() {
        let r = root("delete");
        let s = Store::open(&r, "rook", "bike").expect("opens");
        let v1 = s
            .write("a.scad", b"x", None, "rook", "model.write", "t")
            .expect("1");
        s.write("b.scad", b"y", None, "rook", "model.write", "t")
            .expect("b");
        let d = s
            .delete(
                "a.scad",
                v1.hash.as_deref().expect("h"),
                "rook",
                "model.delete",
                "t",
            )
            .expect("deleted");
        assert!(d.hash.is_none() && d.version == 2);
        assert_eq!(
            s.files()
                .expect("f")
                .iter()
                .map(|f| f.file.clone())
                .collect::<Vec<_>>(),
            vec!["b.scad"]
        );
        let u = s.undo("a.scad", "rook", "t").expect("back");
        assert_eq!(u.hash, v1.hash);
        assert_eq!(s.files().expect("f").len(), 2);
    }

    #[test]
    fn names_that_leave_the_project_or_name_the_store_are_refused() {
        for bad in [
            "/etc/x.scad",
            "../x.scad",
            "a/../b.scad",
            ".wm/blobs/x",
            "",
            "a//b",
        ] {
            assert!(valid_file_name(bad).is_err(), "{bad:?} must be refused");
        }
        assert!(valid_file_name("lib/tube.scad").is_ok());
        assert!(valid_project_name("bike").is_ok());
        for bad in ["a/b", ".hidden", "..", ""] {
            assert!(valid_project_name(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn the_root_hash_changes_with_any_file_and_delete_removes_a_project_whole() {
        let r = root("roothash");
        let s = Store::open(&r, "rook", "bike").expect("opens");
        let h0 = s.root_hash().expect("h");
        s.write("a.scad", b"x", None, "rook", "model.write", "t")
            .expect("w");
        let h1 = s.root_hash().expect("h");
        assert_ne!(h0, h1);
        Store::delete_project(&r, "rook", "bike").expect("deleted");
        assert!(Store::list(&r, "rook").expect("l").is_empty());
        assert!(
            Store::delete_project(&r, "rook", "bike").is_err(),
            "gone answers as gone"
        );
    }
}
