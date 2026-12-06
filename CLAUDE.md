# Claude Code instructions

Read and follow [AGENTS.md](AGENTS.md); it is the single agent policy for this
repository. In short: the tests under `crates/*/tests/`, the master spec and
the test map are locked. Never edit them to get green and never run
`cargo xtask lock`; change code under `crates/*/src/` only, and propose a spec
change when a test or requirement looks wrong.
