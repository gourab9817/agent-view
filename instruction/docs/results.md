# Foundation evidence

29 December 2026 · macOS 26.5.2 · Apple Silicon · 48 GiB RAM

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

Use disposable personal sessions and settings copies. Record agent versions, exact outcomes and redacted evidence before enabling a capability. Live tests must never install the version-only hook. External posts, pushes, real settings changes and other users' sessions are outside these probes.
