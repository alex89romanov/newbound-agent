# newbound-agent

The Newbound agent, as a library set you drop into a newbound checkout:

- `data/agent/` — the LLM plugin: providers and tool loop (`agent.llm`),
  the notebook and chat shells, the archivist's memory formation.
- `data/kb/` — the knowledge base: claims with provenance and source
  content hashes (staleness is detectable), doctrine, monthly rollups.
- `tools/scratch-seed/` — the empty skeleton a fresh instance's own
  scratch library is copied from (scratch itself is instance-local and
  never in git; see below).
- `agent/`, `kb/` — the generated FFI dylib crates, tracked
  so the Rust is reviewable as ordinary source.
- `docs/` — the agent/process docs. **Read `docs/interim-process.md`
  first** — it is the working process this repo exists to serve.
- `tools/` — the smoke battery, disposable-instance recipe, validator,
  and pure check suites.

The agent is a plugin, optional by design. This repo is the durable home
of the harness; the platform lives in the newbound repo and knows nothing
about this one.

Docs: [user guide](docs/guide.md) · [how it works](docs/how-it-works.md).

## Setup — one command

Check this repo out (github.com/mraiser/newbound-agent) next to a
newbound checkout, then:

```bash
path/to/newbound-agent/tools/setup.sh    # finds the sibling checkout;
                                         #   or pass its path explicitly
```

Idempotent: on a fresh clone it is the complete first-time sequence
(symlink overlay → `cmd/` scaffold if absent → the transitional flowlang
patch while 0.3.34 is unpublished → host build → `newbound rebuild`,
which writes the workspace exclude and regenerates scaffolds/api.rs —
the initializer is FFI-agnostic since the hotswap upgrade
(`docs/ffi-dynamic-loading.md`), nothing is baked in → host build → the
three dylibs → agent-app staging), finishing with the git hygiene below
and the overlay probe as proof. On an already-set-up checkout every step
short-circuits and the whole run takes seconds. Afterwards
`./target/release/newbound` serves the web UI (the agent app at
`/agent/index.html`, port per `config.properties`) and
`./target/release/newbound mcp` serves the store to a coding harness.

The app staging is the piece of the platform's `install_lib` step the
overlay doesn't cover: the server serves only apps listed in
`config.properties`, and the app shell must exist under `runtime/agent`.
Setup copies `data/agent/_APPS/agent` there, excludes it via the
per-clone `.git/info/exclude` (the platform's tracked `.gitignore`
doesn't know the agent), and ensures `agent` is in the `apps` list —
creating `config.properties` from the example when absent, appending to
the list when present. A bare `newbound mcp` run auto-creates the file
with `http_port=0` (no HTTP listener) — never a choice anyone made, so
setup normalizes exactly that value to `8080`; any other key, and any
deliberately chosen port, is left alone.

The overlay symlinks `data/agent`, `data/kb`, `agent/` and `kb/` into
the checkout, and copies `tools/scratch-seed` to the checkout's own
`data/scratch` and `scratch/` when they are absent. Library discovery follows
symlinks (`read_dir` + `Path::is_dir()` — verified), so the platform,
`flowb`, the hotswap loader and its poller, and `newbound mcp` see
ordinary directories.

The git hygiene handles the two kinds of builder-written local state so
neither can land in an accidental commit:

- **newbound repo**: `newbound rebuild` rewrites `Cargo.toml` (the
  workspace exclude) and `newbound_core/src/api.rs` with overlay
  knowledge. Never committed there — the agent is optional by design —
  so setup marks them skip-worktree
  (undo: `git update-index --no-skip-worktree <file>`).
  `src/generated_initializer.rs` stays in the skip-worktree set out of
  caution, but since the hotswap upgrade it regenerates byte-identical
  with or without the overlay — nothing FFI is baked in anymore.
- **this repo**: the rebuild regenerates each FFI crate's `src/api.rs`
  against the libraries present in *that* checkout, deleting stubs for
  libraries installed elsewhere (`camera`, `hollis`, …). Setup reverts
  that environment-induced churn unless the file already carried edits
  before it ran; intentional regeneration gets committed together with
  its `data/` changes as usual.

### MCP attachment and the fallback driver

The checkout's `.mcp.json` attaches `./target/release/newbound mcp` to
the coding harness natively — but only if the binary exists when the
session starts; a session that begins on an unbuilt container loses the
native attachment for its lifetime even after building.

Setup ends with an **attachment sense**: it can't read the client's
tool surface, but a live `newbound mcp` process means some client is
attached, and no process means none is — in which case it says why
(a binary built by that very run could not have been spawned by an
already-running client) and prints the fix for the environment it's in:
restart/reconnect for Claude Code CLI/IDE, the environment setup script
for web sessions, and for **Claude Desktop** — which doesn't read
`.mcp.json` at all — a paste-ready server entry for its config
(Settings → Developer → Edit Config) with the checkout's absolute path
baked in, wrapped in `sh -c 'cd … && exec …'` because the server
operates on its cwd's store.

Getting the binary built *before* session start: the reliable way on
Claude Code on the web is the **environment's setup script** — point it
at `newbound-agent/tools/setup.sh` (it self-locates from any cwd). This
repo also carries a SessionStart hook
(`.claude/hooks/session-start.sh`), but repo-level hooks only load when
this repo is the session's project directory: in a two-repo session
(newbound + newbound-agent side by side — the normal layout) the
project directory is their parent and the hook does **not** fire
(verified 2026-08-12). Build artifacts don't persist across sessions
either — consecutive test sessions each cold-started — so without the
environment setup script, native attachment never happens in this
layout and `nb-call.py` is the norm.

For a session where attachment already failed, `tools/nb-call.py`
drives the same tool surface over stdin JSON-RPC:

```bash
tools/nb-call.py --list dev-code-              # discover
tools/nb-call.py dev-code-search_commands '{"lib":"","ctl":"","query":"memory"}'
```

## Alerts

On a Newbound with Alerts (mraiser/newbound#76), the Agent chat raises two
alerts while its page is out of sight (another tab, window or app): **Agent
needs your OK** when it asks to run a command, and **Agent replied** when a
reply that took 30 s or more arrives. They pop up on your other Newbound
pages, or as a system notification. Both are on by default; **Alert
settings**, under the bell, turns them off (the Agent page has no bell yet;
**Open alert settings** in Applications' Settings opens it too). The kinds are declared in
`data/agent/_ASSETS/alerts.json`. An older Newbound: nothing changes.

## The scratch pattern

Scratch is instance-local (owner's rule, 2026-11-10): it is never linked
into this repo, nothing of it is tracked, and it never reaches GitHub.
`tools/overlay.sh` copies `tools/scratch-seed` (meta.json, a controls
index with the one empty control, the crate scaffold) to the checkout's
own `data/scratch` and `scratch/` when they are absent, and replaces a
legacy symlink into this repo with a real local copy. Scratch is where
the agent's transient evals and self-authored skills live - no
production code.

## Provenance

Carved from `alex89romanov/newbound` @ `796a598` (2026-08-09). File-level
git history stays in that repo; the store's own `_patches` journals inside
`data/agent`/`data/kb` carry the authoring history and travel with this
repo.
