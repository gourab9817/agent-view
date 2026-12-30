# Progress

## 2026-12-30 — Prompt-first workspace

Implemented [the workspace plan](workspace.md) and retained the classic board at /board. The browser and human CLI share durable conversations, shortcuts and an agent-specific queue. The service tracks exact receipts, managed coding turns, interruptions and handoffs. The [trial](operations.md#try-the-workspace-without-a-live-agent) works without touching agent settings. Local checks cover the database, synthetic agents, rendering and recovery. See [handoff](handoff.md) for live testing, worktree and browser gaps.

## 2026-12-30 — Apple Terminal dashboard login

The CLI and socket service now use short macOS process records for parent checks. Full records can be unavailable for a system-owned login helper. The caller still needs a same-user acb process and a complete non-agent chain. Doctor reports the local login check without exposing identifiers or environment values. Regression tests cover the native record format, simulated login ancestry, agent parents and incomplete chains. Confirm the actual dashboard launch after restarting the foreground service. See [troubleshooting](operations.md#if-apple-terminal-cannot-open-the-dashboard).

## 2026-12-30 — R1c review and delivery

Implemented the four requested items and updated [the handoff](handoff.md). A waiting call can resume in place. Late decisions are queued for a verified channel, idle terminal or manual notice. Protection lists per-card evidence and revocable single-action exemptions. The ledger blocks stale or unresolved repeats. The [operator guide](operations.md#checkout-review) explains defaults. This entry supersedes the earlier manual-retry notes. Real-agent activation and reliability sign-off remain open.

## 2026-12-30 — R1c interception and local review

Both binaries now share the checkout policy. The hook denies recognized actions offline. The service holds a draft, requires exact approval and records one release on retry. Automatic drafts show the original tool input and Git status when available. The database correlates receipts by actor, tool and call ID. The [results](results.md) and [handoff](handoff.md) separate these checks from live acceptance. This supersedes the 29 December matcher notes. Manual retry, missing-hook detection, supported tool coverage and delivery verification still need attention.

## 2026-12-30 — Daily setup and recovery

Steps 23–30 now have an [operator guide](operations.md) and local implementation checks. Temporary profiles covered repeat install, rollback and removal. Signed binaries ran against disposable PostgreSQL. The report tracks sampled memory and separate human incident counts. The release archive stays under target. Owner installation, persistent signing, real multi-terminal use, reboot, sleep and elapsed day and week checks remain open.

## 2026-12-29 — R3 step 22 implemented locally · handoff ready

- Start with the [engineering handoff](handoff.md). The first unresolved implementation work is R1c step 11. Steps 1 and 11–13 are still unchecked in the plan.
- The registry now supplies both executables and board sections. OpenCode is a watch-only observer. Its separate commit changes only the adapter and test-data folders.
- The replay, permission refusal, simulated database and browser section checks passed. Live terminal launches, actual CLI hooks and OpenCode installation are deferred. No real profiles or accounts were changed.

## 2026-12-29 — R3 step 21 implemented locally

- Start agent opens a configured Claude Code agent or Codex profile in a new terminal window. The board waits for a matching start event.
- The command carries a single-use lookup key. Prompt text stays off the terminal command line until the selected CLI receives it.
- Local form, validation and database checks passed. Real windows, profile resolution and paid sessions remain deferred. The registry work is recorded above.

## 2026-12-29 — R2 steps 14–20 implemented and exercised locally

| Step | Completed locally | What to verify later |
| --- | --- | --- |
| 14 | Criteria, reported PR and verdict, HEAD and working tree fingerprint, automatic reopening | Real branches, worktrees and large repos |
| 15 | Socket identity, structured agent views, results and messages, short guide | Both real agent process trees, especially children sharing a parent |
| 16 | Queue, dependencies, required inputs and outputs, retry, lease takeover, park and resume | Kill a real worker and close the lid for 35 minutes |
| 17 | Configurable handoffs, agent and retry limits, step and time limits, stop one or all runs | Confirm stop on each real hook. Service loss can still return control to the terminal |
| 18 | File and branch warnings, exact Bash rules, prompt pickup, question inputs, plan approval, draft editing and notification grouping | Real question formats, notifications and prompt pickup |
| 19 | Search, comparison, catch-up, reported tools and usage, bounded context | Check the fields actually reported by each brand |
| 20 | ABC-123 through acceptance with fixtures and a simulated publication receipt | Repeat the [walkthrough](results.md) in isolated real sessions after the software is built |

A PostgreSQL cursor could lock multiple ready tasks. Claims and completions now serialize per ticket. A delayed event cannot revive an expired lease. Adding work after acceptance reopens the ticket.

**R2 regression checks.** Run `make test-work`, `make test-storage`, `make test-board` and `make check`. R1c interception and protection coverage remain open independently of R3. Leave live sessions and external delivery off until authorized. The test handoff is code to QA, configurable in Work → Runs. No personal handoff configuration was supplied.

## 2026-12-29 — R1c remains partial

- Explicitly submitted drafts have persistent versions, fingerprinted review, one release and an external receipt. The draft review is available from the card and Work.
- The initial `checkout_action` matcher in `crates/adapters/src/lib.rs` does not automatically intercept external actions. Direct Git or platform commands can bypass cooperative draft review.
- Remaining work includes checkout sample coverage, offline enforcement, safe delivery, protection indicators, exemptions and extended live reliability checks. Do not enable checkout hooks for real actions yet.

## 2026-12-29 — Steps 2–10, local implementation complete

- Added PostgreSQL store and additive migrations, local service, spool recovery, two hook adapters, setup and undo, loopback API, board UI, answer broker, notifications, and masked transcript history.
- Local evidence: 1,000 synthetic outage events restored once and matched a fresh backup; both brands passed simulated answer and context flows. The 30-client database suite passed with 95% write latency of 5.6 ms. Browser checks passed for 200 cards, keyboard actions, mobile width, both themes and serious or critical axe findings.
- Remaining before marking the acceptance criteria complete: real hook identity and event replay, 40 human-labelled questions, profile-copy integration, Terminal or Ghostty control, wake/background behavior, service-loss prompt return, real compaction timing and macOS notification delivery.

## 2026-12-29 — Step 1, local probes complete

- Ran all eleven probes. T4 and T8 passed on PostgreSQL 18.7. T9 measured a preview. Eight simulated agent checks still need live confirmation.
- Docker can change the mapped port on restart. Rediscovering it fixed the recovery test.
- Next, use [the evidence and remaining checks](results.md) to finish live validation before enabling any agent controls.

## 2026-12-29 — Step 0, foundation

- Built the six-crate workspace and embedded React preview. Both version commands, quality checks, dependency guard and pre-commit hook passed.
- Both binaries passed ad hoc signing. The owner will create the persistent signing identity separately.
- Next, run the step 1 feasibility checks.

## 2026-12-29 — Database test plan

- Aligned the PostgreSQL benchmark with the 30-connection Compose limit.
- Kept the 50-agent application target and the earlier PostgreSQL 16 results.
- Next, run T4 on PostgreSQL 18 and record the measurements in `results.md`.
