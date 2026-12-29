# Decisions

Each entry says what was chosen, why, and what would change it. Add new ones at the end; do not rewrite old ones.

## 1. The program is written in Go (replaced by decision 14)

A hook starts a new process on every event, so start-up time decides the language. The same small hook was built twice and run 200 times on a Linux test machine:

| Version | Typical | 95% within |
| --- | --- | --- |
| Go 1.27.5 | 2.3 ms | 2.7 ms |
| Node.js 22 | 57.3 ms | 60.8 ms |

The limit is 50 ms (N1), so Node.js fails before doing any work. Go also gives one file to install and a service that uses little memory. Rust would be as fast, but is slower to build and change.

**Changes if:** the same test on your Mac gives a different answer.

## 2. PostgreSQL 18, not SQLite

Many agents write at once, and SQLite allows one writer at a time. PostgreSQL also gives `SKIP LOCKED`, which hands out tasks with no waiting. The cost is a container and more memory.

## 3. Database files live in `~/agent-db`, with a fallback

You asked for the files in your folder. PostgreSQL has had permission faults with Mac folders under Rancher Desktop, so test T4 decides:

- **Passes:** use `deploy/compose.yaml`.
- **Fails:** add `deploy/compose.volume.yaml`. Live files move to a Rancher Desktop volume, and a backup goes to your folder every hour.

## 4. Hooks report state; transcripts are only stored

Both brands document their hooks. Codex says its transcript layout may change. So state never depends on reading a transcript.

## 5. One program is the only database client

Agents and hooks talk to `acb serve`, never to PostgreSQL. This keeps the password away from agents, keeps rules in one place and needs only 16 connections. Live updates come from the service itself, not from `LISTEN/NOTIFY`, which makes busy writers wait for each other at commit.

## 6. A Unix socket for hooks, `127.0.0.1` for the page

File permissions protect the socket, and macOS can say which process is calling. The page needs a port because browsers cannot open a socket file.

## 7. Server-sent events for live updates, not WebSocket

Updates only go from server to page. Server-sent events reconnect by themselves and need no library.

## 8. Checkout denies before the time limit

Codex documents that a PreToolUse timeout or error can let the tool run. Waiting until the limit would therefore release a draft. Checkout now waits up to three seconds for a local reply. A recognized action defaults to deny until a committed release is returned. The 540-second budget applies to permission requests only.

## 9. The checkout list is checked inside the hook

If only the service knew the list, a stopped service would mean no protection. The hook and service embed the same JSON mirror of the TOML policy. A parity test checks both copies. This keeps the synchronous hook within its existing dependency budget. Rebuild both executables when the list changes.

## 10. React page built into the program

A board with live cards, dragging and long lists needs a real page library, and Claude Code Agent Monitor (MIT) is also React, so parts can be reused. The built files go inside the program, so there is nothing else to install or run.

If you copy code from Agent Monitor, keep its MIT notice in `THIRD_PARTY.md`. Do not copy code from Claude Command Center or Zoes: their licences do not allow it for a project you may open-source.

## 11. No profiles yet, but separation is ready

You did not ask for separate work and personal profiles. Everything depends on one setting, `ACB_HOME`, so a second separate copy can run later with no change to the tables.

## 12. macOS starts the service, not a terminal

A launchd agent starts `acb serve` at login and restarts it after a crash. Closing a terminal never stops it.

## 13. Two columns were added to `agents` after PRD V2

`transcript_path` and `transcript_offset` let the collector continue after a restart. The first migration in `db/migrations` is now the only correct copy of the schema.

The file is now `00001_init.up.sql` (decision 15).

## 14. All Rust, instead of Go

You chose this on 29 December 2026. The same small hook was measured in four languages, 600 runs each, on the Linux test machine:

| Language | Typical | 95% within |
| --- | --- | --- |
| Rust 1.100.1 | 1.9 ms | 2.1 ms |
| Go 1.27.5 | 3.3 ms | 3.6 ms |
| Python 3 | 27 ms | 28 ms |
| Node.js 22 | 29 ms | 33 ms |

The Rust test program had no JSON library, so the real hook may be a little slower. Node.js was measured at 61 ms in the first test and 33 ms here, so decision 1's claim that it fails the limit no longer holds; Rust and Go are still about ten times faster.

- **Good:** the fastest hook, one language, and a compiler that refuses many mistakes before the program runs.
- **Cost:** builds are slower, and you do not write Rust today. So the code stays plain: no macros of our own, no `unsafe` outside `crates/core/src/macos.rs`, and each module starts with a short comment that says what it does.

## 15. Two programs, and sqlx for the database

`acb-hook` is its own small program, because a program that also holds a web server and a database driver starts slower. `acb setup` installs both together and `acb doctor` checks that their versions match.

