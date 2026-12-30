# Testing

A feature is done when its failure rows pass, not when it works once.

## Layers

| Layer | Tool | Covers |
| --- | --- | --- |
| Rules in the database | `db/tests/run.sh` | Claims, limits, approvals, versions, 30 connections |
| Rust units | `cargo test` | Adapters, state table, list matching, text questions, masking |
| Rust with a real database | `make test-storage` and `make test-work` | Store, spool, broker, checkout |
| Crash and sleep | `crates/testkit`, on every change | Rows 1 to 24 below, with a fake clock and fake agents |
| Recorded events | `crates/adapters/testdata` | Real input from each brand and version |
| Page parts | Vitest | Every card state, keyboard |
| Whole flows | Playwright with a fake agent | Answer, checkout, reconnect |
| Real agents | By hand, `docs/results.md` | T1 to T11 and the example ticket |

**The fake agent** is a small program that plays a script of hook events. It can ask, finish, stop, crash and ignore a message. **The fake clock** has both macOS clocks, so a test can sleep for eight hours in a millisecond. **Stop points** let a test kill the service between any two steps, for example after a draft is approved and before the go-ahead is sent. Build all three in step 3; every later step uses them. They cost no tokens.

After each crash test the same four questions are checked: was anything released without approval, was anything lost, was anything done twice, and does any card show a state without evidence?

## Failure tests

Each row of "When things go wrong" in the PRD has a test with this number in its name.

| # | Break this | Expect | Step |
| --- | --- | --- | --- |
| 1 | Kill the service while a request and a draft wait | Request returns to the terminal; draft still held | 9, 11 |
| 2 | Stop the database during 1,000 events | All stored once after it returns; banner shown | 2 |
| 3 | Sleep for 8 hours with the fake clock | Every session rechecked before its state is shown | 8 |
| 4 | Kill an agent that has a held draft | Stalled reason recorded; draft still in checkout | 8, 11 |
| 5 | Agent reports no quota | Stalled, with the limit shown | 9 |
| 6 | Answer in the terminal, then click Allow | `already_answered`; nothing sent | 9 |
| 7 | Let a request expire, then click Allow | Marked expired; nothing sent | 9 |
| 8 | Change a draft after approval | Held again; approval gone | 12 |
| 9 | Publishing fails | Back in checkout with the error; a new try works | 12 |
| 10 | No answer from publishing | `unknown`; no retry until you resolve it | 12 |
| 11 | New commit after a pass | Pass out of date; criterion open | 14 |
| 12 | Two agents claim one task | One gets it | 16 |
| 13 | Endless hand-offs | Stops at the limit; asks you | 17 |
| 14 | Two terminals match | Nothing typed; Open terminal offered | 8, 12 |
| 15 | Input with a missing field | Stored raw; ability `untested`; buttons hidden | 4, 5 |
| 16 | Collector cannot finish before compaction | Version saved with `complete = false` | 10 |
| 17 | Sleep while a task is held and a run is active | Same agent keeps the task; the run keeps its remaining time | 16, 17 |
| 18 | Approve a draft while its session has an open question | Nothing sent until the question closes; then sent once | 12 |
| 19 | Send text with escape codes into a session | Codes removed; no key press reaches the terminal | 12 |
| 20 | Close the window of a background session, or let Claude Code stop it when idle | Not Stalled; **Attach** still works | 8 |
| 21 | Message channel is refused, held or missing | Typing is used; if that is not possible, the text can be copied | 12 |
| 22 | Edit one file after approving a commit | Held again; nothing committed | 12 |
| 23 | Make one module crash every time | All others keep working; its name on the board after three failures | 3 |
| 24 | One agent's process sends an event with another session's number | Refused and logged; no card changes | 3 |

## Safety tests that must never be skipped

