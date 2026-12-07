# Agent policy for rizzcode

This file is the single policy for every coding agent working in this
repository (Claude Code, Codex, Hermes, rizzd itself, and anything else).
`CLAUDE.md` points here.

## What rizzd is

rizzd is the RizzCode agent daemon, Phase 1 of RizzCode, an open-source
agentic IDE. It is a Rust (tokio) Cargo workspace. The master spec is
[`rizzcode/spec/master-spec.md`](rizzcode/spec/master-spec.md); every
requirement in it has an ID (`R-001`) and a "Done when" condition, and every
ID is proved by tests named `test_rNNN_*`.

## The test suite is locked

The tests were written before the code, from the spec, and are as important
as the spec. These paths are locked by hash in
[`rizzcode/tests.lock.json`](rizzcode/tests.lock.json):

- `crates/*/tests/**` (every integration test and its support files)
- `rizzcode/spec/master-spec.md`
- `rizzcode/tests.map.json` (requirement -> tests)
- `rizzcode/tests.lock.json` itself is owned by humans

Rules:

1. **Never edit, delete, rename, skip or weaken a locked test to get green.**
   No `#[ignore]`, no `#[should_panic]` added to a test, no `cfg` gating, no
   early `return`, no loosened assertion, no edited fixture.
2. **Never run `cargo xtask lock`.** Only a human re-locks, after approving a
   change.
3. Make tests pass by changing code under `crates/*/src/**` only. `xtask/` and
   `.github/` are also human-owned.
4. If a test looks wrong, or the spec leaves a choice open, **stop and say
   so**: propose a change instead of working around it. A change is a reason,
   a unified diff of the spec, and a unified diff of the tests and map (the
   change flow in R-060..R-064). A human approves the spec diff and the test
   diff separately, applies them, bumps the spec `Revision:`, and runs
   `cargo xtask lock`.
5. `cargo xtask verify --cargo-list` must pass on every commit. CI enforces
   it, and `CODEOWNERS` requires a human review for every locked path.

## Working

- Pick requirements in spec order unless told otherwise. Run the tests for a
  requirement before touching code and watch them fail (red), then make them
  pass (green) without breaking earlier requirements.
- `cargo test -p <crate> --test <file> test_r045` runs one requirement's tests.
- The daemon tests (`crates/rizzd/tests`) need `git` and Python 3 with
  `pytest`; set `RIZZD_TEST_PYTHON` if `python` is not the right interpreter.
- Keep `cargo fmt` and `cargo clippy --workspace --all-targets` clean.
- Use one branch (or worktree) per issue, keep changes small, and report the
  test evidence (the command you ran and its result) in every handoff. Say
  plainly which tests still fail.
- Don't commit secrets. `.rizzcode/router.json` must never hold API keys
  (R-153 enforces this); keys come from environment variables.
- License: AGPL-3.0-only. New dependencies must be compatible with it; code taken from another project keeps its license files and copyright notices. Human contributors sign off their commits (`git commit -s`, the Developer Certificate of Origin); a sign-off is a person's own statement, so agents never add one for them.

## Layout

| Crate | Owns |
| --- | --- |
| `rizzd-core` | spec, test map, gates, guard, modes, run state machine, agent loop, tools, questions, logs, the traits everything else implements |
| `rizzd-models` | `router.json`, OpenAI-compatible chat provider, routers |
| `rizzd-git` | git checkpoints on `rizzcode/checkpoints/<run>` branches |
| `rizzd-acp` | ACP agent (editors drive rizzd) and ACP client (rizzd drives Hermes, Claude Code, Codex) |
| `rizzd-mcp` | rizzd's MCP server and the hub of outside MCP servers |
| `rizzd` | the daemon wiring and the `rizzd` CLI |
| `xtask` | `cargo xtask lock` / `verify` (human-owned) |

## Pull request hygiene (all agents)

Several agents (Claude Code, Codex, Hermes) work in this repo at once. Every open PR costs a paid AI review, so open fewer, cleaner PRs.

- **Check before opening.** Run `gh pr list --state open` first. If an open PR already covers the same feature or files, update that PR instead of opening a new one. If you're redoing it, close the old one and link the new one.
- **One concern per PR.** Don't bundle unrelated changes. Split them.
- **Never reuse a branch whose PR already merged.** Start a fresh branch from the latest default branch.
- **Rebase before claiming shared numbers or IDs.** Fetch and rebase onto the default branch before picking a migration number, spec or requirement ID, or version number. Parallel PRs have collided on these before.
- **Stacked PRs:** keep the PR chain in sync with the branches. Every branch that has new work needs a PR. Once the bottom PR merges, retarget the next one onto the default branch.
- **Evidence in the PR body:** say why it exists, what changed, and paste real test or CI output. Reviewers trust that evidence and don't rebuild everything.
- **Don't leave finished work in draft.** When it's done and green, mark it ready for review.
