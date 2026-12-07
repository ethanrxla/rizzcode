//! `cargo xtask lock` / `cargo xtask verify [--cargo-list]` / `cargo xtask junit <path>`
//!
//! Guards rizzd's own test suite, independently of rizzd (which cannot guard
//! its own tests before it is implemented).
//!
//! `lock` hashes every protected file into `rizzcode/tests.lock.json`:
//! the master spec, `rizzcode/tests.map.json`, and every file under
//! `crates/*/tests/`. Only a human runs `lock`, and only after reviewing a
//! change to the spec or tests (see AGENTS.md).
//!
//! `verify` fails if:
//! - a protected file was modified, deleted or added since the lock;
//! - the spec, map and lock disagree on the spec revision;
//! - a requirement has no test, or the map names a requirement the spec lacks;
//! - a mapped test does not exist (exactly once) in the test files, a
//!   `test_rNNN_` function is not mapped, or is mapped under another ID;
//! - a test file contains `#[ignore`;
//! - with `--cargo-list`: a mapped test is missing from
//!   `cargo test --workspace -- --list` (catches tests disabled in Cargo.toml).
//!
//! `junit <path>` runs `cargo test --workspace --no-fail-fast` and writes every
//! result to `<path>` as a JUnit report keyed by bare test name, which is what
//! `.rizzcode/project.json` points rizzd at so that `rizzd status` can report
//! on this repository (cargo has no stable JUnit output and nextest is optional).

use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

const SPEC: &str = "rizzcode/spec/master-spec.md";
const MAP: &str = "rizzcode/tests.map.json";
const LOCK: &str = "rizzcode/tests.lock.json";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let root = repo_root();
    let result = match args.first().map(String::as_str) {
        Some("lock") => lock(&root),
        Some("verify") => verify(&root, args.iter().any(|a| a == "--cargo-list")),
        Some("junit") if args.len() == 2 => junit(&root, Path::new(&args[1])),
        _ => Err(vec!["usage: cargo xtask lock | verify [--cargo-list] | junit <path>".to_owned()]),
    };
    match result {
        Ok(msg) => {
            println!("{msg}");
            ExitCode::SUCCESS
        }
        Err(problems) => {
            for p in &problems {
                eprintln!("error: {p}");
            }
            eprintln!("{} problem(s)", problems.len());
            ExitCode::FAILURE
        }
    }
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("xtask lives in the repo root").to_path_buf()
}

fn rel(root: &Path, p: &Path) -> String {
    p.strip_prefix(root).unwrap_or(p).to_string_lossy().replace('\\', "/")
}

/// The master spec, the test map, and every file under `crates/*/tests/`.
fn protected_files(root: &Path) -> Vec<PathBuf> {
    let mut files = vec![root.join(SPEC), root.join(MAP)];
    let crates = root.join("crates");
    if let Ok(entries) = std::fs::read_dir(&crates) {
        for entry in entries.flatten() {
            let tests = entry.path().join("tests");
            for f in walkdir::WalkDir::new(&tests).into_iter().flatten() {
                if f.file_type().is_file() {
                    files.push(f.into_path());
                }
            }
        }
    }
    files.sort();
    files
}

fn sha256_file(path: &Path) -> std::io::Result<String> {
    // Normalize CRLF so a Windows checkout hashes the same as Linux CI.
    let bytes = std::fs::read(path)?;
    let text = String::from_utf8_lossy(&bytes).replace("\r\n", "\n");
    Ok(hex::encode(Sha256::digest(text.as_bytes())))
}

fn spec_revision(spec: &str) -> Option<u32> {
    spec.lines().find_map(|l| l.trim().strip_prefix("Revision:").and_then(|r| r.trim().parse().ok()))
}

fn spec_ids(spec: &str) -> Vec<String> {
    spec.lines()
        .filter_map(|l| l.strip_prefix("### "))
        .filter_map(|h| h.split_whitespace().next())
        .filter(|id| id.starts_with("R-"))
        .map(str::to_owned)
        .collect()
}

fn lock(root: &Path) -> Result<String, Vec<String>> {
    let spec = std::fs::read_to_string(root.join(SPEC)).map_err(|e| vec![format!("{SPEC}: {e}")])?;
    let revision = spec_revision(&spec).ok_or_else(|| vec![format!("{SPEC}: no `Revision:` line")])?;
    let mut files = BTreeMap::new();
    for f in protected_files(root) {
        let hash = sha256_file(&f).map_err(|e| vec![format!("{}: {e}", rel(root, &f))])?;
        files.insert(rel(root, &f), serde_json::Value::String(hash));
    }
    let count = files.len();
    let lock = serde_json::json!({ "specRevision": revision, "files": files });
    let text = serde_json::to_string_pretty(&lock).expect("json") + "\n";
    std::fs::write(root.join(LOCK), text).map_err(|e| vec![format!("{LOCK}: {e}")])?;
    Ok(format!("locked {count} files at spec r{revision}"))
}

