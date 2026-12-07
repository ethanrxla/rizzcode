# RizzCode: local models and hardware

Status: product spec (not an EARS requirements file). The requirements derived from it go through the normal change flow into `master-spec.md`.
Decided by Ethan on Dec 6, 2026.

## How this fits RizzCode

- **RizzCode runs on local models and has to work on anyone's hardware.** The setup below (a desktop with an RTX 5070 plus a laptop with an RTX 3060 over Tailscale) is the **first supported configuration**, the one RizzCode is built and tested against first. It is not hard-coded.
- **rizzd is the harness.** The doc below plans a separate Python harness ("forge"). In RizzCode, the agent loop, gates, MCP server and model router are rizzd (Rust), so read "the harness" as rizzd. The forge prompt chain at the end is kept for reference only.
- **Model placement on other machines:** RizzCode detects the user's hardware (GPUs and their VRAM, system RAM, and other machines the user adds, e.g. over Tailscale) and **suggests** which model fills each role on which machine. The user confirms the suggestion, and can still edit `router.json` by hand afterwards.
- **Routing (confirmed):** 9B-first. The 9B is the default for everyday coding and tool calls; the 35B takes multi-file work, or takes over after 2 failed tries on the 9B; R1 is called on demand after the 35B fails. Only the 9B is fine-tuned; the 35B stays stock.
- **Strata for the heavy coder (decided Dec 7):** [Strata](https://github.com/Niko1221/Strata) (MIT) is the recommended backend for the 35B role. It splits a MoE model's experts across VRAM, RAM and SSD, ships a Qwen4-35B-A3B pack made for a 12 GiB card, and serves an OpenAI-compatible API (`http://127.0.0.1:8080/v1` by default), so rizzd's router talks to it like any other endpoint. llama-server stays the fallback for that role. The 9B, including the fine-tunes, stays on llama-server, because Strata only runs the models in its own catalog. The hardware detection suggests Strata to other users when their machine suits it (an MoE model on a GPU too small to hold the whole model). Splitting one model across two machines is not upstream Strata yet (an external fork exists, issue #7553), so the laptop keeps its own small models. We may clone/fork Strata later; until then it's an external dependency, installed by the user. Measured speeds on Ethan's desktop are added below once the benchmark has run.
- **Model choice is the user's (decided Dec 7):** the editor lets the user toggle and switch between the configured models per role at any time (e.g. heavy coder: Qwen4-35B-A3B or Inkling 2 Mini). The router's choice is the default, never a lock-in.
- **Inkling 2 Mini (decided Dec 7):** a candidate for the heavy-coder role next to Qwen4-35B-A3B (MoE, 26.4B total / 3.4B active, open weights, built for agentic coding). Strata has a 10.5 GB pack (SQ-10) made for a 12 GiB card, so it fits fully on the 5070. Note the open Strata issue #6998 (slow on an RTX 5070). The eval gate and the user's toggle decide which one is used.
- **Kimi Linear 48B-A3B (decided Dec 7):** a long-context reader (1M context, MIT, text only, no thinking mode) on llama-server (supported since Feb 2026; not in Strata). At Q4 it's about 30.7 GB, so it waits for the 64 GB RAM upgrade. It's not part of the end-of-week IDE. The larger Kimi models (K2.5, K3.x, about 1T+ parameters) don't fit this hardware.
- **Agent memory (by design):** RizzCode's agents use the RAG memory hub over Tailscale (Ethan's agent-memory-over-tailscale hub) for shared, project-scoped memory across machines and agents.
- **Hermes and RizzCode (decided Dec 7):** both directions. Hermes can operate rizzd: start runs, watch status, and relay rizzd's question cards to the user in chat. rizzd can also drive Hermes as a worker over ACP, with every edit through the gates.
- **Training loop:** traces, SFT/DPO from your verdicts, and the eval gate are a **later phase** of RizzCode, not Phase 1.
- **Hardware facts checked Dec 6:** the laptop's RTX 3060 Laptop GPU has 6 GB (6,144 MiB), as assumed. The desktop has 32 GB of RAM today; the **upgrade to 64 GB is planned** and is needed before the 35B coder (Phase 2 of this plan).

---

# Local Model Cluster and Agent Harness

Dec 3, 2026 · @Ethan Risden

