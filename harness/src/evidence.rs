//! An evidence record for each change bwn commits (roadmap 3.7; analysis
//! C4, AC-2).
//!
//! When a turn's change is committed (roadmap 3.8: once its checks passed),
//! bwn writes what it knew about it: each file's blob as committed, the
//! checks that ran and their verdict, the verifier's status, and the head
//! of the decision log. The record is canonical JSON, kept in bwn's folder
//! under its SHA-256, and the commit names it in a `Bwn-Evidence:` trailer.
//! `buildwithnexus evidence verify <commit>` finds the record, checks its
//! hash, and checks that the commit holds exactly the files the record
//! describes, so a record edited afterwards, or a commit amended with other
//! content, doesn't verify.

use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// The commit trailer naming the record.
pub const TRAILER: &str = "Bwn-Evidence";

/// What the turn established, set by the agent before the commit.
#[derive(Clone, Debug, Default)]
pub struct Facts {
    /// The project's checks: passed, or None when none ran.
    pub checks_passed: Option<bool>,
    /// Their report, shortened.
    pub checks_report: String,
    /// The verifier's status.
    pub verifier: String,
    /// The quality policy that applied (roadmap 5.6;
    /// `tools::applied_policy`).
    pub policy: Value,
}

static FACTS: std::sync::Mutex<Option<Facts>> = std::sync::Mutex::new(None);

/// Note what the turn established, for the record of its commit.
pub fn note(facts: Facts) {
    *FACTS.lock().unwrap_or_else(|e| e.into_inner()) = Some(facts);
}

fn dir() -> PathBuf {
    crate::config::home().join("evidence")
}

fn sha256_hex(bytes: &[u8]) -> String {
    ring::digest::digest(&ring::digest::SHA256, bytes)
        .as_ref()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Write the record for `files` (path, staged blob or "-" when deleted)
/// and return its hash, for the trailer.
pub fn record(files: &[(String, String)], parent: &str) -> Option<String> {
    let facts = FACTS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
        .unwrap_or_default();
    let rec = json!({
        "version": 1,
        "time": crate::knowledge::chrono_now_iso(),
        // The commit this one is made on (`none` for a first commit): a
        // record copied onto another commit, or an empty one, names a
        // parent that isn't that commit's.
        "parent": parent,
        "files": files.iter().map(|(p, b)| json!({"path": p, "blob": b})).collect::<Vec<_>>(),
        "checks": {
            "passed": facts.checks_passed,
            "report": facts.checks_report.chars().take(4000).collect::<String>(),
        },
        "verifier": facts.verifier,
        "policy": facts.policy,
        "decision_log": crate::audit::head().map(|(a, b, n)| json!([a, b, n])),
        // The SBOM as committed, when the change carries one.
        "sbom": files.iter().find(|(p, _)| p == "bom.json").map(|(_, b)| b),
    });
    let text = serde_json::to_string(&rec).ok()?;
    let hash = sha256_hex(text.as_bytes());
    crate::config::ensure_home();
    std::fs::create_dir_all(dir()).ok()?;
    std::fs::write(dir().join(format!("{hash}.json")), &text).ok()?;
    Some(hash)
}

fn git(cwd: &Path, args: &[&str]) -> Result<String, String> {
    let o = std::process::Command::new("git")
        .args(["-c", "core.fsmonitor=false"])
        .args(args)
        .current_dir(cwd)
        .stdin(std::process::Stdio::null())
        .output()
        .map_err(|e| format!("cannot run git: {e}"))?;
    if !o.status.success() {
        return Err(String::from_utf8_lossy(&o.stderr).trim().to_string());
    }
    Ok(String::from_utf8_lossy(&o.stdout).into_owned())
}

/// The trailer naming an experiment's record (roadmap 5.8).
pub const EXPERIMENT_TRAILER: &str = "Bwn-Experiment";

/// Keep `rec` (canonical JSON) in the evidence store under its SHA-256,
/// and return the hash.
pub fn store(rec: &Value) -> Option<String> {
    let text = serde_json::to_string(rec).ok()?;
    let hash = sha256_hex(text.as_bytes());
    crate::config::ensure_home();
    std::fs::create_dir_all(dir()).ok()?;
    std::fs::write(dir().join(format!("{hash}.json")), &text).ok()?;
    Some(hash)
}

/// Keep a record made elsewhere (a cloud agent's, roadmap 4.6) under its
/// hash, only when its bytes hash to the name it came with. A record is
/// content-addressed, so this can neither replace one already here nor add
/// one that a commit's trailer would name falsely.
pub fn import(hash: &str, bytes: &[u8]) -> Result<(), String> {
    if hash.len() != 64 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(format!("`{hash}` isn't a record's hash"));
    }
    if sha256_hex(bytes) != hash.to_ascii_lowercase() {
        return Err(format!("{hash}: its content doesn't hash to its name"));
    }
    serde_json::from_slice::<Value>(bytes).map_err(|e| format!("{hash}: not JSON: {e}"))?;
    crate::config::ensure_home();
    std::fs::create_dir_all(dir()).map_err(|e| e.to_string())?;
    std::fs::write(
        dir().join(format!("{}.json", hash.to_ascii_lowercase())),
        bytes,
    )
    .map_err(|e| e.to_string())
}