fn verify(root: &Path, cargo_list: bool) -> Result<String, Vec<String>> {
    let mut problems = Vec::new();
    let read = |p: &str| std::fs::read_to_string(root.join(p)).map_err(|e| format!("{p}: {e}"));

    let spec = read(SPEC).map_err(|e| vec![e])?;
    let map: serde_json::Value = serde_json::from_str(&read(MAP).map_err(|e| vec![e])?).map_err(|e| vec![format!("{MAP}: {e}")])?;
    let lock: serde_json::Value = serde_json::from_str(&read(LOCK).map_err(|e| vec![e])?).map_err(|e| vec![format!("{LOCK}: {e}")])?;

    // 1. Hashes.
    let locked: BTreeMap<String, String> = lock["files"]
        .as_object()
        .map(|o| o.iter().map(|(k, v)| (k.clone(), v.as_str().unwrap_or_default().to_owned())).collect())
        .unwrap_or_default();
    let mut on_disk = BTreeMap::new();
    for f in protected_files(root) {
        if f.exists() {
            match sha256_file(&f) {
                Ok(h) => {
                    on_disk.insert(rel(root, &f), h);
                }
                Err(e) => problems.push(format!("{}: {e}", rel(root, &f))),
            }
        }
    }
    for (path, hash) in &locked {
        match on_disk.get(path) {
            None => problems.push(format!("{path}: deleted since the lock")),
            Some(h) if h != hash => problems.push(format!("{path}: modified since the lock")),
            _ => {}
        }
    }
    for path in on_disk.keys().filter(|p| !locked.contains_key(*p)) {
        problems.push(format!("{path}: added since the lock"));
    }

    // 2. Revisions.
    let spec_rev = spec_revision(&spec);
    let map_rev = map["specRevision"].as_u64().map(|v| v as u32);
    let lock_rev = lock["specRevision"].as_u64().map(|v| v as u32);
    if spec_rev.is_none() {
        problems.push(format!("{SPEC}: no `Revision:` line"));
    }
    let show = |r: Option<u32>| r.map_or_else(|| "(none)".to_owned(), |r| format!("r{r}"));
    if spec_rev != map_rev {
        problems.push(format!("spec is {} but {MAP} is {}", show(spec_rev), show(map_rev)));
    }
    if spec_rev != lock_rev {
        problems.push(format!("spec is {} but {LOCK} is {}", show(spec_rev), show(lock_rev)));
    }

    // 3. Requirement <-> map.
    let ids = spec_ids(&spec);
    let id_set: BTreeSet<&String> = ids.iter().collect();
    if id_set.len() != ids.len() {
        problems.push(format!("{SPEC}: a requirement id is defined twice"));
    }
    let reqs = map["requirements"].as_object().cloned().unwrap_or_default();
    for id in &ids {
        let n = reqs.get(id).and_then(|v| v.as_array()).map_or(0, Vec::len);
        if n == 0 {
            problems.push(format!("{id} has no test in {MAP}"));
        }
    }
    let mut mapped: BTreeMap<String, String> = BTreeMap::new();
    for (id, tests) in &reqs {
        if !id_set.contains(id) {
            problems.push(format!("{MAP} names {id}, which the spec does not define"));
        }
        for t in tests.as_array().into_iter().flatten().filter_map(|t| t.as_str()) {
            if let Some(prev) = mapped.insert(t.to_owned(), id.clone()) {
                problems.push(format!("{t} is mapped under both {prev} and {id}"));
            }
        }
    }

    // 4. Test functions <-> map, and 5. skip markers.
    let mut found: BTreeMap<String, usize> = BTreeMap::new();
    for f in protected_files(root).iter().filter(|f| f.extension().is_some_and(|e| e == "rs")) {
        let Ok(text) = std::fs::read_to_string(f) else { continue };
        if text.contains("#[ignore") {
            problems.push(format!("{}: contains #[ignore]", rel(root, f)));
        }
        for line in text.lines() {
            let l = line.trim_start();
            let l = l.strip_prefix("async ").unwrap_or(l);
            if let Some(rest) = l.strip_prefix("fn test_r") {
                let name: String = format!("test_r{}", rest.split('(').next().unwrap_or_default());
                *found.entry(name).or_default() += 1;
            }
        }
    }
    for (test, id) in &mapped {
        match found.get(test) {
            None => problems.push(format!("{test} (mapped under {id}) is not in any test file")),
            Some(n) if *n > 1 => problems.push(format!("{test} is defined {n} times")),
            _ => {}
        }
        let digits: String = test.trim_start_matches("test_r").chars().take_while(char::is_ascii_digit).collect();
        if digits.parse::<u32>().ok() != id.trim_start_matches("R-").parse::<u32>().ok() {
            problems.push(format!("{test} is named for another requirement than {id}"));
        }
    }
    for test in found.keys().filter(|t| !mapped.contains_key(*t)) {
        problems.push(format!("{test} is not mapped to any requirement"));
    }

    // 6. Cargo actually runs every mapped test.
    if cargo_list {
        let out = Command::new(env!("CARGO"))
            .current_dir(root)
            .args(["test", "--workspace", "--exclude", "xtask", "--quiet", "--", "--list", "--format", "terse"])
            .output();
        match out {
            Ok(out) if out.status.success() => {
                let listed: BTreeSet<String> = String::from_utf8_lossy(&out.stdout)
                    .lines()
                    .filter_map(|l| l.strip_suffix(": test"))
                    .map(|l| l.rsplit("::").next().unwrap_or(l).to_owned())
                    .collect();
                for test in mapped.keys().filter(|t| !listed.contains(*t)) {
                    problems.push(format!("{test} is mapped but cargo test does not run it"));
                }
            }
            Ok(out) => problems.push(format!("cargo test --list failed: {}", String::from_utf8_lossy(&out.stderr))),
            Err(e) => problems.push(format!("could not run cargo: {e}")),
        }
    }

    if problems.is_empty() {
        Ok(format!(
            "test lock ok: spec r{}, {} requirements, {} tests, {} protected files",
            spec_rev.unwrap_or_default(),
            ids.len(),
            mapped.len(),
            locked.len()
        ))
    } else {
        Err(problems)
    }
}

