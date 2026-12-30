# Interfaces

Three doors into `acb serve`. Each has its own rules.

| Door | Address | Who | Can it approve? |
| --- | --- | --- | --- |
| Hook socket | `~/agent-db/run/acb.sock`, `/v1/hook/*` | `acb-hook` | No |
| Agent socket (R2) | Same socket, `/v1/agent/*` | `acb task`, `result`, `message`, `context`, `status` | No |
| Page | `http://127.0.0.1:7420` | You, after `acb open` | Yes |

All bodies are JSON. Every reply carries `"v": 1`. Fields may be added within version 1, never renamed or removed. Hold, terminal, background and checkout capabilities report `yes`, `no` or `untested`. With the default zero-second answer hold, permission requests return to the terminal and the board cannot answer.

## Errors

```json
{"v": 1, "error": {"code": "already_answered", "message": "This request was answered in the terminal at 14:02."}}
```

| Code | Status | Meaning |
| --- | --- | --- |
| `not_logged_in` | 401 | Run `acb open` |
| `forbidden_origin` | 403 | Wrong `Host`, `Origin` or missing change token |
| `not_found` | 404 | No such item |
| `already_answered` | 409 | Request closed or expired |
| `draft_changed` | 409 | The draft is not what you were shown. The new one is in `current` |
| `publish_unclear` | 409 | Check the destination before trying again |
| `not_possible_here` | 422 | This session cannot do that. `abilities` says what it can |
| `question_open` | 409 | Nothing was sent, because the session has an open question |
| `database_down` | 503 | Reading from memory; changes are off |

## Hook socket

`POST /v1/hook/{brand}`

```json
{"event_key": "7d1f...", "at": "2026-12-29T08:30:00Z", "tty": "/dev/ttys004", "term": "ghostty", "wait": "none", "message_socket": "/tmp/cc-socks-501/ab12.sock", "input": {"hook_event_name": "PostToolUse"}}
```

The service verifies the socket peer. Permission requests may wait up to 540 seconds. A protected PreToolUse can request a connected wait with wait_checkout. The service can send HTTP 102 after durable hold. A release requires a complete version 1 reply and a committed publication. A timeout or interrupted reply denies protected calls. The private hook and delivery operations are unavailable to the browser and agent CLI.

## Page API

Login: `acb open` creates a one-time code that works once within 30 seconds, and opens the page with it. The page gets a cookie and a change token. Login codes expire after 30 seconds and work once. Every request that changes something sends the token in `X-Acb-Token`.

| Step | Method and path | Purpose |
| --- | --- | --- |
| R1a | `GET /v1/board?view=agent\|ticket` | All cards with the three facts, column and abilities |
| R1a | `GET /v1/stream` | Live updates (server-sent events) |
| R1a | `GET /v1/agents/{no}` | One agent: parent, children, tools, current action |
| R1a | `GET /v1/agents/{no}/events?before=` | Timeline, newest first, 100 at a time |
| R1a | `PATCH /v1/sessions/{id}` | Correct the ticket link |
| R1a | `GET /v1/health` | The same checks as `acb doctor` |
| R1a | `POST /v1/agents/{no}/open` | Bring its terminal forward, or attach to a background session in a new window |
| R1a | `POST /v1/agents/{no}/seen` | Clear the **New** mark |
| R1a | `GET`, `PUT /v1/settings` | Quiet hours, alert time, excluded folders |
| R1b | `GET /v1/requests` | Waiting requests, longest first |
| R1b | `POST /v1/requests/{id}/answer` | `{"answer":"allow"}` or `{"answer":"deny","message":"..."}` |
| R1b | `POST /v1/requests/{id}/dismiss` | Not a question (only for requests found in text) |
| R1b | `GET /v1/agents/{no}/versions` | Context versions |
| R1c | `GET /v1/work` | Visible drafts, publication and delivery states, rules and exemptions |
| R1c | `POST /v1/work/draft.approve` | id and displayed fingerprint |
| R1c | `POST /v1/work/draft.changes` | id, fingerprint and note |
| R1c | `POST /v1/work/draft.discard` | id and fingerprint |
| R1c | `POST /v1/work/draft.resolve` | Publication id and verified published or failed state |
| R1c | `POST /v1/agents/{no}/accept` | Move to Done |
| R1c | `GET /v1/protection` | How well each outside action is covered |
| R1c | `POST /v1/work/exemption.add` and `exemption.remove` | Add with agent number and action. Remove with rule id |
| R2 | `/v1/tickets`, `/v1/tasks`, `/v1/chains`, `/v1/search`, `/v1/catch-up` | Detailed in steps 14-19 |
| R2 | `POST /v1/tasks/{id}/resume` | You dealt with it; the task can be taken again |
| R2 | `POST /v1/chains/stop` | Emergency stop, one run or all |

