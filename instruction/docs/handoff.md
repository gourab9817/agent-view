# Agent Control Board · engineering handoff

**30 December 2026 · macOS · local simulations only**

Start with [progress](progress.md), [test evidence](results.md) and the [step-by-step plan](plan.md). The [PRD](prd.md) defines acceptance. Follow [the repository instructions](../CLAUDE.md) for changes. A checked implementation box alone does not establish live acceptance. The private planning archive is unnecessary for these checks.

**Start here** — rerun the [local checks](#reproduce-the-local-checks), then follow the [operator guide](operations.md). The four R1c development items have local checks. Live installation, real-agent acceptance, the full failure matrix and reliability observation are pending. Missing hooks, indirect scripts and unrecognized commands can bypass review. Emergency stop depends on the running service.

## Workspace handoff

Use [the workspace guide](workspace.md) and the [two-terminal trial](operations.md#try-the-workspace-without-a-live-agent). The workspace replaces the previous front page. All previous acceptance items below remain open unless superseded in [results](results.md).

| Owner check | What to verify |
| --- | --- |
| Browser | Run `make test-board` in an authorized isolated browser. Check desktop, mobile, dark mode, keyboard and assistive technology. Switch conversations with unfinished drafts and reconnect during a send. |
| Worktrees | In a disposable trusted repo, test `acb isolate` with a new name, collision, dirty parent and symlink. Verify the new branch, permissions, reciprocal metadata, branch fingerprint and separate writers. |
| Live runtimes | After approval use two isolated personal sessions and a harmless fixture. Confirm peer identity, exact pickup, unrelated Stop rejection, masks, child tools, cancellation and question blocking. A child sharing the same native process has the root identity. |
| Delivery | Verify a preset launch and one-time handoff before enabling notices. Exercise a disconnected hook, a pending question, expired notice, closed tab and a failed or interrupted native turn. Never infer completion from a notification. |
| Support | Verify a placeholder-only response with write tools disabled. Do not execute the request. Check for sensitive data before copying or sharing handoffs. |
| Reliability | Follow the existing restart, wake, owner installation, approval, day and week checks. Check query size and event refresh behavior with many sessions. |

## What shipped

| Area | Local baseline | Open acceptance |
| --- | --- | --- |
| Foundation 0–1 | Build, signatures, eleven probes and PostgreSQL tests | T1–T3, T5–T7, T9–T11 live checks in [results](results.md) |
| R1a and R1b 2–10 | Storage, hook ingestion, UI, broker, activity, notifications and snapshots | Real hook sources, process identity, profile coexistence, terminal behavior and masking under failure |
| R1c 11–13 | Approval on a waiting hook, queued notices, per-card exemptions, Protection, change requests and recovery guards | Real tools, background wake, actual CLI timing, terminal and message-channel delivery, receipts and reliability |
| R2 14–20 | Queue, versioned results, handoffs, rules, history and simulated ABC-123 | End-to-end real workers, sleep, notifications, usage records and external receipts |
| R3 21 | `3264894` adds a launch form, authenticated API and a card linked to SessionStart | Verify the new window, correct account, preset and prompt on the Mac |
| R3 22 | `cad02f1` prepares the registry. `11fc10a` adds OpenCode in exactly two folders | Verify plugin packaging, actual events and process ancestry on a supported installation |
| Operations 23–30 | [Installation, release and recovery](operations.md), temporary profile simulation, service crash and restore, memory report | Real login, trust, owner signing, reboot, sleep, working day and week |

## Reproduce the local checks

Use a personal clone with the [required tools](requirements.md). Run from the repository root. The service and browser simulations use disposable state. They do not require a paid model or changes to agent settings.

```sh
SQLX_OFFLINE=true make check
SQLX_OFFLINE=true make sign
node tests/hook.mjs
node tests/board.mjs
make test-work
node tests/storage.mjs
make test-db
```

- `make check` builds the embedded page and runs the Rust, TypeScript, adapter and Node checks. The database-backed Rust simulation is intentionally ignored here. The storage suite invokes it with a disposable database.
- The browser test uses local Chrome on a fresh headless profile and a loopback fixture API. It does not launch Ghostty or Terminal. Hook latency measures a synthetic subprocess.
- Use Rancher Desktop with the local PostgreSQL 18.7 image and PostgreSQL tools. Run the database suites sequentially. Storage deliberately stops its own database for a minute, then checks event IDs, masking, backup and restore. Use `node tests/storage.mjs --service-only` to repeat just the service checks after a build.
- Use the isolated `make test-db` target. Running `db/tests/run.sh` directly can drop a schema. Keep the 30-connection setting. After changing checked queries run `node tests/work.mjs --prepare` and review the offline metadata. Add migrations after 00013. Never downgrade a live checkout ledger in place.
- Use `make dev` for the disconnected preview. For the connected board, use a dedicated private ACB_HOME and the same ports and environment in each human terminal. Run `bin/acb up`, then `bin/acb serve`. In the second human terminal run `bin/acb open`. Stop the service with Ctrl-C and run `bin/acb down` for that instance. Never commit its data directory.

## Suggested split of remaining work

The coding agent can work against fixtures. The testing partner can independently rerun the baseline and inspect the evidence. Real account use, paid prompts, profile changes, terminal automation and external delivery require separate authorization. Leave the default answer hold at zero and live controls off in the meantime.

### Coding agent

- [ ] **11 · Verify checkout coverage.** Start in `crates/core/src/checkout.rs`, `crates/acb/src/intake.rs` and `crates/hook/src/main.rs`. The matcher tests every supplied sample. Extend fixtures from redacted real tools, test missing hooks and mid-call termination, and verify status for every brand. Alternate Git roots and worktrees need separate validation. Add push ranges and per-file counts. Review the [limitations](hooks.md#known-gaps) before enabling anything.
- [ ] **12 · Verify delivery on the Mac.** Check the [review settings](operations.md#checkout-review). Use a disposable project and fake destination. Approve once during the wait and once after it. Check that only the intended agent proceeds. Confirm a pending question anywhere in the session defers delivery. Review a wrong tab, closed session, ambiguous PID and a channel with no response. Inspect the destination before resolving anything uncertain. Verify a revoked exemption and repeat with two cards sharing the same name.
- [ ] **13 · Reliability.** Complete [all 24 failure rows and the safety checks](testing.md). Record failures individually. Verify offline stop behavior, correct child identity when processes are shared, the service restart loop and every change route's origin and token checks. Record observed differences in the [operator guide](operations.md).
- [ ] **R2 follow-up.** Prompt delivery currently requires the agent to collect it. Validate this workflow against the product requirement. Verify genuine branch changes, worktrees, stale results, retry limits and the behavior of agent sessions sharing a parent. Validate coverage of all Work views and the last 100 activity matches and 2,000 comparison lines. Usage depends on the agent reporting counts.

### Testing partner

- [ ] **Daily installation.** After approval, verify the extracted package, install from a human terminal and check doctor after a fresh login with Rancher closed. Reboot, inspect one service and one database, test a compatible upgrade and rollback, then verify uninstall preserves the data. Use an isolated account and synthetic destinations. Check the [daily report](operations.md) each UTC day.
- [ ] **Foundation and R1.** Record macOS, tool and agent versions. Recheck Ghostty against the planned 1.4 minimum. The earlier probe recorded 1.3.1. Use disposable settings copies to test setup, a second setup and byte-exact undo. Verify that an agent cannot log in or approve. Replay captured, redacted events and classify 40 labelled questions. Test real compaction, notification delivery, background attach and ambiguous tabs. Persistent signing remains a user decision.
- [ ] **R3 launch.** Read [the configuration example](architecture.md#13-starting-a-session-from-the-page). Test one approved personal folder and preset at a time. Confirm that the new terminal has the intended profile before using a paid account. Test Terminal and Ghostty separately with Claude Code and Codex. Check apostrophes, spaces, Unicode and a multiline prompt. Expect one fresh window and one matching card. A 202 response means the terminal request was accepted. If the hook is missing, expect an unconfirmed launch after 60 seconds. Inspect the window before retrying.
- [ ] **R3 observer.** Follow [OpenCode setup and limitations](hooks.md#opencode-observer). Confirm its process name, actual event shapes, ticket and state transitions. Check that other folders and unknown events are ignored and that no prompt, transcript, approval or launch control becomes available to the observer.
- [ ] **R2 live ticket.** Repeat the [twelve ABC-123 steps](results.md) from multiple isolated terminals. Check distinct claims, single QA handoff, stale findings, one edited approval and one verified receipt. Kill a worker and verify takeover. Close the lid for 35 minutes, then check the same leases and run time. Test a stop on every active worker. Use fake destinations unless the owner separately authorizes a live one.
- [ ] **Release evidence.** Measure service and database memory over a working day against the 150 MB and 300 MB targets. Track one week of missed sessions, missed waits and unapproved releases. The last count must be zero. Compare backup and restored data. Verify network destinations and masking across the database, logs, notifications and backup.

## Record changes and new requests

For each check, add a dated entry to [results](results.md) with commit, environment, test row or feature ID, fixture or live mode, expected outcome, observed outcome, redacted evidence and follow-up. Update [progress](progress.md) and the matching box in [plan](plan.md). Keep failures and untested paths visible. Do not attach credentials, private transcripts or personal profile files.

For new features, agree on the PRD behavior and acceptance test first. Check [decisions](decisions.md), [architecture](architecture.md), [API](api.md) and [database](database.md) for affected interfaces. Add a failing test, implement the smallest complete change and rerun the related suites. Keep release blockers and optional requests separate. Follow the repository's review and publication instructions for new work.
