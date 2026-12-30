# Local verification and live acceptance

## 30 December 2026 · Prompt-first workspace

| Check | Evidence |
| --- | --- |
| Workspace and regression | Static React tests cover routes, destinations, child blocking, shortcut selection, escaped output, activity and handoff. Rust tests cover validation, human refusal, worktree metadata and the existing service. |
| Disposable PostgreSQL 18 | Concurrent duplicate sends and double pickup, isolation across agents, open requests, ordered follow-ups, visibility, pause, archive, failures, recovery, launch restrictions, coding conflicts and native receipt matching passed. |
| Service | Login, CSRF, private operation refusal, rejected sensitive input, demo and follow-up, disabled launch, cross-target rejection, synthetic agent progress, explicit reply and matching native Stop passed. No agent provider was used. |
| Storage | Abrupt restart passed. During a 60.8-second database outage all 1,000 synthetic event IDs were recovered, masked and verified in a fresh restore. |
| Performance | 30 concurrent database connections, no failed transactions, write p95 7.1 ms. 500 fixture hook launches spooled, p95 6.97 ms. Timings are single local observations. |
| Packaging | Both arm64 binaries verified with temporary signatures. Archive manifest and checksum passed. |

The browser automation fixture now enters the classic board from Workspace. The browser, actual worktree creation, paid sessions, agent trust, desktop actions and live receipts were not exercised in this batch. See the [handoff](handoff.md#workspace-handoff).

## 30 December 2026 · R1c delivery and safeguards

| Check | Observed in local simulation |
| --- | --- |
| Connected approval | Claude Code and Codex fixtures continued the original socket call after approval. Timeouts stayed held, disconnect released the waiter, and requesting changes produced a review note and manual fallback. |
| Delivery | A synthetic Unix socket accepted a notice only for the expected process and birth time. Open questions deferred delivery, concurrent claims could not resend and an interrupted claim became uncertain. |
| Rules | Exact action and card released once. Other cards, multiple actions, revocation, wildcard rules and agent attempts to grant an exemption did not get the exemption. |
| Protection | The authenticated endpoint exposed evidence and managed hook status. Temporary profiles detected missing files and drift. Static React tests covered all four levels and revocation controls. |
| Failure and recovery | The waiting hook rejected an interim-only reply, a malformed length and a stalled socket. The database re-held changed in-flight Git code and blocked another publication after a failed tool event until resolution. |
| Regression | 37 Rust tests, 6 React tests, 21 Node tests, Clippy, formatting and type checks passed. The separate PostgreSQL service simulation also passed. Dependency checks retained existing duplicate-version and unused-license warnings. |
| Operations | The 30-client benchmark had zero failures and 95% of writes took at most 7.0 ms. All 500 synthetic launches spooled, with 10.13 ms p95. Service restart, 1,000 event IDs after a 60.9-second outage, masking and fresh restore passed. |

The signed arm64 package was rebuilt locally with temporary signatures. No real terminal, paid agent, profile change, native channel or external publication was used. The [handoff](handoff.md) tracks live acceptance. The runs below document earlier revisions.

## 30 December 2026 · Checkout and regression checks

| Check | Observed locally |
| --- | --- |
| Rule parity | All 17 shell samples passed under Bash, shell and exec_command. Additional cases cover MCP, deny rules, fallback commands, file edits and patch moves. |
| Offline | Both controlled brands denied listed commands and left git status alone. Tagged unreadable input was denied. The separate 500-launch observation benchmark spooled all records with p95 of 11.05 ms. |
| Review | Intercepted actions display a retry instruction and hide the revision form. Explicit drafts retain editing. Synthetic service calls for both adapters held an action, rejected masked input, released once and matched the post-tool record. |
| State | The same draft ID and fingerprint survived a PostgreSQL restart. Concurrent retries released once. A changed version, different actor, open request, stopped run or unresolved publication could not use the original approval. A lost receipt became unknown. |
| Database | 30 clients, zero failed transactions across four workloads, 95% of writes within 7.4 ms. |

A simulated post-tool event only proves correlation. No external delivery, live hook trust or terminal launch was tested. See [failure coverage](testing.md#local-evidence-for-handoff).

## 30 December 2026 · Operational checks

| Scope | Evidence |
| --- | --- |
| Installation | Rust tests used temporary profiles and simulated job control for install, repeat, drift refusal, upgrade, bootstrap failure, rollback and removal. |
| Startup | Ad hoc signatures, PostgreSQL 18 clients, local Rancher context, Compose and image passed preflight. The disposable service survived a forced exit and restart with the same migration count. |
| Recovery | After a 60.9-second outage all 1,000 masked events matched by ID. A fresh restore and the two-adapter service simulation passed. |
| Reliability | The report returned positive RSS and database container readings. Rollover tests retained seven UTC dates and preserved missing values. |
| Package | The arm64 archive and each payload passed SHA-256 verification. This is a local build. |

The [operator guide](operations.md) lists outstanding live checks. No login job, live profile edits, persistent identity, real prompts or elapsed-week measurements were used.

29 December 2026 · macOS 26.5.2 · Apple Silicon · 48 GiB RAM

## R3 regression run

| Check | Result |
| --- | --- |
| Rust workspace, Clippy, formatting, dependency policy, Vitest and TypeScript | Passed. Existing dependency warnings remain. |
| Hook and browser | 500 masked spool records. Board exercise included 200 cards, launch correlation, OpenCode grouping, Work views, accessibility and mobile layout. |
| Storage | During a 60.8 second database outage, 1,000 synthetic events were spooled. All IDs matched once after recovery. A fresh restore matched and the service simulation passed. |
| PostgreSQL | 30-connection suite passed with zero failed transactions and 95% of writes within 6.4 ms. |
| Work | ABC-123, four workers completing 20 unique tasks, lease recovery, simulated sleep, rules and history checks passed again. |

The [handoff](handoff.md) includes the commands and outstanding acceptance checks. Measurements are local samples and can vary across runs.

## R3 step 22 · terminal observer

- The original interface registered two brands in several modules. The registry change is isolated in `cad02f1`. Review `git diff --name-only cad02f1 11fc10a` to verify that the OpenCode addition touches only `crates/adapters/src/opencode/` and `crates/adapters/testdata/opencode/`.
- Eight synthetic native events passed translation and Rust replay. Stubbed V1 and V2 plugin entry points emitted only the session ID, folder and hook name. Tests cover missing IDs, unknown events, other folders, unsupported requests and cleanup.
- The disposable service accepted a simulated observer session, grouped its ticket, showed a finished card and refused prompt delivery and work commands. The browser test exercised a third brand section. The signed release passed ad hoc verification. The synthetic hook benchmark recorded 500 launches with a 7.25 ms p95.
- The tests do not prove real OpenCode packaging, binary identity, macOS automation or event delivery. See [the handoff](handoff.md) for the live matrix.

## R3 step 21 · launching

- Launcher unit tests cover both terminal plans, shell quoting, disallowed presets and folders, credentials, control characters, disabled launch, single use and expiration.
- The disposable service checks authenticated refusal while disabled and a simulated SessionStart linked to the named root card. The browser test changes brand, submits a preset and prompt, then opens the card from a matching simulated event.
- No real window, AppleScript automation permission, CLI profile or paid prompt was exercised.

## R2 steps 14–20 · ABC-123

The [product example](prd.md) ran as local database, service and browser simulations. The database scenario uses four synthetic root sessions and a prebuilt child. The service checks use both brand fixtures. The browser checks use a mock API. No model watched the board, no external service received a draft and no real agent profiles were used. These are separate test layers. A live multi-terminal walkthrough remains pending.

| PRD step | Evidence | Scope |
| --- | --- | --- |
| 1 | Session fixtures link both brands to ABC-123 | Synthetic session starts. No terminal launched |
| 2 | Requirements child appears under its parent. The root records API, Web and Integration criteria | The child shares the root process identity |
| 3 | Two code workers claim distinct tasks in parallel | PostgreSQL transactions |
| 4 | A pending Bash request prevents prompt delivery. An exact rule answers the request. The service suite separately tests interactive responses | Simulated hook and board inputs |
| 5 | Two commit drafts refuse release before approval. Each receives an approved revision and fixture receipt. Workers record tests and code versions | Synthetic Git actions. A separate temporary Git fixture tests real working tree hashing |
| 6 | Two concurrent completions produce one QA claim with two result references. Another QA claim finds nothing | No manual transfer of result text |
| 7 | QA records a failing verdict and sends a message. Approval state remains unchanged | Even a message claiming approval has no authority |
| 8 | A correction receives a new approval. The version change reopens prior passes. A second QA task is queued explicitly | Version identifiers v1 and v2 in the SQL scenario |
| 9 | The rerun passes all three criteria. Review submits a PR comment | Fixture destination only |
| 10 | Editing changes the fingerprint. The previous revision cannot be approved. The displayed revision can | Browser also submits an edit from a card |
| 11 | One release succeeds. A repeat is refused. A fixture link is recorded | No external post or delivery guarantee |
| 12 | Acceptance succeeds with current passes and closed work. New tasks reopen the ticket | Database acceptance state |

### Other verification

- `make test-work` exercised four concurrent workers on 20 unique tasks, expiry, stale event replay, refusal of the old owner, failed-task retry, park and resume, missing evidence, a looping handoff, eight simulated hours asleep, per-session stop, prompt targeting, rule decisions, collision warnings and usage totals. Search found a decision from seven days earlier. A two-version comparison and yesterday filter returned the expected rows.
- `make test-board` exercised task creation, all nine Work views and editing a draft from a card. The earlier board checks below also ran. This does not exercise a live agent.
- `tests/storage.mjs --service-only` verified authenticated task creation and retrieval, process matching, refusal of agent approval, saved-version discovery and bounded context for both brand fixtures. The full outage and restore scenario is described below.
- `make sign` verified temporary ad hoc signatures. Persistent signing remains a manual setup choice.

### Step 15 reply measurements

The [short agent guide](agent-skill.md) is 461 bytes, about **116 tokens**. The table gives peak estimates from the synchronous fixture calls in `make test-work`, including refusal replies. It rounds compact UTF-8 JSON bytes divided by four up to a whole token. These are estimates, not provider billing counts. The context command conservatively limits its default serialized reply to 500 bytes. Tests include escaped and multibyte text.

| Command | Estimated tokens |
| --- | ---: |
| status | 16 |
| criterion add | 6 |
| task add / claim / done / fail / park | 5 / 40 / 20 / 5 / 5 |
| result add / get | 6 / 83 |
| message send / list | 5 / 15 |
| prompt take | 14 |
| draft add / publish / receipt | 24 / 25 / 5 |
| context get | 8 |

The physical sleep test, real hook timing and identity, multiple live terminals, actual notification delivery, provider token accounting and automatic checkout protection remain unverified. Keep controls off until their own live checks pass.

## Steps 2–10 local build evidence

- `SQLX_OFFLINE=true make check`: workspace tests, Clippy, format, cargo-deny, 3 Vitest tests, strict TypeScript, and 18 Node simulations passed. cargo-deny reports duplicate locked versions and unused license exceptions as warnings.
- `make test-db`: PostgreSQL 18.7, 30 clients. All database assertions passed. The R2 rerun measured 95% of writes within 17.9 ms with no failed transactions.
- `tests/storage.mjs`: 1,000 synthetic events spooled through a one-minute database outage. Every event ID was recovered exactly once, payload secrets stayed masked, a fresh restore matched, and both brands passed simulated HTTP and answer flows.
- `tests/board.mjs`: 200 cards, keyboard navigation, new-request reset, guarded risky command and denial reason passed in Chrome. No serious or critical axe issues in light or dark mode. 375 px width had no horizontal overflow. Synthetic live update appeared under two seconds.
- `tests/hook.mjs`: 500 isolated synthetic launches, p95 9.01 ms. All returned silently and wrote masked spool files. This is a local process launch measurement, not an agent's end-to-end hook latency.
- `make sign`: both release binaries passed ad hoc code-sign verification.

These are local simulation and database results. Real Claude Code or Codex sessions, persistent agent profiles, terminal automation and macOS notifications were not exercised. Keep those checks open before enabling controls.

## R1c status

R2 exercised explicitly submitted drafts, editing, approval fingerprints, one release and receipt tracking. The adapter identifies some potential checkout actions. Hook intake does not enforce automatic checkout. The protection page, automatic delivery and full R1c acceptance matrix remain open. Treat direct external actions as unprotected. See [the remaining steps](handoff.md).

## Step 0

| Check | Observed result |
| --- | --- |
| `make build` | Release binaries printed `acb 0.1.0` and `acb-hook 0.1.0`. The Rust test found the embedded HTML and both hashed assets. |
| `make check` and `.githooks/pre-commit` | Four Rust tests, Clippy with warnings denied, formatting, cargo-deny, one Vitest test, TypeScript and 17 Node simulation cases passed. Cargo-deny reported duplicate transitive versions as warnings. |
| Dependency guard | In a temporary workspace, adding `serde.workspace = true` as a hook dependency made `hook_dependency_budget` fail. The release hook has no direct runtime dependencies. |
| `make sign` | Both ad hoc signatures passed `codesign --verify --strict`. Persistent signing deferred. |

## Step 1

Installed versions recorded for a later live run are Claude Code 2.1.357 and Codex CLI 0.180.0. Neither agent was launched. The eight simulations below test assumptions and failure handling only. Approval, terminal control and checkout protection remain unverified.

Run `node --test spikes/*.test.mjs` for all local simulations. Each test file also runs separately with `node --test`. Database and browser probes are separate commands below.

| Test | Evidence | Result and remaining check |
| --- | --- | --- |
| T1 | `spikes/t1.test.mjs` | Simulated first-answer wins, late replies and 540-second fallback. Test simultaneous terminal and board answers in both real agents. |
| T2 | `spikes/t2.test.mjs` | Simulated both example configurations. A missing shell hook or expired hook can leave an action unprotected. Test real deadlines, service loss, missing hooks and 15 minutes of sleep on disposable destinations before claiming protection. |
| T3 | `spikes/t3.test.mjs` | Simulated ten panes, duplicate matches, absent targets, control characters and an open question. No keystrokes sent. Ghostty 1.3.1 is below the planned 1.4 minimum. Verify both apps manually. |
| T4 | `node spikes/t4.mjs --restart-rancher` | Passed with PostgreSQL 18.7. Verified a Mac bind mount, changed server start time, a surviving marker and all database assertions after the full restart. |
| T5 | `spikes/t5.test.mjs` | Simulated child events with overlapping IDs and missing parents. Verify both kinds of child against real events. |
| T6 | `spikes/t6.test.mjs` | Example JSON merged twice without duplicates. Existing command order and plugin entries survived. Byte-exact undo refused concurrent edits. Still needs copied real settings, TOML and real hook execution. |
| T7 | `spikes/t7.test.mjs` | Simulated snapshot before truncation and incomplete input on disk. Verify real PreCompact order and readability in both agents. |
| T8 | `node spikes/t8.mjs` | Passed with a real database stop and SIGKILL. All 1,000 event IDs matched after duplicate replay. Repeat against production storage in step 2. |
| T9 | `make build && node spikes/t9.mjs` | Measured the preview on a fresh headless Chrome profile, with one tab. Verify the production service over a working day in step 13. |
| T10 | `spikes/t10.test.mjs` | Mock Unix socket accepted three synthetic retry messages, rejected a wrong token and skipped an open question. Real wake-up and command retry remain unverified in normal, background and permission-skipping modes. |
| T11 | `spikes/t11.test.mjs` | Simulated session list and attach argument selection. Verify background hooks, listing and attach with a real isolated session. |

## Database evidence

Rancher Desktop 1.25.0 used Moby, virtiofs and a 6 GiB VM with Kubernetes enabled. The test used an isolated directory under `spikes/out/`, an ephemeral loopback port and a temporary database password. No existing database was used.

| Full restart run | Result |
| --- | --- |
| 30 concurrent clients | All four workloads reported zero failed transactions |
| 10,500 event inserts | All stored, 95% within 15.2 ms |
| 2,100 claim attempts | Exactly 2,000 tasks claimed once each |
| 210 chain attempts | Four concurrent workers |
| 210 publication attempts | One publication |
| Container-only repeat via `make test-db` | All checks passed again, 95% of writes within 7.0 ms |

The full restart command interrupts all Rancher workloads. Use `make test-db` for routine testing. It restarts only the temporary container.

T8 initially timed out because Docker reassigned the host port. The harness now discovers the port again after every restart. It writes the batch while PostgreSQL is down, kills the loader after commit but before file deletion, then replays the same batch through the real `record_event` function. Two consecutive runs passed after the fix.

## Memory sample

T9 measured approximately 2,946 MiB on the repeat run. The preview server and test driver shared a Node process (121 MiB), Chrome used 673 MiB and the Rancher app used 264 MiB. The guest reported 1,888 MiB in use, including the 18 MiB database container and other workloads. Adding host RSS to guest usage is an estimate. It excludes some helper processes and can count shared pages more than once.

The preview loaded both sources at desktop width and passed the 375 px horizontal overflow check. The local screenshot is `spikes/out/preview.png`.

## Live verification

Use disposable personal sessions and settings copies. Record agent versions, exact outcomes and redacted evidence before enabling a capability. Verify the actual signed hook and its capabilities before any live test. External posts, pushes, real settings changes and other users' sessions are outside these probes.