### A card

```json
{
  "agent": "A41", "name": "backend-review", "origin": "prebuilt", "brand": "claude_code",
  "column": "waiting_for_checkout", "execution": "finished", "stage": "review", "needs_you": ["checkout"],
  "since": "2026-12-29T08:12:00Z", "action": "Drafted a pull request comment",
  "ticket": "ABC-123", "repo": "billing-api", "branch": "ABC-123-sessions", "model": "claude-opus-5-6",
  "parent": "A38", "children": [], "kind": "terminal", "not_seen": true, "can": {"answer": "yes", "checkout": "yes", "open_terminal": "yes"}
}
```

### The live stream

```text
event: agent
id: 88121
data: {"agent":"A41"}
```

Kinds: `agent`, `request`, `draft`, `health`, `reload`. `health` also reports a failing part. A message says what changed, not the new content; the page then reads that item. After a lost connection the browser sends the last id. If the gap is too large, the service sends `reload`.

## Agent command (R2)

The service finds the caller from its process, so agents never pass an identity. Replies are one line of JSON.

| Command | Example reply | Token target |
| --- | --- | --- |
| `acb status` | `{"v":1,"agent":"A41","ticket":"ABC-123","task":17,"messages":1}` | 100 |
| `acb task claim --role qa` | `{"v":1,"task":17,"title":"Test ABC-123","read":["R31","R32"],"must_leave":["tests","verdict"]}` | 300 |
| `acb task done 17` / `fail 17` | `{"v":1,"ok":true}` | 20 |
| `acb task park 17 --reason "..." --needs "..." --tried "..."` | `{"v":1,"ok":true}` | 20 |
| `acb result add --verdict pass --summary "..." --files a.rs,b.rs` | `{"v":1,"result":"R33"}` | 20 |
| `acb result get R31` | Summary, files, tests, questions, `outdated` | 500 |
| `acb message send --to A44 "..."` | `{"v":1,"message":91}` | 20 |
| `acb context get A41.v3 --find "session timeout"` | Up to 500 tokens around the match | 500 |

- Longer replies need `--max-tokens`.
- `acb task done` is refused while the task still owes something: `{"v":1,"error":{"code":"still_owes","message":"tests"}}`.
- `{"v":1,"task":null}` means nothing is free. The agent should stop, not poll.
- Exit codes: `0` worked, `1` refused with a reason, `2` wrong use, `3` service not running.

Token counts are estimated as characters divided by four, because counting exactly would need a model's own counter.

## R2 local implementation

The Work panel at `/tasks` uses the authenticated page API. Read `GET /v1/work` with optional `q`, `since`, `left` and `right`. The last two take references like `A41.v3`. The GET aliases `/v1/tasks`, `/v1/tickets`, `/v1/chains`, `/v1/search` and `/v1/catch-up` return the same projection. The activity window contains the latest 100 matches. Comparison shows up to 2,000 lines. Usage includes only data agents report.

Send JSON to `POST /v1/work/{operation}` with the page login, same-origin headers and change token.

| Operation | Fields |
| --- | --- |
| criterion.add, ticket.accept | ticket, plus body for the new criterion |
| task.add | ticket, title, role. Optional instructions, criterion, chain, priority, attempts, waits (task IDs), needs and produces (field names) |
| task.resume | id of a parked task |
| chain.add, chain.stop | ticket and optional steps, minutes and agents on creation. An id stops one run, an empty object stops all runs |
| handoff.add | ticket, from, to, enabled |
| prompt.send | id of the receiving agent and body. Refused with an outstanding request |
| rule.add, rule.delete | agent id, action such as `shell:npm test`, decision allow or deny. Delete by rule id |
| draft.changes, draft.copied | id and displayed fingerprint. Changes needs a one-line note up to 1,000 characters. Copied acknowledges manual delivery |
| exemption.add, exemption.remove | One live card id and one catalog action to add, rule id to revoke |
| draft.edit, draft.approve, draft.discard | id and displayed fingerprint. Editing also takes body |
| draft.resolve | id of an uncertain publication and verified state published or failed |

