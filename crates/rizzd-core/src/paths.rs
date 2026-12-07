//! Which kind of file a path is. Gates and mode policy decide on this.

use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PathClass {
    /// A test file. Protected by the test guard once it exists.
    Test,
    /// A file that decides which tests run or how (conftest.py, pytest.ini,
    /// tests.map.json, the test lock). Protected like a test.
    TestConfig,
    /// Spec, notes, research and diagrams under `rizzcode/`.
    Plan,
    /// Review notes under `rizzcode/annotations/`.
    Annotation,
    /// Other project metadata: the rest of `rizzcode/`, `.rizzcode/`,
    /// `.git/`, Markdown files.
    Other,
    /// Everything else: the code under test.
    Source,
}

/// Glob lists, checked in this order: test config, test, plan, annotation,
/// other; no match means `Source`. Paths are relative to the project root;
/// `\` is treated as `/`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathPolicy {
    pub test_config_globs: Vec<String>,
    pub test_globs: Vec<String>,
    pub plan_globs: Vec<String>,
    pub annotation_globs: Vec<String>,
    pub other_globs: Vec<String>,
}

fn strings(globs: &[&str]) -> Vec<String> {
    globs.iter().map(|g| (*g).to_owned()).collect()
}

impl Default for PathPolicy {
    fn default() -> Self {
        Self {
            test_config_globs: strings(&[
                "**/conftest.py",
                "**/pytest.ini",
                "**/tox.ini",
                "**/setup.cfg",
                "**/jest.config.*",
                "**/vitest.config.*",
                "rizzcode/tests.map.json",
                "rizzcode/tests.lock.json",
            ]),
            test_globs: strings(&[
                "rizzcode/tests/**",
                "tests/**",
                "**/tests/**",
                "**/test_*.py",
                "**/*_test.py",
                "**/*_test.go",
                "**/*.test.ts",
                "**/*.test.js",
                "**/*.spec.ts",
                "**/*.spec.js",
            ]),
            plan_globs: strings(&[
                "rizzcode/spec/**",
                "rizzcode/notes/**",
                "rizzcode/research/**",
                "rizzcode/diagrams/**",
                "rizzcode/tasks.json",
            ]),
            annotation_globs: strings(&["rizzcode/annotations/**"]),
            other_globs: strings(&["rizzcode/**", ".rizzcode/**", ".git/**", "**/*.md"]),
        }
    }
}

impl PathPolicy {
    pub fn classify(&self, rel_path: &Path) -> PathClass {
        let path = normalize(rel_path);
        let any = |globs: &[String]| globs.iter().any(|g| glob_match(g, &path));
        if any(&self.test_config_globs) {
            PathClass::TestConfig
        } else if any(&self.test_globs) {
            PathClass::Test
        } else if any(&self.plan_globs) {
            PathClass::Plan
        } else if any(&self.annotation_globs) {
            PathClass::Annotation
        } else if any(&self.other_globs) {
            PathClass::Other
        } else {
            PathClass::Source
        }
    }
}

/// `rel_path` as `/`-separated text with no leading `./`.
pub fn normalize(rel_path: &Path) -> String {
    let s = rel_path.to_string_lossy().replace('\\', "/");
    let mut s = s.as_str();
    while let Some(rest) = s.strip_prefix("./") {
        s = rest;
    }
    s.trim_start_matches('/').to_owned()
}

/// Match a `/`-separated path against a glob: `**` is any number of whole
/// segments (including none), `*` any run of characters within a segment.
pub fn glob_match(glob: &str, path: &str) -> bool {
    let g: Vec<&str> = glob.split('/').collect();
    let p: Vec<&str> = path.split('/').collect();
    match_segments(&g, &p)
}

fn match_segments(g: &[&str], p: &[&str]) -> bool {
    match g.split_first() {
        None => p.is_empty(),
        Some((&"**", rest)) => (0..=p.len()).any(|i| match_segments(rest, &p[i..])),
        Some((seg, rest)) => match p.split_first() {
            Some((first, prest)) => match_segment(seg.as_bytes(), first.as_bytes()) && match_segments(rest, prest),
            None => false,
        },
    }
}

fn match_segment(g: &[u8], s: &[u8]) -> bool {
    match g.split_first() {
        None => s.is_empty(),
        Some((b'*', rest)) => (0..=s.len()).any(|i| match_segment(rest, &s[i..])),
        Some((c, rest)) => s.split_first().is_some_and(|(d, srest)| c == d && match_segment(rest, srest)),
    }
}