`sqlx` does three jobs that needed three Go tools: driver, numbered changes, and checking every query against the real tables while building. Its files are named `00001_init.up.sql` and `00001_init.down.sql`.

Settings are TOML, not YAML, because Codex already uses TOML and one reader is enough.

## 16. Commits, pushes and merges wait for checkout

You chose commits and pushes. Merging a pull request was added with them, because `gh pr merge` changes the main branch and would go around the push rule. Remove `github.pr_merge` from `config/checkout-actions.toml` if you do not want it.

The approval includes the code (current commit plus a hash of all uncommitted changes). This is strict on purpose: what is committed is what you saw. It means coding agents stop at every commit. If that is too slow, exempt one agent for `git.commit` and keep `git.push`.

**Changes if:** you exempt most agents within the first two weeks. Then commits should not wait by default.

## 17. PostgreSQL stays

Lightcycle, Zoes and Agent Monitor use SQLite, which is lighter. Only our service writes to the database, so SQLite would also work. You kept PostgreSQL, and the schema is already tested on it.

## 18. Ideas taken from other tools

Read on 29 December 2026, from their source code and documents. Ideas only; no code was copied.

| From | Taken |
| --- | --- |
| Lightcycle | Sleep does not count; an agent that stops says why; tasks state what they need and leave; failures of one part are contained; crash tests with a fake clock |
| Zoes | Nothing is sent while a question is open; control characters removed; caller taken from macOS; "not seen yet" |
| Claude Command Center | Questions found in plain text |
| Claude Code Agent View | Background sessions, `claude agents --json`, `claude attach` |

Licences: Agent Monitor is MIT. Zoes and Command Center are restricted. Lightcycle has no licence file, so treat its code as not reusable.

## 19. Claude Code's message channel first, typing second

It reaches background sessions, needs no window and cannot hit the wrong pane. The channel is documented, but the exact message format is not: it was found in public bug reports and tools. So it may change without notice, and typing stays as the fallback. Test T10 decides.

## 20. Foundation build and signing

The root paths for docs, configuration, database scripts and deployment link to their original directories in `instruction/`. This keeps each migration and plan in one place. Cargo locks the planned optional libraries without adding them to the small hook. The existing dependency list includes `notify`, so its CC0-1.0 license exception applies only to that crate.

The current build uses temporary ad hoc signatures at the owner's request. Persistent signing with a dedicated identity is deferred until the owner creates it. Repeated ad hoc builds can trigger new macOS permission requests.

## 21. Unverified agent capabilities stay off

Step 1 uses simulated agents. Until T1–T3 and T5–T7 pass live, leave permission questions in the terminal, show checkout protection as untested, and offer copy only for terminal actions. Leave message delivery off and background sessions watch-only until T10 and T11 pass. The version-only binaries do not install hooks or advertise any of those abilities.

The example settings have no fail-closed guarantee for missing shell hooks. The [Codex reference](https://developers.openai.com/codex/hooks/) warns that timeout or malformed output can permit execution. Review the [Claude Code reference](https://code.claude.com/docs/en/hooks) and test the actual settings before raising protection levels.

## 22. Disposable PostgreSQL tests

Use a temporary project-local bind mount for a 30-client benchmark. A full Rancher Desktop restart preserved the marker. The application can keep its planned 16-connection pool. Re-read the mapped port whenever the test database restarts.

## 23. Ship observe and answer code with unverified controls disabled

The hook observes only after its real parent process is verified. Permission hold defaults to zero, terminal and background control are off, and checkout remains explicitly untested. The board calls capabilities untested until a local configuration opts in. Synthetic tests cover the flow, but the live agent versions and exact hook timing have not been proved. Enable a capability only after its isolated live check.

## 24. Store private transcript versions under the board data directory

Transcript reads require a configured absolute root and a canonical path inside it. Setup supplies profile-specific transcript roots for later manual activation. Until setup and live profiles are verified, the private board data directory is the default root. Missing or partial compaction input creates an incomplete snapshot marker and is retried from the last safe byte offset.

## 25. Reuse locked dependencies and keep R2 local

Use the approved direct dependency on futures-util 0.3.34 for the Axum event stream and the workspace SHA-256 implementation for Git versions. Hash HEAD, index entries and working changes locally. Store the version identifier without copying file contents. Use configurable role handoffs. The example uses code to QA because no personal handoff description was supplied.

Use a process-verified Unix socket for cooperative agent commands. Only the page can approve a draft. A release and its external receipt are separate records so a lost response cannot silently cause a second release. Remote integrations and terminal injection stay off during simulations.

## 26. Make terminal identity and sections follow the adapter

Step 22 exposed multiple lists of supported brands. Compile the identity table from the adapter folders and return labels with the board response. This avoids loading extensions on every hook call. Newly registered brands are observation-only. Their host supplies a small event bridge and the same test-data layout as other observers. Do not register a shared runtime such as node or bun as an agent identity.