The local CLI uses `POST /v1/agent/work` on the Unix socket. The service matches peer ancestry, process start, brand and a unique open root session. A child sharing that process cannot claim a separate identity. See [the short skill](agent-skill.md). Additional examples follow.

```sh
acb criterion add "The API rejects expired sessions"
acb task add --title "Verify expiry" --role qa --waits 1,2 --needs tests --produces verdict,tests
acb result add --criterion 3 --summary "Expiry tests passed" --tests expiry --verdict pass
acb message list
acb prompt take
acb view search --find expiry
acb view compare --left A1.v1 --right A1.v2
acb view catch-up --since 2026-12-28
acb context get A1.v2 --find expiry --max-tokens 500
```

Other views include queue, criteria, results, runs, drafts, rules, handoffs, tickets, usage, versions and conflicts. Reads are ticket-scoped. Drafts and rules are further restricted to the caller. A prompt stays queued for the addressed agent to collect. No terminal keystrokes are injected. Exact Bash rules only run while board answering is enabled and connected.

For cooperative review, submit `acb draft add --action github.pr_comment --destination "PR 9" --body "Proposed text"`. Use `acb draft list` to check the current fingerprint. After human approval, `acb draft publish D1 --fingerprint PRINT` releases the reviewed payload once to its author. The caller delivers it and records `acb draft receipt 1 --link URL` using the publication ID. This API makes no external post. A missing receipt becomes unknown after two minutes. Check the destination before resolving it.

Old context defaults to a conservative 500 serialized bytes, with an explicit higher budget available. Other read limits approximate four UTF-8 bytes per token. One-shot reads and releases preserve the full payload. Do not use the board as an automatic checkout barrier until R1c interception has been verified.

## R3 launch

Use the human page login for `GET /v1/launch` and the page change token for `POST /v1/launch`. The GET response contains enabled, folders and presets by brand. Submit terminal (Terminal or Ghostty), folder, brand, preset and prompt. The server rechecks the list and returns HTTP 202 with a launch_id after the terminal accepts the command. Only a matching card confirms startup. The agent work socket has no launch operation.

The new window calls `acb launch-input` with a single-use random key to fetch the prompt over the private socket. Unclaimed keys expire after 60 seconds. Do not retry a launch until the window and hooks have been checked. Execution requires an explicitly configured absolute CLI path. The board passes the prompt as a single CLI argument, which may be visible to local process inspection.

## Observer sections

`GET /v1/board` includes a brands object mapping registered IDs to display names. Cards also carry brand_name and an optional launch_id. Observer capabilities for answer, open_terminal and checkout are all no. The agent socket refuses work commands for observers. Their lifecycle events use the same local verified hook transport.

## Workspace

The human page uses the existing login and CSRF checks. Read `GET /v1/workspace` with optional numeric `thread` and `before`. The response contains conversation summaries, available roots, procedures and notice capability. A selected conversation includes up to 50 turns, the current queue head, the last 60 session events, the latest readable result ID and a launch hint. Refresh on stream reload. A visible card alone does not authorize collection.

POST a JSON object to `/v1/workspace/{operation}`. Body text uses a maximum of 8,000 UTF-8 bytes, saved instructions 3,000 bytes and titles 120 bytes. Human input with recognized credentials or forbidden controls is rejected.

| Operation | Inputs |
| --- | --- |
| post | body, nonce UUID. For a new session optionally title, ticket, agent number, demo or start. For a follow-up use thread and expected agent number, zero for unassigned. Optional coding requests an exclusive managed checkout. |
| attach | thread and visible active root agent number |
| edit | thread plus title, pinned, paused, archived, seen turn ID or ticket for an unassigned session |
| cancel, interrupt | thread and id of a queued or running turn respectively |
| launch | thread, queued turn id, configured brand, preset, folder and terminal |
| save, remove | name of a custom procedure. Save also requires body. |

The service supplies visibility, demo replies and delivery IDs. Agents have no access to these operations. The separate human CLI socket /workspace permits only post and page. `acb chat take ID` and `acb chat update|reply|fail ID --body TEXT` use the existing agent work socket. The service derives the caller and checkout. Replies from the wrong root, late writes and repeated pickup are rejected. See [workspace](workspace.md) for examples.