/// A record's bytes as kept, when its name is a hash and it is here.
pub fn raw(hash: &str) -> Option<Vec<u8>> {
    if hash.len() != 64 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    std::fs::read(dir().join(format!("{hash}.json"))).ok()
}

// A record by its hash, checked against it.
fn load(hash: &str) -> Result<Value, String> {
    if hash.len() != 64 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(format!("`{hash}` isn't a record's hash"));
    }
    let path = dir().join(format!("{hash}.json"));
    let text = std::fs::read(&path).map_err(|e| format!("no record at {}: {e}", path.display()))?;
    if sha256_hex(&text) != hash {
        return Err("the record was changed after the commit named it".into());
    }
    serde_json::from_slice(&text).map_err(|e| format!("the record isn't JSON: {e}"))
}

// A merge commit naming an experiment: its record, and that the merged
// branch is the variant the record names and its head is this merge's.
fn verify_experiment(cwd: &Path, commit: &str, hash: &str) -> Result<String, String> {
    let rec = load(hash)?;
    let parents = git(cwd, &["rev-list", "--parents", "-n", "1", commit])?;
    let merged: Vec<&str> = parents.split_whitespace().skip(2).collect();
    let chosen = rec["variants"]
        .as_array()
        .and_then(|v| {
            v.iter()
                .find(|x| merged.iter().any(|m| Some(*m) == x["head"].as_str()))
        })
        .ok_or("the merged branch isn't one of the experiment's variants")?;
    Ok(format!(
        "ok: {commit} merges variant {} of experiment {} ({} variants, score {})",
        chosen["branch"].as_str().unwrap_or("?"),
        &hash[..12],
        rec["variants"].as_array().map_or(0, Vec::len),
        chosen["score"]
    ))
}

/// What a verified record says about the project's checks.
#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Checks {
    /// They ran and passed.
    Passed,
    /// None applied to the change: the policy listed no check for it.
    NoneApplied,
    /// The policy listed checks for the change, and none ran (nobody could
    /// approve them, say). The commit is as recorded, but unchecked.
    NotRun,
}

// The paths `commit` changes against its first parent (or against nothing,
// for a root commit), renames as a delete and an add.
fn changed_paths(cwd: &Path, commit: &str) -> Result<Vec<String>, String> {
    let has_parent = git(cwd, &["rev-parse", "--verify", "-q", &format!("{commit}^")]).is_ok();
    let out = if has_parent {
        git(
            cwd,
            &[
                "diff",
                "--name-only",
                "--no-renames",
                "-z",
                &format!("{commit}^"),
                commit,
            ],
        )?
    } else {
        git(
            cwd,
            &[
                "diff-tree",
                "--root",
                "--no-commit-id",
                "--name-only",
                "--no-renames",
                "-r",
                "-z",
                commit,
            ],
        )?
    };
    Ok(out
        .split('\0')
        .filter(|p| !p.is_empty())
        .map(str::to_string)
        .collect())
}

/// Check `commit` against its evidence record. Ok is a one-line summary.
pub fn verify(cwd: &Path, commit: &str) -> Result<String, String> {
    verify_detail(cwd, commit).map(|(line, _)| line)
}