## Recommendation

Build your own small harness, but run Hermes Agent on day 1 as the baseline you have to beat. Put every model behind one OpenAI-compatible router on the desktop, so the harness never cares which box or runtime answers.

- **Desktop (RTX 5070 12 GB + 64 GB DDR5), the main server:** Qwen 4 35B-A3B (released Dec 4, 2026) as the heavy coder, with its MoE experts offloaded to system RAM. Qwen3.5 9B as the always-loaded daily driver for tool calls. The 9B is the model you fine-tune and that grows with you.
- **Laptop (RTX 3060 laptop GPU, assumed 6 GB), over Tailscale:** a small router/classifier (Qwen3.5 4B), the embedding model (qwen3-embedding 0.6B) and fast autocomplete. It is a helper, not a second brain: if it's offline, the desktop takes its jobs.
- **Harness:** a lean Python loop you write yourself. It plans, calls tools through your own MCP server, runs tests, reads failures and retries until tests pass or a budget runs out. Every step is logged to SQLite as a trace.
- **Getting smarter:** your accepted diffs become SFT data, your edits and rejections become DPO pairs (rejected = what the model wrote, chosen = what you kept). Every few weeks, QLoRA the 9B in Unsloth on the 5070. A new adapter only replaces the old one if it beats it on your eval gate.

Why this split: 12 GB of VRAM can train a 9B but not a 27B/35B (Unsloth needs about 22 GB for a 27B QLoRA). The 64 GB of RAM is what lets a 35B MoE run at usable speed on a 12 GB card. So the big model brings raw ability, the small one brings your habits, and the router picks per task.

Assumptions: the 5070 is in the desktop, the 3060 laptop has 6 GB VRAM, and the desktop gets 64 GB RAM before Phase 2. Model picks are current as of Dec 2026 and this space moves fast, so the eval gate (not this doc) has the final say on which model holds each role.

## Architecture

&#91;embedded content: architecture · desktop server, laptop helper, training loop\]

The harness talks to every model through one OpenAI-compatible endpoint and to every tool through your MCP server. The laptop serves the cheap, always-on models; your traces feed training, and a new adapter replaces the 9B only after it wins the eval gate.

## Model stack

Picked from the families you like (Qwen, Mistral, DeepSeek, Dolphin) plus Gemma, for speed on the 5070. Rule of thumb: 20+ tok/s feels interactive, under 10 tok/s is too slow for an agent loop that makes dozens of calls. The 5070's 12 GB and 672 GB/s decide everything: dense models up to about 14B fit at Q4 and are fast; anything dense and bigger spills into RAM and crawls. The 64 GB of RAM only helps MoE models, where just a few billion parameters are active per token.

