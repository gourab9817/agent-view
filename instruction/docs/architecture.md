# Architecture

**Implementation status, 30 December 2026.** See [checkout review](operations.md#checkout-review) for current behavior and [handoff](handoff.md) for live acceptance. The shared matcher, hook transport, service intake, delivery worker and migrations 00011–00013 implement approval and delivery. Automatic reuse of native CLI permissions remains disabled.

Agent Control Board is a Rust service with a tiny Rust hook program, one PostgreSQL container and one browser page, all on your Mac. Claude Code and Codex report to it through hooks. It never contacts a company service.

Read `prd.md` for what the product must do (F and N numbers). This file says how.

## 1. The parts

```mermaid
flowchart LR
    subgraph T["Your terminals (Ghostty, Terminal)"]
        CC["Claude Code sessions"]
        CX["Codex sessions"]
    end
    H["acb-hook<br/>starts and exits on every event"]
    subgraph S["acb serve (one background program)"]
        IN["Intake"] --> AD["Adapters<br/>claude_code, codex"] --> ST["State engine"]
        BR["Answer broker"]
        CK["Checkout gate"]
        CO["Context collector"]
        RE["Session checker"]
        TE["Terminal control"]
        NO["Notifier"]
        SL["Sleep watcher"]
        AP["API and live stream"]
    end
    DB[("PostgreSQL 18<br/>Rancher Desktop")]
    UI["Board page<br/>127.0.0.1:7420"]
    SP["spool folder"]
    CC --> H
    CX --> H
    H -- "Unix socket" --> IN
    H -. "service is down" .-> SP
    SP -. "loaded later" .-> IN
    ST --> DB
    BR --> DB
    CK --> DB
    CO --> DB
    AP --> DB
    UI <--> AP
    TE -- "AppleScript" --> T
    TE -- "Claude Code message channel" --> CC
```

There are two programs. `acb-hook` is separate and very small because it starts on every agent action. Everything else is `acb`, run in different ways:

| Command | Who runs it | What it does |
| --- | --- | --- |
| `acb-hook <brand>` | Claude Code or Codex, on every event | Reads the event, passes it on, prints a decision only when one is needed |
| `acb serve` | macOS, at login (launchd) | The service: everything in the `S` box above, plus the page itself |
| `acb setup`, `up`, `down`, `doctor`, `undo`, `open` | You | Install, start, stop, check, undo and open the board |
| `acb task`, `result`, `message`, `context`, `status`, `stop` | Agents (R2) | Shared record, queue, context and stop reasons, as short JSON |

### Modules inside `acb serve`

| Module | Folder | Job | Must not do |
| --- | --- | --- | --- |
| Intake | `crates/acb/src/intake` | Receive events, save them, load the spool | Know anything about a brand |
| Adapters | `crates/adapters/src/claude_code`, `codex` | Turn a brand's event into our common event | Touch the database |
| State engine | `crates/acb/src/state` | Decide what each agent is doing from common events | Guess: no evidence means `unknown` |
| Answer broker | `crates/acb/src/broker` | Hold a permission request until you answer or time runs out | Allow anything by default |
| Checkout gate | `crates/acb/src/checkout` | Recognise outside actions, hold drafts, match approvals, track publishing | Release anything without an approved fingerprint |
| Context collector | `crates/acb/src/context` | Copy transcript lines, mask secrets, save versions | Call a model |
| Session checker | `crates/acb/src/reconcile` | Check that sessions are alive, find background sessions, notice sleep | Change a state without evidence |
| Session control | `crates/acb/src/control` | Bring a terminal forward; deliver a go-ahead or prompt | Send anything while a question is open, or without exactly one match |
| Notifier | `crates/acb/src/notify` | macOS notifications, quiet hours | Show private text by default |
| Work engine (R2) | `crates/acb/src/work` | Tasks, hand-off rules, limits, conflicts | Grant permissions |
| API | `crates/acb/src/api` | Page, JSON API, live stream, login | Offer Allow or Approve on the agents' socket |
| Part keeper | `crates/acb/src/parts` | Run every module above on its own, restart it, count its failures | Let one failure stop another module |
| Store | `crates/store` | All SQL, checked against the real schema when the program is built | Hold business rules |

Modules talk through traits in `crates/core`. Only `crates/store` uses the database library.

### One broken part never stops the rest

The part keeper runs each module as its own task. If one fails or crashes, the keeper logs the error, waits 1, 2, 4 and then at most 30 seconds, and starts it again. The other modules never notice. After three failures in a row the board shows the part by name, for example "Context collector is failing: disk full", and `acb doctor` prints the same line. The list of failing parts lives in memory and in `~/agent-db/run/health.json`, so it works while the database is down.

## 2. How an event becomes a card

1. An agent does something. Its hook starts `acb-hook claude_code` and writes JSON to its input.
2. The hook adds the terminal, a new event key and, in Claude Code, the address of the session's message channel. It checks a local copy of the checkout list.
3. It sends the event over the Unix socket `~/agent-db/run/acb.sock`. If that fails, it appends the event to `~/agent-db/spool/`.
4. The service asks macOS which process is calling and follows its parents up to the agent. An event whose session does not match that process is refused and logged, so one agent cannot report for another.
5. The adapter turns it into a common event. The state engine works out the new state.
6. `record_event` saves the event and updates the agent in one transaction. A repeated key is ignored.
7. The API sends a small "agent A41 changed" message to the open page, which updates that card.

The service saves before it replies. If the database has not answered within 40 ms, the event goes to the spool and the reply goes out anyway, so agents never wait for the database.

### Common events and states

| Common event | Claude Code hook | Codex hook | Agent becomes |
| --- | --- | --- | --- |
| `session.started` | SessionStart | SessionStart | `queued` until the first prompt |
| `prompt.sent` | UserPromptSubmit | UserPromptSubmit | `working` |
| `tool.started` | PreToolUse | PreToolUse | `working`, with the current action |
| `tool.finished`, `tool.failed` | PostToolUse, PostToolUseFailure | PostToolUse | `working` |
| `permission.asked` | PermissionRequest | PermissionRequest | `waiting`, plus an open request |
| `agent.started` | SubagentStart | SubagentStart | New agent under its parent, `working` |
| `agent.finished` | SubagentStop | SubagentStop | `finished`, final message saved |
| `turn.ended` | Stop | Stop | `finished`; `waiting` if the final message asks you for something (see below); `working` if background work is still running |
| `needs.input` | Notification (`idle_prompt`, `agent_needs_input`) | none | `idle` |
| `context.compacting` | PreCompact | PreCompact | No change; a context version is saved |
| `context.compacted` | PostCompact | PostCompact | No change; the summary line is noted |
| `turn.interrupted` | Interrupt | Interrupt | `stopped` |
| `session.ended` | SessionEnd | SessionEnd | `finished` stays; anything else becomes `disconnected` |
| `process.gone` | Session checker | Session checker | `disconnected` |

### Questions in plain text

Agents often stop with "Paused for your review" and send no question signal. So when a turn ends, the state engine scores the last message. No model is used.

| Sign in the last 600 characters | Points |
| --- | --- |
| The last sentence ends with `?` | 3 |
| Any other `?` | 1 |
| A phrase that hands over to you: "for your review", "let me know", "should I", "want me to", "which option", "your call", "waiting for you", "before I", "please confirm" | 2 each |
| A numbered or lettered list of choices | 2 |

Three points or more opens a request with `source = text`. The card says **"Looks like a question"** and shows the sentence. It closes when you send the next prompt, or when you click **Not a question**. The phrases are in `config/question-phrases.toml`, so you can add your agents' habits. Text inside code blocks is ignored.

### Finished, not seen yet

An agent that finished, failed or stopped shows a **New** mark until you open its card (`agents.seen_at`). Opening it does not accept it: only you, or a rule you wrote, moves work to Done.

The board column is not stored. The `board` view in the database works it out from the state, the open requests and the held drafts.

## 3. Answering a permission request

```mermaid
sequenceDiagram
    participant A as Agent
    participant H as acb-hook
    participant S as acb serve
    participant Y as You (board)
    A->>H: PermissionRequest
    H->>S: event, waits for a decision
    S->>S: save request, card moves to Waiting for response
    S-->>Y: live update and notification
    alt you answer on the board
        Y->>S: Allow or Deny
        S->>H: decision
        H->>A: allow or deny
    else no answer after 9 minutes, or the board is down
        H->>A: no decision
        A->>A: shows its normal terminal prompt
    else you answer in the terminal first
        A->>S: next event shows the tool ran or was refused
        S->>S: close the request as answered in the terminal
    end
```

- The hook waits at most 540 seconds. Both agents cancel a hook at 600, so ours always ends first and by its own choice.
- No decision is the safe reply. It hands the question back to the terminal.
- A standing rule (R2) answers at once and is logged as `rule`.
- Test T1 checks whether the terminal prompt stays usable while the hook waits. If it does not, set `answers.hold_seconds` to 0 and the card offers **Open terminal** instead of Allow.

## 4. Checkout

```mermaid
sequenceDiagram
    participant A as Agent
    participant H as acb-hook
    participant S as acb serve
    participant Y as You (board)
    A->>H: PreToolUse: post a Jira comment
    H->>H: matches the checkout list
    H->>S: hold this draft
    S-->>Y: card moves to Waiting for checkout
    alt approved within 9 minutes
        Y->>S: Approve (exact fingerprint)
        S->>H: let it through
        H->>A: no objection, the agent posts it
    else later, or never
        H->>A: deny: "Held as draft D12. Stop and wait."
        Y->>S: Approve, hours or days later
        S->>A: one short go-ahead prompt in its terminal
        A->>H: PreToolUse: same comment again
        H->>S: fingerprint matches the approved draft
        S->>H: let it through once
    end
    A->>S: PostToolUse with the result
    S->>S: published, failed, or unknown
```

### Commits and pushes

Every commit, push and pull request merge waits for checkout, like a comment does. The card shows the full command, the folder and branch, and the changed files.

- The fingerprint also covers the **code**: the current commit plus a hash of every uncommitted change in the folder. If any file changes after you approve, the draft waits again.
- One command that commits and pushes, such as `git commit -am "..." && git push`, is one draft and names both actions.
- An approved call still observes the CLI’s native permission checks.
- Two agents editing the same folder cancel each other's approvals. Give each its own worktree.
- To let one trusted agent commit without waiting, write a checkout rule for that agent and `git.commit` (F57).

### Delivering a go-ahead

When you approve a draft after the hook has gone, the agent needs one short prompt. The session control module tries these in order and records which one worked in `drafts.go_ahead_via`:

1. **Claude Code's message channel.** Every session has its own socket. It works for background sessions and needs no typing.
2. **Typing** into the one matching Ghostty pane or Terminal tab. This is the normal way for Codex.
3. **Copy.** The card shows the text and the resume command.

The message only says that draft D12 may be tried again. It carries no permission: the gate compares the fingerprint when the agent tries. Claude Code tells its agent that such a message comes from another session and never counts as your consent, so an agent might refuse to act on it. Test T10 checks this, and the fallback is typing.

Before sending anything, by any route, the module checks that the session has **no open question**, because a typed line and Enter could answer it by accident. It then removes control characters and escape codes from the text. If a question is open, the go-ahead waits until it closes.

The most important rule: **a hook that times out lets the action run in Codex.** Its documentation says a PreToolUse error or timeout can let the tool continue. So the gate must always say deny before the time limit, never fall silent.

| Situation | What the hook does |
| --- | --- |
| Action is not on the list | Nothing. Writing code and running tests is never held |
| Action is on the list, service running | With a connected page wait 90 seconds by default, up to 530. Deny a timeout. An exact exemption can release a single eligible call |
| Action is on the list, service or database down | Deny at once. The hook keeps its own copy of the list, so this works alone |
| Approved draft, same fingerprint | Let it through once, and record a publication as `started` |
| Approved draft, anything changed | New draft, held again |
| Tool reports success, failure or nothing | A correlated success records published. Failure or two minutes without a receipt requires manual verification. Only confirmed failure permits another attempt |

A fingerprint is a SHA-256 of the action, the destination, the text and, for git actions, the code. The database refuses to publish a draft whose fingerprint was not approved, and refuses a second live publication for the same draft.

The gate cannot see inside scripts or protect unreported actions. The Protection panel combines per-card checkout_evidence with current managed hook checks. The original action_protection table is reserved for future independent verification.

## 5. Context versions

- The collector follows each transcript file named by the hooks, and stores new lines once in `transcript_entries`.
- It remembers how far it read in `agents.transcript_offset`, so a restart continues from the same place.
- Before a compaction, the PreCompact hook waits up to 5 seconds while the collector reads to the end and calls `save_context_version`.
- If it runs out of time, the version is saved with `complete = false`.
- Lines are masked before saving: known key formats, `password=` style pairs, private keys and authorization headers.
- Images and single lines over 1 MB are replaced by a short note, and the version is marked incomplete.

Codex says its transcript layout may change. The collector stores raw lines and reads only a few fields, and an unreadable line is stored as kind `unknown`.

## 6. Agents working together (R2)

1. An agent, you or a hand-off rule creates tasks. `task_dependencies` says what waits for what.
2. A free agent runs `acb task claim --role qa`. The database gives it one task that no one else has.
3. It works, then runs `acb result add` with a short summary, the code version, files and tests.
4. When every `code` task on the ticket is done, the hand-off rule creates one `qa` task. Its `handoff_key` makes sure that happens once.
5. If the code changes, `record_code_version` marks older results out of date and the criterion reopens.

**Tasks say what they need and what they leave.** `tasks.needs` and `tasks.produces` hold words from one short list: `summary`, `files`, `tests`, `code_version`, `verdict`. A task is not handed out while something it needs is missing, and `finish_task` refuses to close it while it still owes something. The refusal names what is missing. `task_status` shows both lists on the board.

**An agent that stops says why.** `acb task park` asks for three answers: why it stopped, what it needs from you, and what it already tried. The database refuses an empty one. The task waits for you, the card moves to Waiting for response with those three lines, and no other agent takes it until you resume it.

**Sleep does not cost an agent its task.** See section 7a.

How the service knows which agent is calling: it asks macOS for the process number behind the socket, and follows its parents up to a known session. For a subagent, the task number it holds identifies it.

A chain has limits on steps, retries, agents and time. The emergency stop marks the chain as stopped, so no task can be claimed, and the hook refuses the next tool call of every agent in it.

## 7. Reaching a session

A session is either in a terminal window or in the background (Claude Code's Agent View, `claude --bg`). A background session has no window.

| | Terminal session | Background session |
| --- | --- | --- |
| How it is found | Its hooks | Its hooks, plus `claude agents --json` every 10 seconds |
| **Open** button | Brings the exact window forward | Opens a new window with `claude attach <id>` |
| Go-ahead | Message channel, then typing, then copy | Message channel, then copy |
| Process gone | Stalled | Not stalled when Claude Code lists it as finished or idle: it stops idle ones by itself and restarts them on demand |

`claude agents --json` is the documented way to read this list. Its state files are not, so we never open them. Codex has no such list, so only terminal sessions are covered there.

### In a terminal

| Need | Ghostty | Apple Terminal |
| --- | --- | --- |
| Find the exact place | Match the terminal device (`tty`) through its script interface, version 1.4 or newer | Match the tab's `tty` property |
| Bring it forward | Focus that terminal | Select the tab and activate the window |
| Type a go-ahead or prompt | Send text to that terminal | `do script` in that tab |

If there is not exactly one match, nothing is typed and the card offers the resume command to copy: `claude --resume <id>` or `codex resume <id>`. macOS asks once for permission to control each app. Sign `acb` and `acb-hook` with the same local certificate on every build, or macOS will ask again after each one.

## 7a. Sleep

Two macOS clocks tell sleep apart from work: one counts time asleep and one does not. Every second the sleep watcher compares them. A difference of more than 10 seconds means the Mac slept. Then, in this order:

1. All task claims are paused.
2. `record_sleep` moves every task hold and every run limit by the time asleep.
3. The session checker checks every session again.
4. Claims open.

Without step 2, every task held before the lid closed would be free to take the moment the Mac wakes. A sleep reported twice is counted once. Waiting hooks use the clock that counts sleep, so a checkout hook that wakes past its limit denies at once.

## 8. Storage

| Where | What |
| --- | --- |
| `~/agent-db/postgres/` | Live database files (or a Rancher Desktop volume, see decision 3) |
| `~/agent-db/spool/` | Events waiting to be loaded, one file per process |
| `~/agent-db/backups/` | Daily `pg_dump`, newest 14 kept |
| `~/agent-db/hook-backups/` | Your Claude Code and Codex settings from before each change |
| `~/agent-db/run/` | Socket, process number, `checkout.json` (ready-to-use checkout list), `health.json` |
| `~/agent-db/logs/` | Service log, 5 files of 10 MB |
| `~/agent-db/compose.yaml`, `.env` | Container settings and database password (`0600`) |

The folder comes from `ACB_HOME`. A second copy with another `ACB_HOME`, port and hooks is fully separate, which is how work and personal use can be split later without changing the design.

Tables, rules and test results are in `database.md`.

## 9. Security

| Threat | Defence |
| --- | --- |
| A web page calls the board | Listens on `127.0.0.1` only; checks `Host` and `Origin`; login cookie is `HttpOnly` and `SameSite=Strict`; every change needs a second token header |
| An agent approves its own request | The agents' socket has no approve route. `acb open` refuses any process that descends from an agent session |
| An agent reports events for another agent | The service takes the caller from macOS (`LOCAL_PEERPID`), never from the hook's own words |
| Text sent into a session carries hidden keys | Control characters and escape codes are removed; nothing is sent while a question is open |
| A message channel token leaks | Kept in memory only, never in the database, the log or a backup |
| An agent damages the database | It never gets the password. `.env` is `0600`, and reading it is on the deny list in the hook |
| Another user of the Mac | Socket and folder are `0700` and `0600` |
| Secrets in transcripts | Masked before saving; disk encryption expected; notifications hide text |
| Agent text shown on the page | Always rendered as text, never as HTML; strict content policy with no outside sources |
| A message pretends to be your approval | Messages and approvals are different tables, and only the login session can approve |

The honest limit: any program running as you, including an agent with free shell access, could attack files you own. These defences stop mistakes and simple misuse, not a determined attacker inside your account.

**No outside connections (N6).** The service has no HTTP client for other hosts. A test fails the build if any package outside the allowed list opens a network connection.

## 10. Failure behaviour

| Failure | Result |
| --- | --- |
| Service stopped | Hooks finish in milliseconds and write to the spool; permission requests go to the terminal; checkout actions are denied |
| Database stopped | Same as above, and the page shows a banner |
| `acb-hook` missing | Agents continue. Checkout is not protected, and that includes commits and pushes, so `acb doctor` and a banner say so at once |
| Mac wakes from sleep | Task holds and run limits move by the time asleep, then every session is rechecked before its state is shown |
| One module keeps failing | The others continue; after three failures the board names it |
| Service killed while you were answering | The hook loses its connection and returns no decision, or denies a checkout |
| Brand changes its hook format | The adapter rejects the event, stores it raw, and marks the ability `untested` so its buttons disappear |

The full list and its tests are in `testing.md`.

## 11. Targets and where they are met

| Target | Design choice | Checked so far |
| --- | --- | --- |
| Hook adds 50 ms or less (N1) | A tiny Rust program and a local socket | 2.1 ms (95% of 600 runs, Linux test machine, without a JSON library) |
| Shown within 2 seconds (N1) | Live stream, no polling | To test in step 7 |
| 50 agents writing (N2) | Each agent writes its own rows; the service keeps 16 database connections | T4 reached 95% within 15.2 ms on PostgreSQL 18 with 30 clients. The 50-agent application load remains untested |
| 150 MB board, 300 MB database (N3) | One Rust service; container limited to 300 MB | Not measured yet; step 13 |
| No model calls | No model client exists in the code | By design |

## 12. Code layout

One Cargo workspace.

```text
agent-control-board/
  Cargo.toml                 workspace, one lock file, one set of lint rules
  rust-toolchain.toml        the exact Rust version
  crates/core/               common types and traits, no input or output
  crates/hook/               acb-hook: no async, no database, four small libraries
  crates/store/              all SQL (sqlx) and the migration runner
  crates/adapters/src/{claude_code,codex}/
  crates/acb/src/            acb: commands and {intake,state,broker,checkout,context,
                             reconcile,control,notify,work,api,parts}/
  crates/testkit/            fake agents and a fake clock, used only by tests
  db/migrations/             numbered SQL files, built into acb
  .sqlx/                     saved query checks, so a build needs no database
  web/                       React page, built into acb
  config/                    checkout list, question phrases, hook examples
  deploy/                    compose files
  docs/                      this folder
```

`crates/hook` may depend only on `core`, `serde_json`, `regex-lite`, `uuid` and `libc`. A test fails if it gains a library, because every library it loads costs time on every agent action.

Time never comes straight from the system. Every module takes a `Clock` from `crates/core`, so tests can sleep the Mac for eight hours in a millisecond.

## 13. Starting a session from the page

Launch is opt-in. A human can choose only configured presets and existing, canonical folders outside the exclusion list. The service asks macOS for a new Terminal or Ghostty window. It never runs the agent itself or reuses a working tab. The terminal command fetches the prompt once over the local socket. A separate display UUID connects a later SessionStart to the UI. Neither the preset nor the UUID authorizes work.

The following is an example for a future isolated live test. Replace paths and preset names with verified personal values in the board's own config.toml and restart the service only when ready. The new terminal must already use the intended personal profile and trusted hooks. The board does not switch accounts. Omit any brand you do not intend to use.

```toml
[terminal]
enabled = true

[launch]
folders = ["/absolute/path/to/personal-fixture"]
claude_code_bin = "/absolute/path/to/claude"
claude_code = ["review"]
codex_bin = "/absolute/path/to/codex"
codex = ["qa"]
```

Claude Code uses the [named agent option](https://code.claude.com/docs/en/cli-reference). Codex uses a [named configuration profile](https://developers.openai.com/codex/cli/reference/). A profile must already exist. It is distinct from spawning a Codex subagent. The [Ghostty script interface](https://ghostty.org/docs/features/applescript) targets only the newly created window. Test both terminals manually in a disposable project before normal use.

## 14. Adding a terminal observer

The original adapter boundary covered event translation alone. The hook CLI, process ancestry checks and React grouping separately rejected or mislabelled new brands. The build now reads a brand.txt from each adapter directory. Its first line is the section label. Other lines are distinct macOS process names, one per line. Shared interpreters and shells are invalid identities. Both binaries must be rebuilt together. The service supplies section labels in the board response.

For a new observer, add the manifest and event bridge in `crates/adapters/src/<id>/`. Add `crates/adapters/testdata/<id>/events.json` with cases containing native, input, type and state. The bridge exports normalize(event, directory) and emits the common hook envelope to the installed acb-hook. Only lifecycle events are accepted for observers. The bridge should drop unrecognized events, prompts, outputs, transcript paths and secrets. A brand registration does not enable controls, permissions, terminal focus, transcript collection or agent commands.

Run the Rust replay tests, Node bridge tests, service simulation and browser checks. The tests discover observer cases by folder. A new protocol that requires controls needs a separate design and acceptance review.

## 15. Prompt-first workspace

The browser and the human terminal submit to the same Rust handler in workspace.rs. It validates typed fields, filters excluded folders, supplies simulation output only to simulated conversations, and checks trusted launch options. PostgreSQL owns durable queues, agent bindings and receipt rules. Agent actions use the existing peer checks in work.rs and remain separate from the human surface.

A saved conversation can acquire one root agent. Its children and MCP tools are grouped by the observed session. A ticket can have several independent conversations. No model is selected for local storage or simulation. A real first launch uses the existing single-use prompt mechanism. The human confirms the root for later pickup. Optional idle notices use the existing channel or exact terminal lookup with fixed text. An explicit progress report, reply or verified native event updates the page through the reload stream. There is no token-by-token model stream.

The service holds a reservation only for marked coding turns. The human-only isolate command creates an ignored linked checkout below an explicitly trusted project. Hooks recognize local reciprocal worktree metadata. The user owns the new branch and any cleanup. See [workspace](workspace.md) for limits and recovery.