/// `verify`, also saying what the record shows about the checks, for a
/// caller (a merge) that needs more than "the commit is as recorded".
pub fn verify_detail(cwd: &Path, commit: &str) -> Result<(String, Checks), String> {
    // Say which of the two it is, in words, before git says it in its own.
    if git(cwd, &["rev-parse", "--git-dir"]).is_err() {
        return Err("this folder is not a git repository".into());
    }
    if git(
        cwd,
        &[
            "rev-parse",
            "--verify",
            "-q",
            &format!("{commit}^{{commit}}"),
        ],
    )
    .is_err()
    {
        return Err(
            if git(cwd, &["rev-parse", "--verify", "-q", "HEAD"]).is_err() {
                format!("there is no commit `{commit}`: this repository has no commits yet")
            } else {
                format!("there is no commit `{commit}` in this repository")
            },
        );
    }
    let body = git(cwd, &["log", "-1", "--format=%B", commit])?;
    if let Some(h) = body
        .lines()
        .find_map(|l| l.strip_prefix(&format!("{EXPERIMENT_TRAILER}:")))
    {
        return verify_experiment(cwd, commit, h.trim()).map(|l| (l, Checks::NoneApplied));
    }
    let hash = body
        .lines()
        .find_map(|l| l.strip_prefix(&format!("{TRAILER}:")))
        .map(str::trim)
        .ok_or_else(|| format!("{commit} names no evidence record (no {TRAILER} trailer)"))?
        .to_string();
    if hash.len() != 64 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(format!("{TRAILER} `{hash}` isn't a record's hash"));
    }
    let path = dir().join(format!("{hash}.json"));
    let text = std::fs::read(&path).map_err(|e| format!("no record at {}: {e}", path.display()))?;
    if sha256_hex(&text) != hash {
        return Err("the record was changed after the commit named it".into());
    }
    let rec: Value =
        serde_json::from_slice(&text).map_err(|e| format!("the record isn't JSON: {e}"))?;
    if let Some(want) = rec["parent"].as_str() {
        let got = git(cwd, &["rev-parse", "--verify", "-q", &format!("{commit}^")])
            .map(|s| s.trim().to_string())
            .unwrap_or_else(|_| "none".into());
        if got != want {
            return Err(format!(
                "{commit} isn't the commit this record was made for: its parent is {got}, the record's is {want}"
            ));
        }
    }
    let files = rec["files"].as_array().ok_or("the record lists no files")?;
    for f in files {
        let p = f["path"].as_str().unwrap_or("");
        let want = f["blob"].as_str().unwrap_or("");
        let got = git(
            cwd,
            &["rev-parse", "--verify", "-q", &format!("{commit}:{p}")],
        )
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|_| "-".into());
        if got != want {
            return Err(format!(
                "{p} in {commit} isn't the file the record describes"
            ));
        }
    }
    // Every path the commit changes must be in the record: a file the
    // record doesn't list was never part of what bwn checked.
    let listed: std::collections::HashSet<&str> =
        files.iter().filter_map(|f| f["path"].as_str()).collect();
    let unlisted: Vec<String> = changed_paths(cwd, commit)?
        .into_iter()
        .filter(|p| !listed.contains(p.as_str()))
        .collect();
    if !unlisted.is_empty() {
        return Err(format!(
            "{commit} changes {} the record doesn't list: {}",
            if unlisted.len() == 1 {
                "a file"
            } else {
                "files"
            },
            unlisted
                .iter()
                .take(5)
                .cloned()
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    if rec["checks"]["passed"].as_bool() == Some(false) {
        return Err("the record says the checks failed".into());
    }
    let applied = rec["policy"]["checks"]
        .as_array()
        .is_some_and(|a| !a.is_empty());
    let state = match rec["checks"]["passed"].as_bool() {
        Some(true) => Checks::Passed,
        _ if applied => Checks::NotRun,
        _ => Checks::NoneApplied,
    };
    let checks = match state {
        Checks::Passed => "checks passed",
        Checks::NotRun => "the checks that applied did not run",
        Checks::NoneApplied => "no checks ran",
    };
    let policy = match rec["policy"]["digest"].as_str() {
        Some(d) => format!(
            ", policy {} ({}: {})",
            &d[..12.min(d.len())],
            rec["policy"]["source"].as_str().unwrap_or("?"),
            rec["policy"]["checks"]
                .as_array()
                .map(|a| {
                    let names: Vec<&str> = a.iter().filter_map(|c| c["name"].as_str()).collect();
                    if names.is_empty() {
                        "no checks".to_string()
                    } else {
                        names.join(", ")
                    }
                })
                .unwrap_or_else(|| "no checks".into())
        ),
        None => String::new(),
    };
    Ok((
        format!(
            "ok: {commit} matches evidence {} ({} file{}, {checks}, verifier {}{policy})",
            &hash[..12],
            files.len(),
            if files.len() == 1 { "" } else { "s" },
            rec["verifier"].as_str().unwrap_or("not run"),
        ),
        state,
    ))
}

/// `buildwithnexus evidence verify <commit>`.
pub fn cli(args: &[String]) -> i32 {
    match args {
        [v, commit] if v == "verify" => {
            let cwd = std::env::current_dir().unwrap_or_default();
            match verify(&cwd, commit) {
                Ok(line) => {
                    println!("{line}");
                    0
                }
                Err(why) => {
                    println!("NOT VERIFIED: {why}");
                    1
                }
            }
        }
        _ => {
            eprintln!("usage: buildwithnexus evidence verify <commit>");
            2
        }
    }
}