- **Deny before the limit:** a checkout hook answers within 570 seconds with the service alive, dead, and killed half way.
- **No outside connections:** run the full flow with a network recorder. Only `127.0.0.1` and the socket appear.
- **No self-approval:** a process below an agent session cannot get a login code or reach an approve route.
- **Exact text:** what is posted equals what was shown, byte for byte, including emoji and line ends.
- **Exact code:** the commit made after approval holds exactly the files that were shown.
- **Checkout patterns:** every line of `config/checkout-samples.json` matches as listed.
- **Masking:** ten planted secrets never reach the database, the log, a notification or a backup.

## Database tests

Run `make test-db` with Rancher Desktop running, `postgres:18.7-trixie` downloaded and PostgreSQL 18 tools on PATH. The spike creates a fresh Compose project and data directory, verifies persistence after a container restart, runs the SQL suite, and removes its own resources.

The underlying `db/tests/run.sh` drops the `agentdb` schema. Use the isolated target above to keep it away from existing databases. See [results](results.md) for the separate full restart test.

The PostgreSQL 18 test uses all 30 connections allowed by Compose. Run it on an idle test instance using the container admin role so the benchmark can use reserved slots. Stop the board and close other database clients first.

Each client makes 70 task claims, writes 350 events, and tries each race 7 times. That gives 2,100 claims for 2,000 tasks, 10,500 events and 210 attempts each for the chain and publication checks.

### Historical results

The earlier PostgreSQL 16 run on Linux used 50 connections on 29 December 2026.

| Check | Result |
| --- | --- |
| 10,000 events | All stored; 95% of writes within 19 ms |
| 2,000 tasks | Each claimed once |
| 200 tries on a run limited to 4 agents | 4 at work |
| 200 tries to publish one approved draft | 1 publication |
| 43 further checks, including sleep, stop reasons, task contracts and git approvals | All passed |

## Local evidence for handoff

30 December 2026. These rows track the scope of available evidence. A fixture result does not certify a live agent. Repeat checks using the [handoff](handoff.md) before promotion.

| Row | Current evidence | Remaining check |
| --- | --- | --- |
| 1 | Forced exit, socket disconnect, clock expiry and database restart with a held draft tested separately | Kill with a pending permission and draft together |
| 2 | 1,000 event IDs recovered once after outage and fresh restore | Observe the connected outage banner |
| 3 | Sleep accounting and wake checks in code | Recheck every live card on wake |
| 4 | Held drafts are persistent | Kill a worker while its draft is held |
| 5 | Simulated quota event classification | Verify a redacted real error and reason |
| 6 | Terminal answer wins in the service simulation | Confirm real CLI behavior |
| 7 | Late answer refused in the service simulation | Confirm terminal fallback time |
| 8 | Stale explicit edits and changed checkout versions refused | Verify every real input format |
| 9 | Manually resolved failure needs fresh approval for an intercepted retry | Verify agent failure payloads and error display |
| 10 | Expired publication became unknown and blocked retry | Verify delayed delivery at a controlled destination |
| 11 | Fixture version change invalidates results | Repeat on real branches |
| 12 | Four workers completed 20 distinct tasks | Repeat with real processes |
| 13 | Circular handoff stopped at the limit | Check user notification |
| 14 | Ambiguous attachment rejected by unit test | Verify terminal selection without typing |
| 15 | Unknown events and missing child IDs tested | Review incomplete payload handling per CLI |
| 16 | Partial transcript cases and simulated compaction exercised | Interrupt a real compaction read |
| 17 | Simulated sleep preserved lease and run budget | Physical sleep with an active task |
| 18 | Open request deferred a notice and blocked retry. One claim succeeded after resolution | Repeat on real sessions |
| 19 | Automated terminal text consists only of fixed text and a numeric draft ID. Review notes reject control characters | Verify actual terminal behavior |
| 20 | Background ambiguity logic tested | Verify real attach and idle behavior |
| 21 | Synthetic channel verified peer and payload. Manual fallback and crash uncertainty covered | Verify native channel and terminal selection after opt-in |
| 22 | Git snapshot detects edits, staging and new files. SQL rejects changed versions | Compare reviewed files with the resulting test commit |
| 23 | Supervisor recorded loader failure while the API remained accessible | Check the UI after three failures |
| 24 | Simulated mismatched process refused | Verify shared process ancestry with real terminals |