**Speeds are estimates** (ModelFit's bandwidth model at 4K context, plus offload reports), not your measurements. Phase 0 includes benchmarking them yourself with `llama-bench` or Ollama's `--verbose`.

| Role | Pick | Family | Machine | Size (Q4) | Est. speed on 5070 | Interactive? |
| --- | --- | --- | --- | --- | --- | --- |
| Daily driver, tool calls, your fine-tune | Qwen3.5 9B | Qwen | Desktop GPU, always loaded | about 7 GB | about 100 tok/s | Yes |
| Heavy coder, hard multi-file work | Qwen 4 35B-A3B at 4-bit, experts in RAM | Qwen | Desktop GPU + RAM | about 21 to 23 GB across GPU and RAM; its 20B n-gram table stays on disk | about 30 to 50 tok/s (same 3B active as before; MTP may add more) | Yes |
| Vision, second opinion | Gemma 4 12B | Gemma | Desktop, on demand | about 8 GB | about 70 tok/s | Yes |
| Hard debugging, planning (thinks first) | DeepSeek-R1 8B (R1-0528 on Qwen3 8B) | DeepSeek | Desktop, on demand | about 5 GB | about 100 tok/s, but long thinking means 10 to 60 s per answer | For one-off questions, not inside the loop |
| Unfiltered chat and brainstorming | Dolphin 3 8B | Dolphin | Desktop, on demand | about 5 GB | about 100 tok/s | Yes, chat only |
| Router / classifier | Qwen3.5 4B | Qwen | Laptop GPU | about 3.4 GB | fast enough for short labels | Yes |
| Embeddings | qwen3-embedding 0.6B | Qwen | Laptop GPU | under 1 GB | n/a | Yes |
| Autocomplete | Qwen3.5 2B | Qwen | Laptop GPU | about 2.7 GB | fast | Yes |

**Where Mistral fits:** Ministral 3 14B (9.1 GB, tools, vision, 256K context, about 60 tok/s) is a solid swap for Gemma 4 12B if you'd rather stay in Mistral's family; it also launches straight into Hermes. Test both in your eval gate and keep the winner. Ministral 3 3B (3 GB) is an alternate laptop router.

**Too slow on your PC, skip for interactive use:**

- **Devstral Small 2 24B and Mistral Small 3.x 24B:** Mistral's best agentic coders, but dense. At Q4 (about 15 GB) they spill out of 12 GB and drop to roughly single digits to about 10 tok/s. A Q3 squeeze fits with almost no room for context. Only worth it for an overnight batch job.
- **Dolphin Mistral 24B Venice:** same spill problem, and at least one API listing says it doesn't support function calling.
- **DeepSeek V3.x / full R1 (671B) and anything 70B dense:** won't run at usable speed on this hardware. The 64 GB RAM doesn't change that.
- **Old picks you may have used:** dolphin-mistral 7B, mistral 7B v0.3 and deepseek-coder 6.7B are fast but a generation behind Qwen3.5 9B on code and tool calls. Fine for chat, not for the loop.

**Dolphin and tool calling:** Dolphin models are uncensored fine-tunes, retrained on chat data with refusals filtered out. That helps when you want a model that won't refuse, like security-research prompts, but hurts the agent loop. They sit on older bases (Dolphin 3 is Llama 3.1 8B, about a year old), and the retrain isn't aimed at tool-call format, so expect more malformed calls than Qwen3.5. Let the router send "just talk" requests to Dolphin and keep it out of the tool loop. If you later want a no-refusal tool caller, your own fine-tuned 9B is the better path, since your data decides its behavior.

**DeepSeek in practice:** DeepSeek's strong models are all huge. The local option is the R1 distill: good at reasoning through a bug, but its thinking phase makes every step slow. Use it as an on-demand "think about this failure" tool the harness can call after the 35B fails, not as a loop model.

**Settings that matter:**

- Ollama defaults to a 2048-token context. Agent loops need at least 32k, and Hermes needs 64k. Set `num_ctx` in a Modelfile and `OLLAMA_KEEP_ALIVE=24h`. Context costs VRAM too: a q8\_0 KV cache roughly halves it.
- **The 35B coder (Qwen 4):** run it on llama-server, build b12973 or newer, rather than Ollama. Ollama's `qwen4:35b-a3b` is a 36 to 37 GB download, and I couldn't confirm that Ollama keeps the n-gram table on disk the way llama.cpp does. Use a 4-bit GGUF (IQ4\_XS puts about 21 GB on the GPU side, Q4\_K\_M about 23 GB) and start with `llama-server -m <qwen4-35b-a3b-q4.gguf> --jinja -ngl 99 --n-cpu-moe 30 -c 65536 --spec-type draft-mtp --spec-draft-n-max 1`. Lower `--n-cpu-moe` until you run out of VRAM, then go back up by one. Leave out `--no-mmap` and `--load-mode none`, which pull the n-gram table into memory. Context is cheap here: 64K costs about 2 GB. The MTP draft flag uses about 1.5 GB more and speeds up generation. Thinking is on at high by default: the harness sends `reasoning_effort` low for quick edits and high on escalation, through `chat_template_kwargs`.
- One big model on the 5070 at a time. The 9B stays hot; the 35B, Gemma, DeepSeek and Dolphin swap in on demand (a few seconds to load from NVMe).
- A fine-tuned Qwen3.5 GGUF may not import cleanly into Ollama (Unsloth notes Ollama issues with Qwen3.5's separate vision files). Serve your fine-tunes with llama-server, which speaks the same OpenAI API, so nothing else changes.

## Harness loop

The loop is test-driven: "done" means a check passes, not that the model says it's done. Take three ideas from Hermes Agent: skills the agent writes as SKILL.md files, a small persistent memory file, and saved trajectories. Skip the rest at first.

**One task, start to finish:**

1. **Intake.** You give a goal plus a done-check (a test command, a script, or "I review it"). No done-check means the loop asks for one before it starts.
2. **Route.** The 4B router labels the task (chat, small edit, multi-file change, research) and picks the model: 9B by default, 35B for multi-file or after two failed tries.
3. **Context.** Pull the relevant files with embeddings + ripgrep, plus matching SKILL.md files and your MEMORY.md. Keep it under about 24k tokens.
4. **Act.** The model calls tools through MCP: read, edit, shell, search. Each call is validated against its JSON schema before it runs.
5. **Check.** Run the done-check. Parse failures into a short summary (failing test, assert, traceback tail), not the whole log.
6. **Retry or escalate.** Feed the summary back and loop. After 2 failures on the 9B, escalate to the 35B. After 6 total, stop and hand you a report with the diff and the last failure.
7. **Review.** You accept, edit or reject the diff. That decision is the training signal, so it is logged with the trace.
8. **Learn.** If the run worked after a struggle, the agent drafts a SKILL.md for that pattern. You approve it before it's saved.

**Making tool calls reliable on small models (this matters more than model choice):**

- Keep the tool list short per task: 6 to 10 tools, picked by the router, not all 30.
- Use strict JSON schemas and Ollama's `format`/structured output where a tool needs exact fields.
- Repair before retry: if a call fails to parse, try a cheap JSON fix, then re-ask with the parse error. Hermes does the same auto-repair.
- Temperature 0.2 to 0.6 for tool turns. Qwen's own recommended sampling (temp 0.6, top-p 0.95, top-k 20) is a good start.
- Count every malformed call in the trace. That rate is one of your eval metrics.

**Budgets and safety:** a max step count, a wall-clock limit, a git branch per task (never the main branch), and shell commands run in a working folder with a deny-list (no deletes outside the repo, no network installs without asking you).

## MCP tool server

One MCP server you own, running on the desktop, so every client (your harness, Hermes, Claude Code, an editor) gets the same tools. Use the official MCP Python SDK. Start with the MVP set and add the rest as real tasks need them.

| Tool | What it does | Phase |
| --- | --- | --- |
| `fs.read`, `fs.list`, `fs.search` | Read files, list a tree, ripgrep with line numbers | MVP |
| `fs.edit` | Apply a search/replace or unified-diff patch; refuses paths outside the repo | MVP |
| `shell.run` | Run a command in the repo with a timeout and deny-list; returns exit code and trimmed output | MVP |
| `test.run` | Run the repo's test command (pytest, vitest, cargo test) and return a parsed failure summary | MVP |
| `git.status`, `git.diff`, `git.commit`, `git.branch` | Work on a per-task branch; never pushes on its own | MVP |
| `web.search` | Search through a self-hosted SearXNG instance (Docker on the desktop), so it stays local and free | Phase 2 |
| `web.fetch` | Fetch a URL and return clean markdown (trafilatura or similar), size-capped | Phase 2 |
| `code.search` | Semantic search over the repo using the embedding model, backed by a local vector store (sqlite-vec or LanceDB) | Phase 2 |
| `memory.read`, `memory.write` | Your MEMORY.md, USER.md and SKILL.md files, with a size budget like Hermes (about 2,200 characters for memory) | Phase 2 |
| `docs.lookup` | Pull library docs for the version in your lockfile, cached locally | Phase 3 |
| `browser.*` | Playwright for pages that need clicks or JavaScript | Phase 3 |
| `trace.feedback` | Record your accept, edit or reject on a run, used by the training loop | Phase 2 |

**Rules for the server:** every tool has a tight JSON schema and short description (small models read these every turn), outputs are capped and truncated with a note, and writes and shell calls are logged with the task id. Anything that touches the network or installs software asks you first.

## Training pipeline

The weights are fixed, but the adapter on top isn't. Your daily work becomes the data, and a strict gate decides whether a new adapter ships.

**1. Capture (always on, from Phase 1).** Every run writes to SQLite: the prompt and context, each tool call and result, the final diff, the test result, and your verdict. The verdict is the gold:

- **Accepted as is:** an SFT example.
- **You edited it:** a DPO pair. Rejected = the model's diff, chosen = your final version. This is the strongest signal you have.
- **Rejected:** a DPO pair if you later wrote the fix yourself, otherwise a negative kept for evals.
- **Malformed tool call that got repaired:** an SFT example of the correct call.

A git hook can also catch edits you make to agent-written code after the fact and attach them to the original run.

**2. Curate (weekly, about 15 minutes).** A script dedupes, drops secrets and huge files, and caps examples per repo so one project doesn't dominate. Mix in 20 to 30% general tool-calling data (an open function-calling set) so the model doesn't forget how to call tools while it learns your style. Hold back 10% of your own runs as the eval set and never train on it.

**3. Train (every 2 to 4 weeks, overnight on the 5070).**

- Unsloth on Windows (Unsloth Studio or WSL), CUDA 12.8+ for Blackwell. It supports Qwen3.5 0.8B to 122B for text, vision and RL fine-tuning.
- QLoRA on Qwen3.5 9B: about 6.5 GB VRAM minimum, so 12 GB leaves room for roughly 16 to 20k-token examples.
- SFT first, then DPO on your edit pairs. Start with LoRA rank 16, 1 to 2 epochs. More epochs on a few hundred examples usually just memorizes.
- Train with the same chat template you serve with. Unsloth calls a template mismatch the most common reason a fine-tune behaves worse after export.
- Realistic data needs: a few hundred good examples before you'll see a difference; 1,000+ edit pairs before DPO clearly helps.
- Not on 12 GB: the 27B (about 22 GB) and the 35B MoE. Those stay stock. If you ever want to tune them, rent a cloud GPU for a night, which counts as spending, so it's your call.

**4. Export.** Merge the adapter and export GGUF Q4\_K\_M. If Unsloth's one-step GGUF export fails for a merged Qwen3.5 checkpoint (a known issue), save in HF format and run llama.cpp's `convert_hf_to_gguf.py` yourself.

**5. Eval gate (blocks the swap).** The new model must match or beat the current one on all of these:

- **Your held-out tasks:** pass rate of the done-check within the step budget. This is the main score.
- **Tool-call validity:** the share of calls that parse and match the schema, on a fixed set of 100 prompts.
- **BFCL v4:** a sample of the Berkeley Function Calling Leaderboard, which can run against a local OpenAI-compatible endpoint. This catches regressions in general tool use.
- **A small coding set:** 30 to 50 problems with tests from your own languages, so it hasn't forgotten basics.

Pass: swap the GGUF in llama-server, keep the last two versions to roll back. Fail: keep the data, try again next cycle.

**What this won't do:** it won't make a 9B as smart as a frontier model. It will make it follow your conventions, call your tools the way you like, and stop repeating mistakes you've already corrected. That is the realistic win, and it compounds.

## Roadmap

Each phase ends with something you use every day. Don't start the next one until the last one is boring.

**Phase 0: Baseline (a weekend).** Install Ollama on the desktop and laptop. Pull qwen3.5:9b, qwen3.5:4b and qwen3-embedding:0.6b, plus gemma4:12b, deepseek-r1:8b and dolphin3 to try. Set `num_ctx` and `OLLAMA_KEEP_ALIVE`. Measure real tok/s for each with `ollama run <model> --verbose` at your actual context size, and replace the estimates in the model table. Run Hermes Agent against the 9B with `ollama launch hermes` and try 10 real tasks from your projects. Write down which fail and why. That list is your first eval set.

**Phase 1: MVP harness (2 to 3 weeks).** On the desktop only, with the 9B only: your Python loop, the MVP MCP tools (fs, shell, test, git), the failure summarizer and SQLite traces with an accept/edit/reject command. Done when it can take a failing test in one of your repos and make it pass, on a branch, without you touching it.

**Phase 2: Cluster and router (2 weeks, after the RAM upgrade).** Add Qwen 4 35B-A3B on llama-server (b12973 or newer) with expert offload and the MTP draft flag, and tune `--n-cpu-moe`. Put the 4B router, embeddings and autocomplete on the laptop, reached over Tailscale, with desktop fallback. Add web search (SearXNG), web fetch, code search and memory/skills. Done when the router escalates on its own and your harness beats your Phase 0 Hermes run on your eval list.

**Phase 3: First fine-tune (once you have about 300 good traces, likely 1 to 2 months in).** Curate, SFT then DPO on the 9B in Unsloth, export GGUF, build the eval gate. Ship only if it wins. Done when one adapter has passed the gate and you've rolled back at least once on purpose to prove you can.

**Phase 4: Ongoing.** Retrain every 2 to 4 weeks, re-test new open models against your gate when they drop (the leaderboard changes every few months), grow the skill library, and add browser tools if you need them.

## What you code by hand

These are the parts where writing it yourself teaches you the most, and where a bug teaches you how agents actually work. Let the agent write the plumbing around them, but you write these and their tests.

1. **The agent loop itself** (about 200 lines): message list, tool-call parsing, the act, check, retry cycle and the step budget. This is the heart of every agent, and once you've written one, Hermes, Claude Code and the rest stop being magic.
2. **The failure summarizer:** turning a 400-line pytest log into the 10 lines the model needs. Small, very testable, and it moves the pass rate more than any prompt tweak.
3. **The router's rules:** start as plain if/else on task labels and failure counts. You'll learn which tasks your small model can't handle, which is the most useful thing to know about your stack.
4. **Two or three MCP tools:** `fs.edit` (patch parsing is a great exercise in edge cases) and `test.run`. Write them test-first.
5. **The trace schema and the DPO pair builder:** the SQL tables and the script that turns your edits into chosen/rejected pairs. This is the part that makes the models yours, so you should understand every row.
6. **The eval gate script:** runs the held-out set against two endpoints and prints a pass/fail table. Short, and it forces you to define what "better" means.

**Leave to the agent (or to existing tools):** the MCP server boilerplate, SearXNG and Docker setup, the Unsloth training script (start from their notebook), GGUF conversion, the Tailscale config and any UI.

**A habit that pays off:** when the agent's diff is wrong, fix it by hand instead of re-prompting. You learn the code, and your fix becomes the best training pair in the dataset.

## MVP prompt chain

For a coding agent (Claude Code or similar) to scaffold Phase 1, run in order, grouped by effort so you switch once per block. Parts marked "you" are the ones from the section above: the agent writes the tests and stubs, you write the body.

**Block 1: xhigh**

1. **\[xhigh\] Design and contracts.** "Create a Python 3.12 repo `forge` with uv. Write ARCHITECTURE.md and typed interfaces only (no bodies) for: `Router`, `AgentLoop`, `ToolClient` (MCP), `TraceStore` (SQLite), `FailureSummarizer`, `EvalGate`. All models are reached through one OpenAI-compatible base URL from config. Define the SQLite schema for runs, steps, tool\_calls, verdicts and dpo\_pairs. Add pytest stubs that describe each contract's behavior."
2. **\[xhigh\] Agent loop tests.** "Write failing pytest tests for `AgentLoop` using a fake model client and fake tools: a tool call is parsed and executed, malformed JSON is repaired once then re-asked with the error, the loop stops when the done-check passes, it escalates the model after 2 failures, and it stops at the step budget with a report. Do not implement the loop; I'll write it."

**Block 2: high**

3. **\[high\] MCP server.** "Implement an MCP server with the official Python SDK exposing fs.read, fs.list, fs.search (ripgrep), fs.edit (search/replace patches, repo-confined), shell.run (timeout, deny-list, trimmed output), test.run and git.status/diff/branch/commit. Tight JSON schemas and one-line descriptions. Leave fs.edit's patch logic and test.run's parser as stubs with tests; I'll write those."
4. **\[high\] Trace store and verdict CLI.** "Implement `TraceStore` per the schema and a CLI: `forge run <goal> --check '<cmd>'`, `forge review <run_id>` that shows the diff and records accept/edit/reject, and on edit stores the final file versions so a DPO pair can be built."
5. **\[high\] Ollama and llama-server client.** "Implement the model client against the OpenAI-compatible API with streaming, tool calls, per-model `num_ctx`, timeouts, and fallback from the laptop's base URL to the desktop's."

**Block 3: medium**

6. **\[medium\] Config and setup docs.** "Add a config file for model names, base URLs and budgets, plus SETUP.md for Windows: Ollama Modelfiles with num\_ctx 32768, OLLAMA\_KEEP\_ALIVE, and a llama-server command (b12973 or newer) for Qwen 4 35B-A3B with MTP, reasoning\_effort set per request and --n-cpu-moe."
7. **\[medium\] Data export.** "Add `forge export --sft` and `--dpo` that write JSONL in the chat template Unsloth expects for Qwen3.5, with dedupe, secret scrubbing and a held-out split."
8. **\[medium\] Eval runner shell.** "Add `forge eval --a <url> --b <url>` that runs the held-out tasks against two endpoints and prints a table. Leave the scoring function as a stub with tests; I'll write it."

## Sources

Read Dec 3, 2026.

- Hermes Agent docs: [overview](https://hermes-agent.nousresearch.com/docs/), [architecture](https://hermes-agent.nousresearch.com/docs/developer-guide/architecture), [local Ollama setup](https://hermes-agent.nousresearch.com/docs/guides/local-ollama-setup)
- Ollama: [Hermes integration](https://docs.ollama.com/integrations/hermes), [tool-capable models](https://ollama.com/search?c=tools), [qwen3.6](https://ollama.com/library/qwen3.6), [qwen3.5](https://ollama.com/library/qwen3.5), [laguna-xs-2.1](https://ollama.com/library/laguna-xs-2.1), [embedding models](https://ollama.com/search?c=embedding), [importing models](https://docs.ollama.com/import)
- Qwen4-35B-A3B model card (35B with 3B active, n-gram table, thinking control): [huggingface.co/Qwen/Qwen4-35B-A3B](https://huggingface.co/Qwen/Qwen4-35B-A3B)
- Ollama qwen4 tags and sizes: [ollama.com/library/qwen4](https://ollama.com/library/qwen4)
- Qwen 4 35B local guide (GPU-side sizes per quant, 12 GB offload, MTP flag): [atomic.chat](https://atomic.chat/blog/guides/how-to-run-qwen-4-35b-locally)
- Ollama, your preferred families: [dolphin3](https://ollama.com/library/dolphin3), [dolphin-mistral](https://ollama.com/library/dolphin-mistral), [ministral-3](https://ollama.com/library/ministral-3), [mistral-small3.1](https://ollama.com/library/mistral-small3.1), [deepseek-r1](https://ollama.com/library/deepseek-r1:8b), [DeepSeek models](https://ollama.com/search?q=deepseek)
- Dolphin Mistral 24B Venice: [model card](https://huggingface.co/dphn/Dolphin-Mistral-24B-Venice-Edition), [API listing that says no function calling](https://developer.puter.com/ai/cognitivecomputations/dolphin-mistral-24b-venice-edition/)
- RTX 5070 speed estimates: [ModelFit](https://modelfit.io/gpu/rtx-5070/), [local-llm.net](https://www.local-llm.net/benchmarks/rtx-5070/), [LocalScore measured runs](https://www.localscore.ai/accelerator/168)
- 12 GB GPU picks: [atomic.chat](https://atomic.chat/blog/guides/best-local-llm-12gb), [cohorte.co](https://cohorte.co/blog/best-ollama-models)
- MoE expert offload with llama.cpp `--n-cpu-moe`: [mdda.net](https://mdda.net/blog/tech/dl/llama-cpp-moe-on-an-old-gtx-1080)
- Unsloth: [VRAM requirements](https://unsloth.ai/docs/get-started/fine-tuning-for-beginners/unsloth-requirements), [Blackwell RTX 50 guide](https://unsloth.ai/docs/blog/fine-tuning-llms-with-blackwell-rtx-50-series-and-unsloth), [Qwen3.5 fine-tuning](https://unsloth.ai/docs/models/qwen3.5/fine-tune), [Qwen3.5 local run notes](https://unsloth.ai/docs/models/qwen3.5), [Qwen3.5 GGUF export issue](https://github.com/unslothai/unsloth/issues/4534)
- NVIDIA: [training on a Blackwell desktop with Unsloth](https://developer.nvidia.com/blog/train-an-llm-on-an-nvidia-blackwell-desktop-with-unsloth-and-scale-it/)
- Berkeley Function Calling Leaderboard: [leaderboard](https://gorilla.cs.berkeley.edu/leaderboard.html), [eval code](https://github.com/ShishirPatil/gorilla/tree/main/berkeley-function-call-leaderboard)
