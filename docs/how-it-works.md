# How Agent works

Agent is an overlay, not part of the platform. This repo carries two store libraries, `agent` and `kb`, and their generated FFI dylib crates, `agent/` and `kb/`. `tools/setup.sh` symlinks them into a Newbound checkout, seeds an instance-local `scratch` library from `tools/scratch-seed`, builds, and adds `agent` to `apps=` in `config.properties`. Without the overlay Newbound builds and runs unchanged.

The chat runs its tool loop in the browser: `agent.agentloop`'s `chatTurn` calls `agent.llm.chat_llm` once per round, runs each returned tool call through the page's normal command API, and stops mutating calls at a typed confirm. `chat_llm` picks a provider arm from `LLM=` in `runtime/agent/botd.properties`. Everything else (the archivist, the plan worker, the executive, the committer) runs server-side and calls the same `chat_llm`.

The working process and design history live in this repo's other notes: [interim-process.md](interim-process.md), [understandingloop.md](understandingloop.md), [one-memory-cycle.md](one-memory-cycle.md), [perception-contract.md](perception-contract.md), [harvest-cycle.md](harvest-cycle.md), [spectrum-cycle.md](spectrum-cycle.md), [runbook-5b.md](runbook-5b.md), [claudecode-arm.md](claudecode-arm.md) and [ffi-dynamic-loading.md](ffi-dynamic-loading.md). They're plans and records, not descriptions of today's code. Where they differ from this page, the code wins.

## Parts

| Control | What it is |
|---|---|
| `agent.agent` | Page boot (`/agent/index.html`). Mounts `agent:chat` |
| `agent.chat` | The app: **Chat**, **Memory**, **Prompts**, **Mind** and **Plan** tabs, the sessions list (pins, groups), confirm bar, attachments. Commands `upload`, `session_index`, `session_open`, `session_touch`, `session_search` |
| `agent.agentloop` | Headless JS library: `chatTurn`, `gateFor`, the meta-tools (`find_tools`, `describe_tool`, `call_command`), `DEFAULT_TOOLS`. Commands `get_auto_approve`, `get_tool_budget` |
| `agent.memory` | Headless JS library: the `memory:index` fence and `packFor`, the per-ask memory pack (12 entries at most) |
| `agent.stage` | The scratchpad: `mount`, `evaluate`, `outline`, `capture` |
| `agent.prompts` | The core prompt, in its `prompt` facet |
| `agent.llm` | `chat_llm` (the provider gate), the arms `llm_openai`, `llm_anthropic`, `llm_gemini`, `llm_ollama`, `llm_local`, `llm_remote`, `claude_code`; `ask_llm`; `tool_loop` (the server-side loop); `last_request` |
| `agent.plugin` | `list_tools` (the MCP catalog), `describe_command`, `control_query` |
| `agent.archivist` | Memory formation: `log_turn`, `consolidate` (30-minute timer), `remember`, `recall`, `adjudicate`, `promote`, `reverify`, `connect`, `wonder`, `decay`, `bootstrap`, `seed_export`. Extraction prompt in its `prompt` facet |
| `agent.plan` | The **Plan** board and the plan worker: `board`, `add_item`, `move_item`, `add_note`, `step_item`, `worker_start` (run-once `worker_boot` timer at 10 s), `worker_status`, `set_autonomy`, `run_control`, activity and checkpoint commands, `test_*` contracts |
| `agent.executive` | The background loop: `start`, `stop`, `status`, `perceive`, `set_drive`, `salience_log`, `consolidate_room` |
| `agent.sensor` | The journal tailer: `start`, `stop`, `status`, `git_sense`, `system_sense` |
| `agent.committer` | Model-written commits: `sweep` (5-minute timer), `sweep_repo`, `compose_message`, `set_enabled`, `status` |
| `agent.model` | Settings (`get_settings`, `set_setting`) and the resident model service: `bootstrap`, `salience`, training, persona, datasets, adapters, recipes |
| `agent.msg`, `agent.context` | The message store and context assembly |
| `agent.tools` | Host helpers: `read_file`, `list_dir`, `get_path_info`, `read_properties`, `write_properties`, `get_time`, `run_local`, `ssh_run`, `rsync_push` |
| `agent.browser`, `agent.browser_builder` | Automation of Noobscape, a patched Firefox 128 ESR, and a wizard that builds it |
| `agent.askrow`, `agent.describebtn`, `agent.memorypane` | Development plugins, declared in their `plugin` facets: the notebook ask row, the **generate ▸** button, the control editor's memory tab |
| `kb.*` | Memory domains, one control per domain, entries in each `memory` facet. The plan board is a set of records in `kb` (see Data) |

