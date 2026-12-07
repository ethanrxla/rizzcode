# rizzcode
no meat proxy IDE and agent control plane

An open-source agentic IDE that works spec-first and test-first. You and the
agent agree on a master spec, the tests are written from it and locked, and
code is only written to turn those tests green, one task at a time, with a
git checkpoint after every step.

This repository holds **Phase 1: rizzd**, the agent daemon, in Rust.

- It drives models through a router (local llama-server or Ollama by default,
  cloud only on opt-in) and runs the red-green loop behind gates: no source
  edit before a failing test, no edit to a locked test, mode rules for
  Plan / Code / Review.
- It speaks the [Agent Client Protocol](https://agentclientprotocol.com) both
  ways: editors can drive rizzd as an ACP agent, and rizzd can drive Hermes,
  Claude Code or Codex as ACP agents, with their file writes passing through
  the same gates.
- It serves its project (spec, tasks, tests, checkpoints, questions) over
  [MCP](https://modelcontextprotocol.io), and uses outside MCP servers as
  tools.

## Status

The spec and the unit test suite came first; the code was then written to
turn them green. Spec r3 has 174 requirements and every one of them is done.
rizzd can say so itself, from the spec, the test map and one test run:

```sh
cargo run -p rizzd -- --project . status
```

prints a line per requirement (`✓` done, `✗` failing with the tests that
failed, `?` no test yet), `spec r3: 174/174 requirements done`, and the next
ready task in [`rizzcode/tasks.json`](rizzcode/tasks.json). It runs the tests
through `cargo xtask junit`, as `.rizzcode/project.json` says.

| | |
| --- | --- |
| Master spec | [`rizzcode/spec/master-spec.md`](rizzcode/spec/master-spec.md) |
| Requirement -> tests | [`rizzcode/tests.map.json`](rizzcode/tests.map.json) |
| Test lock | [`rizzcode/tests.lock.json`](rizzcode/tests.lock.json) |
| Agent policy | [`AGENTS.md`](AGENTS.md) |

## Building and testing

Rust 1.88 or newer.

```sh
cargo build --workspace
cargo test --workspace --no-fail-fast
cargo xtask verify --cargo-list   # the spec, map and locked tests agree
```

The daemon tests need `git` and Python 3 with `pytest`
(`RIZZD_TEST_PYTHON` picks the interpreter).

## Locking code

You can lock files, folders and blocks of code so that no agent changes them,
in any mode, whether it is rizzd's own loop or an outside agent over ACP:

```sh
rizzd lock vendor/ src/billing.rs   # .rizzcode/locks.json; globs work too
rizzd unlock vendor/
rizzd locks                         # every locked path and block
```

For a block, put a comment line `rizzcode:lock` above it and
`rizzcode:unlock` below it, in the file's own comment syntax: in Python,
`# rizzcode:lock tax rules agreed with finance` (a note may follow the
marker) and `# rizzcode:unlock`. Only whole comment lines count, so a marker
mentioned in a string or in prose, like here, locks nothing. An edit that changes, drops or reorders a locked block is refused, with the
block's lines in the refusal; moving the whole block is fine.

## The test lock

The tests are as important as the spec, so agents may not edit them to get
green. `cargo xtask verify` checks that every locked file still matches its
hash in `rizzcode/tests.lock.json`, that the spec, map and lock agree on the
spec revision, that every requirement has tests and every mapped test exists,
and that nothing is ignored. CI runs it on every push, and `CODEOWNERS`
requires a human review for the locked paths. Changing a test means changing
the spec through the change flow, approved by a human, then
`cargo xtask lock`.

## License

[AGPL-3.0-only](LICENSE). Anyone may use, change and share RizzCode; anyone who ships a changed version, or runs one for others over a network, must publish its source under the same license. Code taken from MIT and Apache-2.0 projects keeps its own license files and notices. Contributors sign off their commits (`git commit -s`) under the [Developer Certificate of Origin](https://developercertificate.org/).
