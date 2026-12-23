# Agent

Agent adds an optional AI assistant to Newbound: a chat that can read and change things on this device through Newbound's own commands. By default it asks for your OK in the chat before it runs a command that can change something. With the Claude Code provider, Claude Code's own permission setting decides instead.

## What it's for

Newbound works fully offline and without AI. Nothing in Newbound needs the Agent. If you want an assistant, you add it.

With the Agent you can ask questions about your device and your apps, have it read code and settings, and have it make changes for you: edit a page, write a command, file a note in its memory. Each action it takes appears in the chat, so you can see what it read and what it changed. In the chat, a command that can change something waits until you type its name, except with the Claude Code provider. Some background features work without asking; the table under "What the agent can do without asking" lists them.

You choose the model that answers. It can run on your own computer (Ollama or a vLLM server), on another of your Newbound devices, or at a cloud company (Anthropic, OpenAI, Google Gemini). With a local model, your chats stay on your devices. With a cloud model, the chat and what the agent reads go to that company. The "Your data" section below lists exactly what.

## Before you start

- The Agent isn't part of a standard Newbound install. It lives in its own repository, [mraiser/newbound-agent](https://github.com/mraiser/newbound-agent). Clone it next to your Newbound folder and run its `tools/setup.sh`. The script builds the Agent and adds it to the apps list. It's a POSIX shell script and uses symbolic links.
- You need to be signed in as an admin. Every Agent command is admin only.
- You need a model. Choose one of these:
  - **A local model, no cloud.** Install [Ollama](https://ollama.com) on this computer and download a model that supports tool calls. Or run your own vLLM server.
  - **A cloud model.** An account and API key at Anthropic, OpenAI or Google Gemini. These cost money per use.
  - **Claude Code.** The Claude Code command-line tool, installed and signed in on this computer.
- A new install has no model set. The first message fails until you choose one in **Mind**.

## How to use it

Open **Agent** from the Applications page, or go to `/agent/index.html`. The tabs along the top are **Chat**, **Memory**, **Prompts**, **Mind** and **Plan**.

### Choose a model

1. Open **Mind**, then **Conversation**.
2. Choose a **Chat provider**.
3. Fill in the fields that appear for it. A required field left empty shows "Fill in … before using this provider."
4. Press **Review changes**. The list shows each change and when it takes effect.
5. Press the **Apply** button (it shows the number of changes, for example **Apply 2 changes**). Model settings apply to the next message, with no restart.

The status at the top of **Conversation** shows the provider you set and whether it has answered: "not tried yet" until a chat reply comes back, then "answered at" and the time. If the last chat message failed, it says "last reply failed at" with the time and the error. Changing the provider or its settings starts again at "not tried yet".

The same provider also answers the agent's background work: the archivist, automatic commit messages, background thinking and the plan worker.

### Use a local model only

1. Install Ollama on this computer and download a model that supports tool calls, for example `ollama pull qwen3:32b`. The agent sends its tools with every message.
2. In **Mind** → **Conversation**, choose **Ollama**.
3. Type the model name in **Model**. Leave **Server address** empty to use `http://127.0.0.1:11434/api/chat`.
4. Press **Review changes**, then **Apply**.

Now the chat, its tools and all background work use that model. Nothing goes to a cloud service. A **vLLM server** on your own network works the same way: fill in **Server address** and **Model name**.

**Trained local model** is something else. It answers from a model the Agent trained itself on this device (see **Local learning**). It gives plain text answers only and can't use tools, and it refuses until you release a trained version to chat.

### Add an API key

API keys can't be typed in the app. They live in one file on this device.

1. Open `runtime/agent/botd.properties` in the Newbound folder.
2. Add a line for your provider: `ANTHROPIC_KEY=…`, `OPENAI_KEY=…` or `GEMINI_KEY=…`. (`…_API_KEY` works too.)
3. Restart Newbound.

The key is stored as plain text in that file. Keep the Newbound folder private to your own account.

### Chat with the agent

1. Open **Chat**.
2. Type in the box and press Enter or **Send**. Shift+Enter adds a new line. **Send** is faded while there's nothing to send.
3. While it works, the thread shows "thinking…", then "agent is using tools…". Each command it runs appears as a cell with its arguments and result.

The time of each message shows under it. Point at a message to show **Copy**. Each code block has its own **copy** button.

### Allow or refuse a command

Commands that only read run at once: their names start with words like `read`, `list`, `get`, `search` or `describe`. Every other command stops and asks first. This works the same with every provider except **Claude Code (CLI)**: there Claude Code's own permission setting decides, and Newbound doesn't ask (see "What the agent can do without asking").

1. A bar above the message box names the command and asks you to type its name.
2. Type that name exactly and press Enter to allow it. Press **cancel** or Esc to refuse.

If you refuse, the agent is told you declined and continues without it. After you allow a command once, later calls to a command with the same name only ask "run `name` again?" with a **run it** button. That lasts until you reload the page.

### Attach files

Press 📎 in the message box, drag files onto the chat, or paste an image into the box. Each file can be up to 20 MB. Each file shows in the box with its name and size, and its ✕ removes it before you send.

Attached files are saved on this device. Text files up to 32 KB are also copied into your message. Images are sent to the model if the provider reads images.

### Manage your sessions

Each conversation is a session, saved on this device for your user. The list on the left shows them: pinned sessions first, then your groups, then the rest by date (today, yesterday, this week, older).

- **New session** at the top right starts a fresh one. The old one stays in the list.
- Click a session to open it. The bar above the chat shows its title, when it started and how many turns it has.
- Point at a session and press ⋯ to **Rename** it, **Pin to top** (or **Unpin**), **Move to group**, **Download as Markdown** or **Delete** it.
- **Delete** removes the session from the list at once. **Undo** brings it back for about 6 seconds.
- **Search sessions** at the top, or the `/` key, finds sessions by title and message text. Each result shows the words that matched.

After the first reply, the agent names the session in a few words. A name you give it with **Rename** always wins. If no model answers, the name is the start of your first message.

### Group your sessions

- Point at a session, press ⋯, then **Move to group**. Pick a group, or **New group…** and type a name. You can also drag a session onto a group.
- Click a group to fold or unfold it.
- **+** on a group starts a new session in that group.
- ⋯ on a group renames it. **Ungroup** puts its sessions back in the date list and never deletes a session.

A session is in one group at most. A pinned session shows under **Pinned**, not in its group. The order of your groups and which ones are folded are saved in this browser.

### Let the agent show you a page

The agent can open Newbound controls (pages and parts of pages) in a side panel, the scratchpad, to build or test them while you watch.

1. The first time it wants the scratchpad in a session, it asks you to type `pad`.
2. Type `pad` and press Enter. For the rest of that session it can mount controls, run JavaScript in this page and take screenshots of what it mounted, without asking again.

**Pad**, on the right of the bar above the chat, shows or hides the panel. A reload or a session switch clears it, and the thread offers **↻ re-mount** for each control.

### Review what the agent remembers

The **Memory** tab shows the agent's long-term memory. Each library control that has a memory is a domain, grouped by library, with its number of entries.

1. Click a domain to see its entries. An entry whose source has changed since it was learned shows "stale? referent changed".
2. Press **✓ reviewed** on an entry the archivist added, **edit** to change it, or ✕ and then **really forget?** to delete it.
3. To add an entry yourself, open a domain, fill in the claim (and optionally detail, tags and confidence), and press **remember**.
4. To create a new domain, type a name in lowercase letters and dashes and press **+ kb domain**.

Every change here is saved as a journaled edit, so its history is kept.

The archivist fills this memory for you. After each chat message, the question and reply wait in a queue. Every 30 minutes, the archivist asks the model what is worth keeping and files it, tagged `unreviewed`. ⚙ at the top right shows how many turns are queued, and **Sweep now** runs the archivist at once.

### Edit the prompts

The **Prompts** tab holds the three texts the model receives as instructions:

- the core: what the agent knows about Newbound
- the addendum: your own extra instructions for every chat
- the archivist's prompt: what it keeps and how carefully

Edit one and press its save button. The change applies to the next message.

### Turn background work on or off

Open **Mind** → **Background activity**. These switches apply at once:

- **Observe background events**: sensors watch for changes to the store, your git repositories and the system.
- **Think in the background**: the agent weighs those events and maintains its memory by itself.
- **Work on accepted plan items by itself**: see "Work through a plan" below.

**Self-initiated activity** sets how many memory tasks per hour the background thinking may do. Background work makes model calls, so with a cloud model it costs money.

Under **automatic commits**, a switch per git repository lets the agent commit and push changes in that repository, with commit messages written by the model. **Commit now** runs it at once.

### Work through a plan

The **Plan** tab is a board of work items in columns: proposed, accepted, in-progress, blocked, completed, done and abandoned.

1. Type an item and optional detail at the bottom and press **+ proposed**.
2. Drag the card to accepted when you want the agent to work on it.
3. Turn on the autonomy switch at the top (or the switch in **Mind**). The plan worker takes accepted and in-progress items one at a time.
4. Click a card to see its detail and notes, and to add a note with **+ note**. An in-progress item reads new notes on its next step.
5. When the agent finishes an item, it moves it to completed. You check the result and drag it to done.

An item the agent can't finish without you goes to blocked. Answer in a note and drag it back to accepted. The activity panel shows the current run, with **pause**, **stop** and **resume**.

**The plan worker doesn't ask before each command.** See the table under "What the agent can do without asking".

### Use the agent in the Development app

The Agent brings three plugins for the Development app. To turn one on, open Development, press **Plugins**, then **Add registration**, choose it under **Plugin**, and press **Save registration**. It appears on the next page load.

- `agent-askrow`: an ask row in the Development app's session drawer. It sends the code you have open, with a checkbox per item under **context**, and uses the same confirmations as chat. **tools ▸** shows which tools are attached.
- `agent-describebtn`: a **generate ▸** button in the command editor that drafts a command's description.
- `agent-memorypane`: a memory tab in the control editor.

## What the agent can do without asking

| Where | Runs without asking | Asks first |
|---|---|---|
| **Chat** and the Development ask row | Commands whose names start with `list`, `read`, `get`, `search`, `describe`, `check`, `info` and similar | Every other command: you type its name |
| **Chat** scratchpad | After you type `pad`: mounting controls and running JavaScript in your page | The first scratchpad use in each session |
| **Plan** worker (autonomy on) | Any command, including code changes | Nothing. You choose what it works on by moving cards to accepted |
| **Think in the background** | Memory upkeep, which can change memory entries | Nothing |
| Archivist | Filing new memory entries, tagged `unreviewed` | Nothing |
| **automatic commits** (per repository) | Committing and pushing that repository | Nothing, once you turn the repository on |
| **Claude Code (CLI)** provider | The Claude Code tools named in **Allowed tools** (none by default). With **MCP servers** set, every command those servers offer | Nothing in Newbound. Claude Code's own permission mode applies |

Two more things to know:

- The read-only tools include reading any file the Newbound process can read, such as `runtime/agent/botd.properties`. What a tool reads goes to the model.
- `AUTO_APPROVE_TOOLS=on` in `botd.properties` turns off every confirmation in chat and in the Development ask row, after a restart.

## Features

Setup and providers

- `AGENT-01` Newbound runs and every other app works without the Agent installed.
- `AGENT-02` **Chat provider** offers **Claude Code (CLI)**, **Anthropic API**, **OpenAI (or compatible)**, **Gemini**, **vLLM server**, **Ollama**, **Trained local model**, **Another Newbound peer** and **Custom command**.
- `AGENT-03` With **Ollama** or **vLLM server** on your own machine, chat and tools work with no cloud service.
- `AGENT-04` API keys are read only from `runtime/agent/botd.properties`. **Mind** shows them masked and refuses to change them.
- `AGENT-05` **Mind** keeps changes in a draft. **Review changes** lists each one with when it takes effect, **Apply** saves them, and **Discard** drops them.
- `AGENT-51` **Show details** at the top shows, in **Mind**, the name each setting has in `botd.properties`.
- `AGENT-06` A provider with an empty required field shows "Fill in … before using this provider." and can't be applied.
- `AGENT-07` **Another Newbound peer** sends the conversation to that peer, which answers with its own provider.
- `AGENT-08` **Trained local model** answers in plain text, without tools.
- `AGENT-52` **Mind** → **Conversation** shows "answered at" (green) only after a chat reply from the provider and settings set now. Before that it shows "not tried yet", and after a failed chat message "last reply failed at" (red) with the error.

Chat

- `AGENT-09` Enter or **Send** sends; Shift+Enter adds a line. **Send** is faded while the box is empty.
- `AGENT-10` Each command the agent runs appears as a cell with its arguments and result.
- `AGENT-11` Commands whose names start with a read word such as `read`, `list`, `get` or `search` run without asking.
- `AGENT-12` Every other command waits until you type its name and press Enter. **cancel** or Esc refuses it.
- `AGENT-13` After you allow a command, later calls with the same name ask only "run `name` again?" with **run it**, until the page reloads.
- `AGENT-14` A refused command is reported to the agent as declined, and the agent continues.
- `AGENT-15` A message may use up to 10 rounds of tool calls by default. When they run out, the agent sums up what it did.
- `AGENT-16` 📎, drag and drop, or paste attaches files of up to 20 MB each.
- `AGENT-17` Text files up to 32 KB are copied into the message, and images go to providers that read images.
- `AGENT-18` When the Agent page is hidden (another tab, window or app), Newbound alerts you with **Agent needs your OK** for a confirmation and **Agent replied** for a reply that took 30 seconds or more.
- `AGENT-19` If a save fails, a banner says "Not saved: …" with **Retry**, or **Sign in again** if you were signed out.

Sessions

- `AGENT-20` Sessions are saved per user, and the most recent one opens when you load the page.
- `AGENT-21` **New session** starts a fresh session and keeps the old one.
- `AGENT-22` ⋯ → **Rename** renames a session, and **Download as Markdown** downloads it.
- `AGENT-23` **Search sessions** (or `/`) finds sessions by title and message text and shows the matching words.
- `AGENT-24` ⋯ → **Delete** removes a session from the list at once, with **Undo** for about 6 seconds.
- `AGENT-46` **Pin to top** keeps a session under **Pinned** until **Unpin**.
- `AGENT-47` **Move to group**, **New group…** or dragging a session onto a group puts it in that group. A session is in one group at most.
- `AGENT-48` Clicking a group folds or unfolds it, and this browser remembers it. **+** on a group starts a new session in that group.
- `AGENT-49` A group's ⋯ renames it, or **Ungroup** returns its sessions to the date list without deleting any.
- `AGENT-50` After the first reply the agent names the session in a few words. A rename always wins; with no model, the name is the start of the first message.

Scratchpad

- `AGENT-25` The first scratchpad use in a session waits until you type `pad`. After that, the agent mounts controls, runs scripts on them and takes screenshots without asking.
- `AGENT-26` **Pad** shows or hides the scratchpad. After a reload, the thread offers **↻ re-mount**.

Memory and prompts

- `AGENT-27` **Memory** lists every control that has a memory, grouped by library, with its entry count.
- `AGENT-28` An entry whose source changed since it was learned shows "stale? referent changed".
- `AGENT-29` **✓ reviewed**, **edit** and ✕ with **really forget?** change an entry, each as a journaled edit.
- `AGENT-30` **remember** adds an entry to the open domain, and **+ kb domain** creates a domain.
- `AGENT-31` The archivist reviews queued chat turns every 30 minutes and files what it keeps, tagged `unreviewed`. **Sweep now** (under ⚙) runs it at once.
- `AGENT-32` **Prompts** edits the core, the addendum and the archivist's prompt. A save applies to the next message.

Background work

- `AGENT-33` **Observe background events** and **Think in the background** start or stop at once. Both are off after Newbound starts.
- `AGENT-34` **Self-initiated activity** sets the memory tasks per hour, 4 by default.
- `AGENT-35` **automatic commits** lets the agent commit and push a repository with model-written messages. It refuses on `main`, `master` or a detached HEAD.
- `AGENT-36` **Local learning** has **Start / repair service**, **Load newest checkpoint** and **Release GPU** for the model the Agent trains on this device.
- `AGENT-37` **Local personality** edits example exchanges for the local model. Every fifth row is held out for the check.

Plan

- `AGENT-38` **+ proposed** adds an item, and dragging a card changes its column.
- `AGENT-39` With autonomy on, the plan worker works on accepted and in-progress items, one at a time, and stays on after a restart.
- `AGENT-40` After 20 steps on one item, the item waits for you.
- `AGENT-41` The agent moves a finished item to completed. Only a person moves it to done.
- `AGENT-42` **+ note** adds a note that an in-progress item reads on its next step.
- `AGENT-43` **pause** and **stop** take effect at the next model or tool step, and **resume** continues with optional guidance.

Development app

- `AGENT-44` The `agent-askrow` plugin adds an ask row to the Development app's session drawer, with **context** checkboxes and **tools ▸**. Confirmations reset with each question.
- `AGENT-45` The `agent-describebtn` plugin adds **generate ▸**, which drafts a command's description.

## Your data

Everything the Agent saves stays on this device:

- Settings and API keys: `runtime/agent/botd.properties`, as plain text.
- Chat sessions: records in the `runtime` library, readable only by admins. The Agent lists and opens a session only for the user who owns it. Each chat turn is also kept in the message store, `runtime/agent/msg/`.
- Attached files: `runtime/agent/uploads/`.
- Memory: the `kb` library, plus `runtime/agent/memory-overlay/`. The plan board is part of it.
- An unsaved chat: a copy in your browser until it's saved.

What leaves the device depends on the provider you choose:

| Provider | Where your chats go |
|---|---|
| **Ollama**, **vLLM server** | The address you set. Normally this computer or your own network |
| **Trained local model** | A service on this computer (`127.0.0.1`) |
| **Another Newbound peer** | That peer, over the peer connection. It then uses its own provider |
| **Anthropic API**, **OpenAI**, **Gemini** | That company's servers |
| **Claude Code (CLI)** | Anthropic, through the Claude Code tool |
| **Custom command** | Wherever that command sends it |

In chat, each model call carries the whole conversation so far: the instructions from **Prompts**, up to 12 memory entries that match your question, the list of memory domains, your messages, attached text and images, and every tool result in the conversation (each cut at 4,000 characters). Background work sends its own material to the same provider: the archivist sends queued chat turns and existing memory, automatic commits send the diff of the changed files, background thinking sends events it is unsure about, and the plan worker sends the item and its tool results. Automatic commits also push to the repository's remote.

**What costs money.** Cloud providers charge per use, for chat and for background work alike. **Claude Code (CLI)** uses your Claude subscription, not API credits, unless you allow an API key with `CLAUDE_CODE_ALLOW_API_KEY=on`. Local models cost nothing per use. The app doesn't show what a message costs.

## What it doesn't do yet

- No model is set when you install it, so the first message fails until you choose one.
- In chat, allowing a command once lets every later command with the same final name run after one click, until a reload. `app.app.write` and `dev.git.write` share the name `write`.
- The read-only tools can read any file the Newbound process can read, and the result goes to the model.
- The plan worker and the Claude Code provider run commands without asking.
- Once you type `pad`, scripts the agent runs in the scratchpad act with your sign-in. They can call any command without the typed confirmation.
- Removing a session only removes it from the list. Its record, its copy in the message store and its uploads stay on disk, and there's no button to delete them.
- The chat's instructions still name `dev-code-remember`, which no longer exists. Asking the agent to remember something may fail once, or ask you to confirm `remember`.
- `…_HEADERS` settings aren't treated as secret, so headers that carry a key show in plain text under **Advanced**.
- **Self-initiated activity** returns to 4 when Newbound restarts.
- The setup script has no Windows-specific steps.

## If something goes wrong

| What you see | What to do |
|---|---|
| "LLM arm VLLM needs VLLM_URL …" | No model is chosen yet. Choose one in **Mind** → **Conversation**. |
| "LLM arm ANTHROPIC needs ANTHROPIC_KEY …" (or another provider) | Add the key to `runtime/agent/botd.properties` and restart Newbound. |
| "the agent app is not configured …" | `agent` is missing from `apps=` in `config.properties`. Run `tools/setup.sh` again, or add it and restart. |
| "claude_code: could not run `claude` …" | Install Claude Code, or set **CLI path** under **Claude Code options**. |
| "LOCAL arm: model service unreachable …" | Press **Start / repair service** in **Mind** → **Local learning**, or choose another provider. |
| "(stopped: the agent used its whole tool budget without a final answer)" | Ask it to continue, or raise `TOOL_BUDGET` in `botd.properties` and restart. |
| "Not saved: you've been signed out." | Press **Sign in again** and sign in, then return to the chat. Until then, the chat is kept in your browser. |
| The agent asks to run something you didn't expect | Press **cancel**. It continues without it. |
| A plan item is in blocked | Read the card, answer in a note, and drag it back to accepted. |
