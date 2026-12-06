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
        let _ = rel_path;
        todo!("R-020")
    }
}