Command reference for the platform side: [dev.md](https://github.com/mraiser/newbound/blob/master/docs/reference/dev.md) (the `dev.code` write API the agent drives) and [app.md](https://github.com/mraiser/newbound/blob/master/docs/reference/app.md).

## A chat turn

1. **Send** checks the user is signed in. If not, or if the last save failed, it shows the save banner and stops.
2. Attachments upload through `agent.chat.upload` to `runtime/agent/uploads/<timestamp>-<name>`. The message gets an `[ATTACHED FILES …]` block with the paths. Text files up to 32 KB are inlined. Image paths go in the message's `images` array.
3. The system message is rebuilt: the core prompt (`agent.prompts` `prompt` facet) + the chat shell + the tools prompt + the owner addendum (`runtime` record `agentchataddendum`).
4. A `[CONTEXT]` user message carries the viewctx snapshot, which in the app is the `memory:index` fence.
5. The session saves (`app.app.write` to the `runtime` library, over the websocket, falling back to HTTP).
6. `chatTurn` loops up to `TOOL_BUDGET` rounds (default 10). Each round appends the memory pack to the system message and calls `chat_llm` with the whole conversation and the tool list: the meta-tools, the scratchpad tools, and the `DEFAULT_TOOLS` present in the catalog.
7. Each tool call runs through `execTool`: the gate, then `invokeCommand` as the signed-in user. The result shows in full in the cell (cut at 20,000 characters) and goes back to the model cut at 4,000.
8. A text reply ends the turn. When the budget runs out, one more toolless call asks for a summary.
9. The reply is saved, captured to the message store (`agent.msg.capture`, venue `chat`), and queued for the archivist (`log_turn`, ask and reply cut at 4,000 characters each).
10. After the session's first reply, and unless it was renamed, one more call names it: `agent.llm.ask_llm`, no tools, the first message and reply cut to 700 and 500 characters, "2 to 6 words" asked back. The page never waits for it. The name goes into the record's `title` on the page's own save chain, and `session_index` op `retitle` updates the list's row. With no model or an error, the title stays the first message without a kickoff opener such as "You are continuing the …".

## The session list

`agent.chat.session_index` folds the user's append-only index, `runtime/agent/chat/<user>.jsonl`, into `{id, title, time, group?, pinned?}` rows. Ops: `list`, `delete` (a tombstone row), `rename` (also stamps `custom_title` on the record), `pin`, `group` (one group per session, 80 characters max), `regroup` (`{"from","to"}`: rename a group, or an empty `to` to ungroup), `retitle`, and `reorder` (kept, but the app no longer uses it: pinning replaced drag-to-reorder). Rename, pin, group, regroup and retitle copy the row's title, time, group and pin forward, so the newest row per id is always complete and the order never changes. A group exists while a session names it. The order of groups and which ones are folded live in the browser's `localStorage`, per user. A delete waits about 6 seconds for **Undo** and is sent when the page closes.

## The permission gate

`gateFor(name, entry)` in `agent.agentloop` decides `auto` or `confirm`, in this order:

1. `AUTO_APPROVE_TOOLS` is on (`1`, `true`, `yes`, `on`): `auto`. Read once when the page loads.
2. `dev-code-remember`: `auto`.
3. MCP tags `agent-confirm` or `agent-auto`, when present.
4. The command name (the last part of `lib-ctl-cmd`) is one of `list`, `read`, `get`, `search`, `describe`, `lib_info`, `check`, `current`, `info`, `peers`, `libs`, `apps`, `assets`, `asset`, `lookup`, or starts with one of them plus `_`: `auto`.
5. Everything else: `confirm`.

`confirm` shows the confirm bar. The user types the command name and presses Enter. In the chat, a command you've allowed once gets the one-click **run it** form for the rest of the page's life. The Development ask row asks again each time.

The scratchpad tools (`stage`, `eval`, `snapshot`) have their own grant: typing `pad` once per session. `eval` runs arbitrary JS in the chat page, with the page's session.

Commands run through the browser API, so `check_auth` applies. Every `agent` command has empty readers, so in practice the user is an admin.

Two paths have no gate:

- **`agent.llm.tool_loop`**, used by `agent.plan.step_item`. It lists `dev.code` commands as tools and runs the commands the model returns server-side, with no confirm step. Its guards are the round limit (`TOOL_BUDGET`, at least 24, at most 1000), a stop after three identical calls in a row, and `MAX_PLAN_STEPS`.
- **The `CLAUDECODE` arm**, `agent.llm.claude_code`. It runs `claude -p` and ignores Newbound's tool list. With `CLAUDE_CODE_MCP` set, it passes `--allowedTools mcp__<server>` for every configured server, unless the permission mode is `bypassPermissions`, `CLAUDE_CODE_AUTO_ALLOW=off`, or `CLAUDE_CODE_ARGS` brings its own list. Built-in Claude Code tools are off unless `CLAUDE_CODE_TOOLS` names them.

## Providers

`chat_llm` reads `system.apps.agent.runtime`, the in-memory copy of `botd.properties`. `set_setting` updates that copy and rewrites the file, so a change from **Mind** applies on the next call. A hand edit to the file needs a restart.

| `LLM=` | Endpoint | Key | Tools | Images |
|---|---|---|---|---|
| `VLLM` (default) | `VLLM_URL` (required) | `VLLM_KEY`, optional | yes | yes |
| `OPENAI` | `OPENAI_URL`, default `https://api.openai.com/v1/chat/completions` | `OPENAI_KEY`, required for the default URL | yes | yes |
| `ANTHROPIC` | `ANTHROPIC_URL`, default `https://api.anthropic.com/v1/messages` | `ANTHROPIC_KEY`, required, sent as `x-api-key` | yes | yes |
| `GEMINI` | `GEMINI_URL`, default Google's `generateContent` URL | `GEMINI_KEY`, required, sent as `x-goog-api-key` | yes | yes |
| `OLLAMA` | `OLLAMA_URL`, default `http://127.0.0.1:11434/api/chat` | `OLLAMA_KEY`, optional | yes | yes |
| `LOCAL` | `http://127.0.0.1:<MODEL_SERVICE_PORT>/chat` (8077) | none | no | no |
| `REMOTE` | Peer `LLM_REMOTE`, through `app.app.exec` on that peer | none | passed through | passed through |
| anything else | `LLM_CTL=lib:ctl:cmd` | none | if the command takes `messages, tools` | no |

Any `<ARM>_KEY` may also be spelled `<ARM>_API_KEY`. `<ARM>_HEADERS` adds `Name: value` pairs after the arm's own auth header. The HTTP arms time out after 600 s and make up to 4 attempts on retryable failures.

Choosing **Claude Code (CLI)** in **Mind** sets `LLM=CLAUDECODE` and `LLM_CTL=agent:llm:claude_code`. The arm flattens the conversation to one prompt on stdin, replaces Claude Code's system prompt (`CLAUDE_CODE_SYSTEM_MODE=replace`), removes `ANTHROPIC_API_KEY` and `ANTHROPIC_AUTH_TOKEN` from the child's environment unless `CLAUDE_CODE_ALLOW_API_KEY=on`, and kills the process group after `CLAUDE_CODE_TIMEOUT` (600 s) or `CLAUDE_CODE_IDLE_TIMEOUT` (1200 s) of silence. Details in [claudecode-arm.md](claudecode-arm.md).

`REMOTE` resolves this instance's `chat_llm` id as the remote id unless `LLM_REMOTE_ID` is set. A request too large for one peer frame (about 16 KB encrypted) is refused unless `LLM_REMOTE_SPLIT=on`. The reply always fits in one frame.

## Memory

- A domain is any control with a `memory` facet: a JSON array of `{claim, detail?, tags, source?, confidence, time}`. `kb` controls are the instance's own domains. Other libraries' memory facets are their shipped manuals.
- `agent.archivist.remember` validates and appends one entry, stamps a facet source's hash, and journals the write. An entry aimed at a domain inside a registered git repo goes to `runtime/agent/memory-overlay/<lib>.<ctl>.jsonl` instead; `promote` is the only way into the shipped facet.
- `log_turn` appends to the `runtime` record `archivist_queue`, 200 turns at most, oldest dropped. `consolidate` (timer: every 30 minutes, first run 10 minutes after start) sends the queue and the existing claims to the model with the archivist prompt, takes at most 5 entries from the first JSON array in the reply, and files them through `adjudicate` → `remember` with the tag `unreviewed`. A failed model call leaves the queue for the next sweep.
- The **Memory** tab writes through `dev.code.patch_control_facet` with the facet hash as base, with a label that starts `memory: reviewed`, `memory: edit` or `memory: forget`. **remember** calls `agent.archivist.remember`. **+ kb domain** calls `dev.code.create_control` in `kb`.
- A fresh clone has no `data/kb` (it's gitignored). `tools/setup.sh` seeds it from [kb-seed.json](kb-seed.json) with `agent-archivist-bootstrap`.

## Plan worker

1. `PLAN_AUTONOMY=on` (from either switch) starts `agent.plan.worker_start`. The `worker_boot` timer restarts it 10 s after Newbound starts.
2. The worker steps one eligible item at a time: `accepted` or `in-progress`, under `MAX_PLAN_STEPS` (default 20), not parked. In-progress before accepted, then board order.
3. `step_item` moves the item to `in-progress`, builds a prompt from the claim, detail, notes and the last checkpoint, and runs one `tool_loop` turn.
4. The model ends with `STATUS:`. `DONE` needs a `VERIFIED:` line and passes a separate completion-gate model call; the item moves to `completed`. `BLOCKED` moves it to `blocked`. Anything else stays `in-progress`.
5. With nothing eligible, the worker makes no model calls and re-reads the board hash every 5 s. A failed step retries after 5 minutes, doubling to an hour. Other outcomes park the item until a person changes it.
6. `PLAN_STEPS_PER_HOUR` caps reasoning turns per sliding hour (unset or 0: no cap). **pause** and **stop** write a run control record that `tool_loop` reads at the next model or tool boundary. Nothing is killed.

`done` and `accepted` are set only by a person dragging the card.

## Background loops

- `agent.sensor.start` tails every library's patch journal, and calls `git_sense` (registered repos, about every 30 s) and `system_sense`. Cursors persist in `runtime/agent/store_sense.json` and `runtime/agent/git_sense.json`. Each change becomes a perception for `agent.executive.perceive`.
- `agent.executive.start` drains perceptions, recalls related claims, and with `SALIENCE=on` asks the local model service for a salience score. Uncertain scores go to the chat provider, at most one call per 5 s. When idle it spends `drive` acts per hour (default 4, in memory only) on memory upkeep.
- Neither starts by itself. Both stop when Newbound stops.
- `agent.committer.sweep` runs every 5 minutes for repos turned on in `runtime/agent/commit-repos.json`. Per changed store unit it sends the diff to `compose_message`, commits, and pushes. It refuses on `master`, `main` or a detached HEAD, and falls back to a mechanical message when the model fails.
- `export_tick` runs every minute and exports training material only when `CURRICULUM_EXPORT_MIN` is set.

## The local model service

`agent.model.bootstrap` installs and launches a nanochat-based service from `_ASSETS/service.py` on `MODEL_SERVICE_PORT`. It may clone `NANOCHAT_REPO` and train when the checkpoint folder is empty. The service scores salience for the executive, trains continuously when `MODEL_TRAIN=on`, and serves `LLM=LOCAL` once a version passes `USER_GATE`. `service_stop` frees the GPU. The full design is in [runbook-5b.md](runbook-5b.md) and the spectrum notes, starting at [spectrum-cycle.md](spectrum-cycle.md).

## Data

| What | Where |
|---|---|
| Settings and keys | `runtime/agent/botd.properties`, plain text |
| Chat sessions | `runtime` library records, `readers: []`, `data.username` = owner, `{title, custom_title?, time, messages, transcript}` |
| Session index | `runtime/agent/chat/<user>.jsonl`, append-only; delete is a `{deleted:true}` row |
| Unsaved chat backup | Browser local storage, `agent.chat.unsaved.<user>` |
| Uploads | `runtime/agent/uploads/<timestamp>-<name>`, never removed |
| Owner addendum | `runtime` record `agentchataddendum` |
| Message store | `runtime` library content and occurrence records, index `runtime/agent/msg/index.jsonl` |
| Archivist queue | `runtime` record `archivist_queue` |
| Memory | `kb` controls' `memory` facets; overlay `runtime/agent/memory-overlay/` |
| Plan board | `kb` records `plan_index` and `plan_<kind>_<id>`, written atomically by `agent.plan.store` (the old `kb.plan` facet is imported once, then emptied); run records in the `runtime` record `agent_plan_runs` |
| Request capture (`LLM_CAPTURE=on`) | `runtime/agent/model/capture/d<day>.jsonl` plus `runtime` records |
| Committer repos | `runtime/agent/commit-repos.json` |
| Persona examples | `runtime/agent/model/persona/persona.jsonl` |
| Alert kinds | `data/agent/_ASSETS/alerts.json`: `agent.approval`, `agent.reply`, both on by default |

`data/kb`, `data/scratch`, `scratch/` and `runtime/` are gitignored here.

## Over the network

- To the chat provider, on every call: the whole conversation (system prompt, `[CONTEXT]` fence, messages, tool calls, tool results), the tool definitions, and images as base64 for arms that read them.
- To the chat provider from the background: archivist queues and existing claims; diffs from the committer; plan prompts and `tool_loop` tool results; executive escalations.
- `REMOTE`: the request goes to the peer over the peer link.
- `ssh_run` and `rsync_push` reach other machines with the host user's SSH keys, after a confirm in chat.
- `agent.committer` pushes to each enabled repo's remote.
- `agent.browser` opens whatever URL it's given.
- `agent.model.bootstrap` may clone `NANOCHAT_REPO` (GitHub by default) and install its environment.
- Nothing else leaves the device. With a local arm, and without automatic commits, `ssh_run`, `rsync_push`, the browser tools or a model bootstrap, no traffic leaves your network.

## Security

- Every `agent` command has `readers: []`: admins only. The library meta lists `anonymous`, so the page loads, but no command answers a non-admin.
- `session_open` and `session_search` return a session only when `data.username` is the asking user. Another admin can still read the record with `app.app.read`.
- `get_settings` masks any key containing `KEY`, `TOKEN` or `SECRET`; `set_setting` refuses those keys. `<ARM>_HEADERS` isn't masked.
- `agent.tools.read_file`, `list_dir`, `read_properties` and `get_path_info` gate as `auto` and read any path the server process can read.
- The archivist prompt tells the model never to file secrets. Nothing enforces it.

## Settings

All in `runtime/agent/botd.properties`. **Mind** → **Advanced** lists them.

| Key | Default | Changes |
|---|---|---|
| `LLM` | `VLLM` | The provider arm |
| `<ARM>_MODEL`, `<ARM>_URL` | see Providers | Model and endpoint |
| `<ARM>_KEY` / `<ARM>_API_KEY` | none | API key. File only |
| `<ARM>_HEADERS` | none | Extra request headers |
| `LLM_CTL` | none | Custom command, `lib:ctl:cmd` |
| `LLM_REMOTE`, `LLM_REMOTE_ID`, `LLM_REMOTE_SPLIT` | none, this `chat_llm` id, off | The `REMOTE` arm |
| `CLAUDE_CODE_*` | `SYSTEM_MODE=replace`, `TIMEOUT=600`, `IDLE_TIMEOUT=1200`, `AUTO_ALLOW=on`, `ALLOW_API_KEY=off`, `CONTEXT=on`; others empty | The Claude Code arm |
| `TOOL_BUDGET` | 10 in chat; 24 floor in `tool_loop` | Tool rounds per turn, capped at 1000 |
| `AUTO_APPROVE_TOOLS` | off | Skips every chat confirm |
| `PLAN_AUTONOMY` | off | Runs the plan worker |
| `MAX_PLAN_STEPS` | 20 | Steps per item before it waits |
| `PLAN_STEPS_PER_HOUR` | no cap | Worker turns per hour |
| `SALIENCE`, `SALIENCE_STEER`, `SALIENCE_BANDS` | `off`, `on`, `low=0.2,high=0.8,deep=6` | Local salience scoring |
| `MODEL_*`, `USER_GATE`, `USER_LORA`, `NANOCHAT_*` | see **Advanced** | The local model service |
| `LLM_CAPTURE` | off | Records every provider request |
| `CURRICULUM_EXPORT_MIN` | off | Minutes between automatic training exports |

## Limits and edge cases

- `LLM` defaults to `VLLM` with no `VLLM_URL`, so a fresh install's first ask errors.
- In the chat, a command allowed once stays allowed until the page reloads.
- `dev.code.remember` no longer exists, but the chat shell, the tools prompt, `DEFAULT_TOOLS` and the **Memory** form's caption still name it.
- The chat, `agent.memory` and the **Prompts** caption point to `docs/agent-app.md`, `docs/memory.md` and `docs/prompting.md`, which aren't in this repo.
- With the default timeouts, `CLAUDE_CODE_IDLE_TIMEOUT` (1200 s) is longer than `CLAUDE_CODE_TIMEOUT` (600 s), so only the wall clock ever fires.
- `set_drive` isn't saved; the drive returns to 4 on restart.
- `AUTO_APPROVE_TOOLS` and `TOOL_BUDGET` are read when the chat page loads.
- No cost is shown. `cost_usd` is recorded only with `LLM_CAPTURE=on`, and only arms that report it (Claude Code) fill it.
- `tools/setup.sh` is POSIX `sh` with symlinks, with no Windows branch.

## Feature checks

Setup for every check unless it says otherwise: a disposable instance with the overlay ([scratch-instance.md](../tools/scratch-instance.md)), signed in as `admin`, `LLM=OLLAMA` with a tool-capable model. Automated checks: the browser smoke `tools/smoke/scratchpad.mjs` (P), and the `agent.plan` contract commands (`test_cutover_contract`, `test_run_control_contract`, `test_continuity_contract`).

| ID | Steps | Expected | Test |
|---|---|---|---|
| `AGENT-01` | Build Newbound without the overlay; open Applications and Peers | Builds, runs, no Agent | *none* |
| `AGENT-02` | Open **Mind** → **Conversation**, open **Chat provider** | The nine choices | *none* |
| `AGENT-03` | Disconnect from the internet; ask "list the libraries" | Reply with a `list_libraries` cell | *none* |
| `AGENT-04` | Put `ANTHROPIC_KEY=x` in `botd.properties`; restart; open **Advanced** | Shown as `••••••`, locked; `set_setting` refuses it | *none* |
| `AGENT-05` | Change **Model**; **Review changes**; **Discard**; change again; **Apply** | Review lists the change; Discard drops it; Apply saves it to the file | *none* |
| `AGENT-06` | Choose **Gemini** with **Model** empty | "Fill in … before using this provider."; Apply disabled | *none* |
| `AGENT-07` | Two instances; A `LLM=REMOTE`, `LLM_REMOTE=<B>`; ask on A | B's provider answers | *none* |
| `AGENT-08` | `LLM=LOCAL` with a released version; ask for a file listing | Plain text, no tool cells | *none* |
| `AGENT-09` | Empty box; type, Shift+Enter, type, Enter | **Send** faded while empty; a two-line message sent | *none* |
| `AGENT-10` | Ask "read agent.chat's html" | A `dev.code.read_control_facet` cell with args and result | *none* |
| `AGENT-11` | Ask for a command list | `list_commands` runs with no confirm bar | *none* |
| `AGENT-12` | Ask it to create a control; type a wrong name; Enter | Refused; then with the right name, it runs | *none* |
| `AGENT-13` | Allow `create_control`; ask for a second control | "run create_control again?" with **run it** | *none* |
| `AGENT-14` | **cancel** a confirm | Cell "denied by the user"; agent continues | *none* |
| `AGENT-15` | `TOOL_BUDGET=1`; restart; ask for two reads | One round, then a summary reply | *none* |
| `AGENT-16` | Attach a 21 MB file | An error cell saying attachments are capped at 20 MB; the file isn't attached | *none* |
| `AGENT-17` | Attach a 1 KB `.md` and a PNG | The text is inlined; the PNG path is in `images` | *none* |
| `AGENT-18` | Ask something that needs a confirm; switch tabs | **Agent needs your OK** alert | *none* |
| `AGENT-19` | Sign out in another tab; send | "Not saved: you've been signed out." with **Sign in again** | *none* |
| `AGENT-20` | Chat; reload | The same session opens | *none* |
| `AGENT-21` | Press **New session**, chat, open the old session | Both in the list, each intact | *none* |
| `AGENT-22` | ⋯ → **Rename**; reload; ⋯ → **Download as Markdown** | The new title after reload; a `.md` file | *none* |
| `AGENT-23` | **Search sessions** for a word from one message | That session, the word in bold in its excerpt | *none* |
| `AGENT-24` | ⋯ → **Delete**, **Undo**; then **Delete** and wait 6 s | Back after Undo; then gone, the `runtime` record still exists | *none* |
| `AGENT-25` | Ask it to stage a control; type `pad` | Mounted; a second stage runs without asking | P "stage answers with the rendered structure (props JSON may hold colons)", "eval drives the control: two clicks from 3 → 5" |
| `AGENT-26` | Reload after staging | Empty pad; **↻ re-mount** brings it back | P "after a reload the pad is empty", "the thread offers re-mount", "re-mount brings the control back" |
| `AGENT-27` | Open **Memory** | Libraries with domains and counts | *none* |
| `AGENT-28` | Remember an entry with a facet source; edit that facet | "stale? referent changed" | *none* |
| `AGENT-29` | **✓ reviewed**, **edit**, ✕ **really forget?** | Each appears as a `memory:` patch in the journal list | *none* |
| `AGENT-30` | **remember** a claim; **+ kb domain** `test-dom` | Entry appears; `kb.test-dom` appears | *none* |
| `AGENT-31` | Chat twice; ⚙ → **Sweep now** | A "swept … · filed … · skipped …" note; filed entries are tagged `unreviewed` | *none* |
| `AGENT-32` | Add "Answer in French." to the addendum; save; ask | A "saved" note; the reply is in French | *none* |
| `AGENT-33` | Turn both switches on; restart | Both off after restart | *none* |
| `AGENT-34` | Set **Self-initiated activity** to 2; apply | `agent.executive.status` drive = 2 | *none* |
| `AGENT-35` | Turn a repo on while it's on `main`; **Commit now** | "refused: on its default branch" | *none* |
| `AGENT-36` | **Release GPU** | Service stops; **Start / repair service** brings it back | *none* |
| `AGENT-37` | Add 5 rows in **Local personality** | The fifth is marked "held out for the check" | *none* |
| `AGENT-38` | **+ proposed** an item; drag it to accepted | Card moves; the item's lifecycle changes in the `kb` plan records | `test_cutover_contract` |
| `AGENT-39` | Autonomy on; restart | Worker running again after about 10 s | *none* |
| `AGENT-40` | `MAX_PLAN_STEPS=1`; accept an item | After one step it waits for re-approval | *none* |
| `AGENT-41` | Let an item finish | It is in completed, not done | *none* |
| `AGENT-42` | **+ note** on an in-progress item | The next step's prompt includes the note | *none* |
| `AGENT-43` | **pause** during a run; **resume** with guidance | Stops at the next boundary; resumes | `test_run_control_contract` |
| `AGENT-44` | Register `agent-askrow`; ask a mutating question twice | Two typed confirms, one per ask | *none* |
| `AGENT-45` | Register `agent-describebtn`; **generate ▸** on a command | A drafted description in the field, not yet saved | *none* |
| `AGENT-46` | ⋯ → **Pin to top**; reload | The session under **Pinned** with a pin in place of its time | *none* |
| `AGENT-47` | ⋯ → **Move to group** → **New group…** `Test`; drag a second session onto `Test` | `Test` with both sessions; the index rows carry `group` | *none* |
| `AGENT-48` | Fold `Test`; reload; **+** on `Test`; chat | Still folded; the new session opens in `Test` and stays there after its first save | *none* |
| `AGENT-49` | Group ⋯ → **Rename** `Test2`; then **Ungroup** | Sessions under `Test2`; then back in the date list, none deleted | *none* |
| `AGENT-50` | Start a session, chat once; rename another; chat | A few-word name after the first reply; the renamed one keeps its name | *none* |
| `AGENT-51` | Turn on **Show details**; open **Mind** | Setting names (`LLM`, `ANTHROPIC_MODEL`, …) shown | *none* |

Four features have automated checks. The chat, the gate and the providers have none.
