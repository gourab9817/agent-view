# Interfaces

Three doors into `acb serve`. Each has its own rules.

| Door | Address | Who | Can it approve? |
| --- | --- | --- | --- |
| Hook socket | `~/agent-db/run/acb.sock`, `/v1/hook/*` | `acb-hook` | No |
| Agent socket (R2) | Same socket, `/v1/agent/*` | `acb task`, `result`, `message`, `context`, `status` | No |
| Page | `http://127.0.0.1:7420` | You, after `acb open` | Yes |

All bodies are JSON. Every reply carries `"v": 1`. Fields may be added within version 1, never renamed or removed.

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

The service reads the process number from the socket itself. `wait` is `none`, `answer` or `checkout`. Reply: `{"v":1,"decision":"none"}`, or `allow`, or `deny` with `message`. For the two waiting kinds the connection stays open until there is a decision or 540 seconds pass.

## Page API

Login: `acb open` creates a one-time code that works once within 30 seconds, and opens the page with it. The page gets a cookie and a change token. Every request that changes something sends the token in `X-Acb-Token`.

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
| R1c | `GET /v1/drafts?state=held` | Drafts waiting for checkout |
| R1c | `POST /v1/drafts/{id}/approve` | `{"fingerprint":"..."}` of exactly what was shown |
| R1c | `POST /v1/drafts/{id}/changes` | `{"note":"..."}` sends it back |
| R1c | `POST /v1/drafts/{id}/discard` | Never publish it |
| R1c | `POST /v1/publications/{id}/resolve` | You checked: `published` or `failed` |
| R1c | `POST /v1/agents/{no}/accept` | Move to Done |
| R1c | `GET /v1/protection` | How well each outside action is covered |
| R1c | `GET`, `POST`, `DELETE /v1/rules` | Exemptions; standing rules from R2 |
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