/// The bare name and outcome of one `test <path> ... <outcome>` line of
/// `cargo test` output; doc tests (`<file> - <item> (line n)`) are skipped.
fn parse_test_line(line: &str) -> Option<(String, &'static str)> {
    let rest = line.strip_prefix("test ")?;
    let (path, outcome) = rest.rsplit_once(" ... ")?;
    let outcome = match outcome.trim() {
        "ok" => "passed",
        "FAILED" => "failed",
        "ignored" => "skipped",
        o if o.starts_with("ignored,") => "skipped",
        _ => return None,
    };
    if path.contains(" - ") {
        return None;
    }
    let name = path.rsplit("::").next()?.trim();
    (!name.is_empty()).then(|| (name.to_owned(), outcome))
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn junit(root: &Path, out: &Path) -> Result<String, Vec<String>> {
    let output = Command::new(std::env::var("CARGO").unwrap_or_else(|_| "cargo".into()))
        .args(["test", "--workspace", "--no-fail-fast"])
        .current_dir(root)
        .stderr(std::process::Stdio::inherit())
        .output()
        .map_err(|e| vec![format!("cargo test: {e}")])?;
    // One result per bare name; if two crates share a name, the worse outcome wins.
    let rank = |o: &str| match o {
        "failed" => 2,
        "skipped" => 1,
        _ => 0,
    };
    let mut results: BTreeMap<String, &'static str> = BTreeMap::new();
    for line in String::from_utf8_lossy(&output.stdout).lines() {
        if let Some((name, outcome)) = parse_test_line(line) {
            let slot = results.entry(name).or_insert(outcome);
            if rank(outcome) > rank(slot) {
                *slot = outcome;
            }
        }
    }
    if results.is_empty() {
        return Err(vec![format!("cargo test ran no tests (exit code {:?})", output.status.code())]);
    }
    let failures = results.values().filter(|o| **o == "failed").count();
    let mut xml = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<testsuites>\n<testsuite name=\"cargo test\" tests=\"{}\" failures=\"{failures}\">\n",
        results.len()
    );
    for (name, outcome) in &results {
        let name = xml_escape(name);
        match *outcome {
            "failed" => xml.push_str(&format!("<testcase name=\"{name}\"><failure message=\"failed\"/></testcase>\n")),
            "skipped" => xml.push_str(&format!("<testcase name=\"{name}\"><skipped/></testcase>\n")),
            _ => xml.push_str(&format!("<testcase name=\"{name}\"/>\n")),
        }
    }
    xml.push_str("</testsuite>\n</testsuites>\n");
    std::fs::write(out, xml).map_err(|e| vec![format!("{}: {e}", out.display())])?;
    Ok(format!("{} tests, {failures} failed, written to {}", results.len(), out.display()))
}
