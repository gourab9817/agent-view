# Hooks reference

What Claude Code and Codex send, and what `acb-hook` may answer. Taken from the [Claude Code hooks reference](https://code.claude.com/docs/en/hooks) and the [Codex hooks page](https://learn.chatgpt.com/docs/hooks.md) on 29 December 2026. Check both again at step 1, because they change often.

Example settings: `config/claude-hooks.example.json` and `config/codex-hooks.example.json`. `acb setup` merges these into your files; do not paste them by hand over existing hooks.

## Where settings live

| Agent | File | After a change |
| --- | --- | --- |
| Claude Code | `~/.claude/settings.json` | New sessions pick it up |
| Codex | `~/.codex/hooks.json`, or `[hooks]` in `~/.codex/config.toml` | Run `/hooks` and trust it again. Untrusted hooks are skipped silently |

If one Codex folder has both files, Codex loads both and warns. `acb setup` uses whichever you already have.

## What arrives

Every hook gets one JSON object on standard input.

| Field | Claude Code | Codex |
| --- | --- | --- |
| `session_id`, `transcript_path`, `cwd`, `hook_event_name` | Yes | Yes. `transcript_path` can be null |
| `model` | Yes | Yes |
| `agent_id`, `agent_type` | Inside a subagent | On subagent events. `session_id` is the parent's |
| `permission_mode` | Yes | On turn events |
| `turn_id` | No (`prompt_id` instead) | Yes |
| `tool_name`, `tool_input` | Tool events | Tool events |

| Event | Extra fields we use |
| --- | --- |
| SubagentStart | `agent_id`, `agent_type` |
| SubagentStop | `agent_id`, `agent_type`, `agent_transcript_path`, `last_assistant_message` |
| Stop | `last_assistant_message`; Claude Code also sends `background_tasks` |
| PreCompact | `trigger`: `manual` or `auto` |
| PostCompact | Claude Code sends `compact_summary` |
| SessionStart | `source`. Codex: `startup`, `resume`, `clear`, `compact`, `fork` |
| SessionEnd | `reason`. Codex always sends `other`, and also after 30 idle minutes with no client |

**Tool names.** Shell is `Bash` in both. MCP tools are `mcp__<server>__<tool>` in both. File edits are `Write` and `Edit` in Claude Code, and `apply_patch` in Codex.

**What `acb-hook` adds** includes the event key, timestamp, terminal and process identity. With checkout.messages enabled, Claude Code channel details travel in a separate field to the local service. The hook omits them from the spool and the service removes them before persisting any event. The channel is pinned to the peer PID and birth time.

**What the service does not believe:** who is calling. It asks macOS for the process number behind the socket and follows its parents to a known Claude Code or Codex process. If that process belongs to another session than the event says, the event is refused and logged.

## What we may answer

Print nothing and exit 0 unless a decision is needed.

### Permission request (both agents)

```json
{"hookSpecificOutput": {"hookEventName": "PermissionRequest", "decision": {"behavior": "allow"}}}
```

```json
{"hookSpecificOutput": {"hookEventName": "PermissionRequest", "decision": {"behavior": "deny", "message": "Not on this branch."}}}
```

- No output means "ask in the terminal".
- Claude Code also accepts `updatedInput`. Codex does not, and refuses the request if you send it.
- Exit code 2 is not a decision in Claude Code. Always print the JSON.
- If several hooks answer in Codex, any deny wins.

### Hold a checkout action: PreToolUse (both agents)

```json
{"hookSpecificOutput": {"hookEventName": "PreToolUse", "permissionDecision": "deny", "permissionDecisionReason": "Action blocked. Check the board and wait for approval. Do not try another route."}}
```

Review the held call on the card or in Work → Drafts. Approval during the connected wait rechecks the fingerprint and resumes the original call once. A matched release prints nothing, preserving native permissions. For later approval, see [delivery behavior](operations.md#checkout-review).

Setup tags PreToolUse commands with `--pre` so unreadable input fails closed. The hook classifies the original input before masking. The service rechecks the masked event and refuses a masked checkout. Offline replay records events only. An offline refusal does not create a live draft. Retry once the service returns.

The two binaries embed `config/checkout-actions.json`. Regenerate it from the reviewed TOML at the project root with Python 3.11 or later, then run the parity test and rebuild both binaries.

```sh
python3 -c 'import json,tomllib,pathlib; p=pathlib.Path("config/checkout-actions.toml"); p.with_suffix(".json").write_text(json.dumps(tomllib.loads(p.read_text()),indent=2)+"\n")'
cargo test --locked -p acb-adapters
make sign
```

### Hold a commit or push

The same PreToolUse answer is used. The hook recognises the command with the patterns in `checkout-actions.toml`, and `checkout-samples.json` lists commands that must and must not match. The service then works out:

| Part of the draft | How |
| --- | --- |
| Folder and branch | Active directory and verified local branch. Commands selecting another Git folder are denied |
| Text | The full command, exactly as sent |
| Code | `git rev-parse HEAD`, plus a SHA-256 of all uncommitted changes, including new files that git does not ignore |
| Shown on the card | Git status and changed paths. Per-file counts and outbound commit ranges are pending |

`git` runs with `--no-optional-locks`. The service budgets 2.4 seconds for the gate. If it fails, the action is denied. The gate checks a snapshot. It cannot prevent a concurrent edit after release.

### Answer a Claude Code question or plan (R2)

For `AskUserQuestion`, return `allow` with `updatedInput` holding the original `questions` plus `answers`, which maps each question's text to the chosen label. For `ExitPlanMode`, return `allow` with the same input.

## Claude Code's message channel

Used to deliver a go-ahead or a next prompt. [The channel is documented](https://code.claude.com/docs/en/cross-session-messaging.md); the message line is not. This form comes from public reports, so confirm it in T10:

```text
{"type":"auth","token":"<CLAUDE_CODE_MESSAGING_TOKEN>"}
{"type":"user","message":{"role":"user","content":"Draft D12 may be tried again. Run the same command once."}}
```

- Send both lines at once over the Unix socket. Claude Code closes a connection that is silent for 30 seconds.
- Claude reads it between tool calls, or starts a new turn when idle.
- It arrives as a message from another session. It cannot approve anything and cannot run commands such as `/compact`.
- A session that skips permission prompts may hold it for your approval. A setting, `crossSessionInbound`, can refuse it.
- The channel has no positive acknowledgement. A wire error or a send without fresh activity for ten seconds is uncertain. Never send a second notice automatically after a potentially successful write. A missing or unusable channel before the write can fall back to a uniquely identified idle terminal or manual copy.

## Background sessions

`claude agents --json --all` lists Claude Code sessions as JSON. For background sessions it gives `id` and `state` (`working`, `blocked`, `done`, `failed`, `stopped`). We use `id` for `claude attach <id>`, and `state` as evidence when hooks are silent. If the two disagree, the newer one wins, and `unknown` is shown when neither is recent.

## Time limits

| Hook | Our setting | Our own limit | When the agent's limit is reached |
| --- | --- | --- | --- |
| PreToolUse | 600 s | 3 s for the initial response. HTTP 102 extends the hook budget to 540 s. The service wait is capped at 530 s | A missing hook or agent-side timeout can let the call run |
| PermissionRequest | 600 s | 540 s, then no decision | Normal terminal prompt expected; T1 confirms |
| PreCompact | 10 s | 5 s | Compaction continues |
| Codex SessionEnd, Interrupt | 3 s, the most allowed | 1 s | Ignored |
| Everything else | 5 s | 1 s, then spool | Ignored |

`onFailure: "block"` is set only for `mcp__` tools in Claude Code. On `Bash` it would stop all your work if `acb-hook` were ever missing. So if the hook program is missing, commits and pushes are **not** held; the board keeps the capability untested. Comprehensive missing-hook reporting is pending.

## Known gaps

- Pattern matching covers the configured tool names and command forms. Aliases, indirect commands, shell expansion, unknown tool names and a disabled hook are outside this guarantee. The OpenCode adapter only observes.
- Post-tool events with a matching ID report a tool outcome. A missing ID or missing event cannot establish delivery. Failure events need verification. A tool can report success even if a remote system did not accept the intended change.

- Codex does not send hosted tools such as web search through these hooks. It calls hooks a guardrail, not a complete boundary.
- A script the agent writes and runs is seen only as its command line. A script that commits or pushes is not held.
- `git pull` and `git rebase` can also create commits. They are not held, because they mostly bring in work that already exists.
- Time limits and sleep: it is not documented whether a hook's limit counts time asleep. T2 checks it with the lid closed.
- Claude Code sends the `permission_prompt` notification about six seconds late. We use PermissionRequest instead.
- Async hooks cannot decide anything, so we do not use them.
- Codex can run up to eight background hooks at once, in any order. We use normal hooks, so order is kept.

## OpenCode observer

The optional [server plugin bridge](../../crates/adapters/src/opencode/bridge.mjs) targets the [OpenCode server plugin interfaces](https://opencode.ai/docs/build/plugins/server). It is not installed by `acb setup`. The local tests use synthetic V1 and V2 events. No live OpenCode release has been certified.

For a future authorized test, use a disposable personal project and a dedicated board instance. Build both binaries from the same checkout. Configure the OpenCode process with these absolute paths before startup.

| Variable | Value |
| --- | --- |
| ACB_HOME | Private data directory of the test board |
| ACB_HOOK | Absolute path to the matching built acb-hook |
| ACB_OPENCODE_ROOT | Exact canonical directory of the disposable test project |

Use the installed version's [local plugin loading mechanism](https://opencode.ai/docs/plugins/) in that project only. One option for versions with project plugin discovery is a local .opencode/plugins/acb.js entry that re-exports the default object from the bridge's absolute file URL. Keep the bridge itself outside the auto-loaded directory so it loads only once. Do not enable it globally.

The bridge maps creation, work, completion, interruption, failure and deletion to common events. Only session ID, folder and event name pass through standard input. The hook adds normal process and repository metadata. It ignores an unknown process ancestor. Verify that the native process is named opencode. A shared runtime name cannot establish identity. A detached server may represent several sessions and may outlive its terminal. No terminal focus, prompt delivery, permissions, agent commands, transcript collection or checkout controls are provided for this brand.

Check a new card, ticket grouping and state transitions in the OpenCode section. Remove the isolated plugin entry and test-only variables to stop observing. If no card arrives, check the exact directory, process identity, plugin event shapes and rebuilt hook before changing code. Do not relax the ancestry check.

## Workspace pickup

The adapters retain a bounded nonempty native turn_id or prompt_id and the normalized outcome for receipt matching. A direct `acb chat take NUMBER` command can be paired with a later final Stop from the same root and native turn. A missing or ambiguous identifier requires an explicit reply. Child messages and uncertain results stay in activity. The hook finds the nearest Git directory or gitfile. Only reciprocal .acb-worktrees metadata supplies a linked branch.
