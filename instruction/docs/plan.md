# Build plan

- [x] The [prompt-first workspace plan](workspace.md) follows step 30. Local implementation covers the front page, CLI, conversation lifecycle, isolated coding, receipts and handoff. See [results](results.md) for evidence and [handoff](handoff.md) for acceptance still pending.

**After R3** — Read [the engineering handoff](handoff.md) first. Steps 0, 2–10 and 14–22 have local implementation checks. See [operations](operations.md) for the daily setup and live gates for steps 23–30. Step 1 still needs live probes. Steps 11–13 remain partial. Live confirmation is tracked separately for every release.

The original 23 steps cover product development. Steps 23–30 cover installation and everyday operation. Record implementation evidence and live acceptance separately.

| Part | Steps | You get |
| --- | --- | --- |
| Prove it | 0-1 | Eleven answers about your Mac, before real building |
| R1a: See | 2-8 | Every agent on one page. **Start using it here** |
| R1b: Answer | 9-10 | Allow and Deny from the page |
| R1c: Check out | 11-13 | Drafts, commits and pushes wait for you. R1 done |
| R2: Work together | 14-20 | Queue, hand-offs, shared record, context search |
| R3: Conveniences | 21-22 | Start agents from the board, add other agents |
| Operational readiness | 23–30 | Installation, recovery, daily use and release evidence |

## How to run a step

1. Start a new session in this folder. `CLAUDE.md` loads by itself.
2. Paste the step's prompt.
3. Check the "Done when" list yourself. Do not accept a step because the agent says it is finished.
4. Tick the step here, note surprises in `docs/progress.md`, and commit.

If a step grows too large, split it and keep the "Done when" list.

---

## Prove it

### Step 0. Empty project that builds

- [x] Foundation built and checked. Temporary ad hoc signing verified by request. Persistent signing deferred.

**Build:** the Cargo workspace from architecture section 12, `acb` and `acb-hook` with a `version` command, `web/` with Vite and React, a `Makefile`, `rust-toolchain.toml`, and checks that run on every commit. Pin every "Pin at step 0" version from `requirements.md`.

**Done when**
- `make build` creates `bin/acb`, which contains the page, and the small `bin/acb-hook`.
- `make check` runs `cargo test`, `cargo clippy -D warnings`, `cargo fmt --check`, `cargo deny check`, the page tests and a type check, and all pass.
- A test fails if `acb-hook` gains a library that is not on its list.
- `make sign` signs both programs with ad hoc signatures for this phase. The `Makefile` explains how to opt in to a local certificate later.

> Read CLAUDE.md, docs/architecture.md sections 1 and 12, and docs/requirements.md. Do step 0 of docs/plan.md. Only the listed dependencies are allowed. Show me the output of `make build` and `make check`.

### Step 1. Eleven tests on your Mac

- [ ] Local simulations and database probes complete. Live acceptance checks remain open in [results.md](results.md).

**Build:** small throwaway programs in `spikes/`, one per test. No production code.

| Test | Question | If the answer is no |
| --- | --- | --- |
| T1 | Can a permission request be answered from outside **or** in the terminal, whichever is first? Try both agents | Set `answers.hold_seconds: 0`; the card offers Open terminal |
| T2 | Does a held action stay held after 9 minutes, when the service is killed, when the hook file is missing, and after closing the lid for 15 minutes? Try a comment and a `git push` to a test repository | Mark that action `seen`, never `blocked`, for that agent |
| T3 | Can text be typed into one exact Ghostty pane and one exact Terminal tab, matched by `tty`? | The card shows the resume command to copy |
| T4 | Does PostgreSQL 18 run with its files in an isolated Mac bind mount, survive a restart of Rancher Desktop, and pass `db/tests/run.sh` with 30 concurrent connections? | Use `compose.volume.yaml` with hourly backups |
| T5 | Do your prebuilt agents and session-made agents report a start, a stop and the right parent? | Show the session only, and say so on the card |
| T6 | Do our hooks run beside your existing hooks and plugins, and does removing ours restore the files byte for byte? | Change the installer until it does |
| T7 | Does PreCompact fire before compaction in both agents, with a readable transcript? | Save versions at the end of each turn as well |
| T8 | After `kill -9` of a test service and a stop of the database, is every event loaded exactly once? | Fix the spool design before step 2 |
| T9 | How much memory do Rancher Desktop, the database, a small service and one browser tab use together? | Decide with the number in front of you |
| T10 | Does Claude Code's message channel wake an idle session, and does the agent then repeat a held command? Try a normal session, a background one, and one that skips permission prompts | Set `goahead.use_message_channel: false`; type instead |
| T11 | Do background sessions (`claude --bg`) run our hooks, appear in `claude agents --json`, and open with `claude attach`? | Show them as Watch only |

**Done when** `docs/results.md` has an answer, the evidence and the agent versions for all eleven, and any "no" has changed `config` defaults or `decisions.md`.

**Useful before you build:** run [Agent Monitor](https://github.com/hoangsonww/Claude-Code-Agent-Monitor) for a day or two. It is free. Note in `docs/progress.md` which sessions or waiting agents it missed, so step 13 has something to compare with.

> Do step 1 of docs/plan.md, one test at a time. Read docs/hooks.md first. Work only in spikes/ and in a copy of my hook settings. Never change my real settings without showing me the difference and asking. Stop after each test and show me the evidence.

---

## R1a: See

### Step 2. Database and spool

- [x] Implementation and local checks complete. Live agent database use remains unverified.

**Covers:** N2, N3, F20

**Build:** `crates/store` with sqlx and its migrations, `acb up` and `acb down`, daily backups, the spool writer and loader, and the types in `crates/core`, including the `Clock` trait.

**Done when**
- `acb up` starts the container and brings the tables up to date on an empty or existing folder.
- Stopping the database for a minute while a test program sends 1,000 events loses none and repeats none.
- A backup can be restored into a new database, and a test proves it.
- `db/tests/run.sh` passes with 30 concurrent connections on PostgreSQL 18, and the project builds with the database stopped (`.sqlx/` is saved).

> Do step 2 of docs/plan.md. Read docs/database.md and docs/architecture.md section 8. The migration in db/migrations is tested: do not change it. Write the spool failure test before the spool.

### Step 3. Hook program and intake

- [x] Implementation and local simulations complete. Real process identity and agent hook delivery remain unverified.

**Covers:** N1, N5, N12, F1, F5, F72, F73

**Build:** `acb-hook`, the Unix socket, intake, common events, `acb serve` under launchd, the part keeper, and `crates/testkit` (fake agent, fake clock, stop points).

**Done when**
- [ ] With real sessions open, `select type, count(*) from agentdb.events group by 1` shows live events from both brands.
- [ ] 95% of 500 runs of the hook add 50 ms or less on your Mac. Synthetic hook process launch p95 was 7.02 ms.
- [ ] With the service stopped, agents work normally and events load later. A simulated service outage recovered 1,000 event IDs exactly once.
- [ ] An event sent by another session's process is refused and logged (row 24).
- [ ] One module that crashes every time leaves the others running and is named in `health.json` (row 23).
- [x] The fake clock simulates eight hours of sleep in a fast test.

> Do step 3 of docs/plan.md. Read docs/hooks.md in full. The hook must never print anything for an event that needs no decision, and must exit 0 on every internal error except a checkout action.

### Step 4. Adapters and state engine

- [x] Both adapters and local state tests complete. Recorded real events and the 40-message classifier check remain open.

**Covers:** F3, F4, F6, F28, F47, F49, F68, F69, N9

**Build:** both adapters, the state table from architecture section 2, parents and prebuilt names, final messages, resumed sessions, questions in plain text, and the not-seen mark.

**Done when**
- Recorded real events from each brand replay in tests and give the expected states.
- A session with two subagents shows three agents with the right parent.
- Unknown or broken input gives `unknown`, never a wrong state.
- On 40 real final messages that you label yourself, the text-question score finds at least 9 of 10 real questions, and at most 1 in 10 other messages is marked by mistake. Adjust `config/question-phrases.toml` until it does.

> Do step 4 of docs/plan.md. First record real hook input from both agents into crates/adapters/testdata with secrets removed, then write table tests from docs/architecture.md section 2, then the code.

### Step 5. Setup, undo and health check

- [x] Sample-file merge, repeat, cancel and byte-exact undo tests pass. Real profile copies and doctor checks remain open.

**Covers:** F50, F62, F63, N4

**Build:** `acb setup`, `acb undo`, `acb doctor`, folder exclusions.

**Done when**
- `acb setup` shows every change and waits for yes. `acb undo` restores the files byte for byte.
- Running setup twice changes nothing the second time.
- `acb doctor` finds each of these when you cause them: database stopped, hook missing, Codex hook not trusted, wrong Ghostty version, unsigned program.

> Do step 5 of docs/plan.md. My existing hooks and plugins must keep working. Merge into the existing JSON or TOML and keep the order and comments. Test on copies of my real files.

### Step 6. API, login and live stream

- [x] Local HTTP login and token checks pass. Real acb open ancestry and complete Host and Origin route coverage remain open.

**Covers:** N6, N7, N10

**Build:** everything marked R1a in `api.md`, `acb open`, and the live stream.

**Done when**
- [x] Missing login and wrong `Origin` were exercised. [ ] Direct wrong `Host` and every page route.
- `acb open` refuses to run inside a Claude Code or Codex session.
- A test fails if the program opens a connection to any other host.

> Do step 6 of docs/plan.md. Read docs/api.md and docs/architecture.md section 9. Write the refusal tests first.

### Step 7. The board page

- [x] Board and browser simulation checks pass. This does not prove live agent ingestion.

**Covers:** F2, F23, F24, F25, F48, N11

**Build:** page frame, agent view, ticket view, card, agent detail, filters and keyboard, following `ui.md` and `docs/mockups/`.

**Done when**
- Every open session appears in the right section and column within 2 seconds of a change.
- You can move through waiting cards and open one with only the keyboard.
- The page works in light and dark mode, and `axe` reports no serious problem.
- 200 cards scroll smoothly.

> Do step 7 of docs/plan.md. Read docs/ui.md and open docs/mockups/board.html. Build with recorded data first, then connect the live stream.

### Step 8. Open the terminal, check sessions, wake from sleep

- [x] Sleep-gap and unique-target simulations pass. Real terminal focus, wake recovery and background attach remain unverified.

**Covers:** F7, F51, F6, F66

**Build:** `control` (bring forward and attach only), `reconcile` with the sleep watcher and background sessions.

**Done when**
- One click brings the exact Ghostty pane or Terminal tab forward, with ten sessions open in the same folder.
- Closing a terminal moves its card to Stalled within 15 seconds, with the reason.
- After the Mac sleeps, no card shows an old state as current.
- A session started with `claude --bg` appears by itself, marked Background. **Attach** opens it, and it is not called Stalled when Claude Code stops it for being idle (row 20).

> Do step 8 of docs/plan.md. Read docs/architecture.md sections 7 and 7a. Use the results of T3 and T11 in docs/results.md. Never act on more than one match.

**Milestone: start using the board every day now.** Write down what annoys you in `docs/progress.md`.

---

## R1b: Answer

### Step 9. Allow and Deny

- [x] Synthetic Allow, Deny, terminal-first and expiry tests pass. Live agent hook delivery remains unverified.

**Covers:** F9, F10, F11, F12

**Build:** `broker`, the waiting list, the full request view, risky-command rules.

**Done when**
- Allow and Deny reach both agents, and the reason for Deny reaches the agent.
- Killing the service while a request waits returns you to the terminal prompt.
- Answering in the terminal clears the card. A late click on the page does nothing and says so.
- `rm`, force push and deploy commands must be opened before Allow appears.
- **Not a question** closes a text question and the card moves back.

> Do step 9 of docs/plan.md. Read docs/architecture.md section 3 and T1 in docs/results.md. Write a test for each failure in docs/testing.md rows 1, 5, 6 and 7 before the code.

### Step 10. Notifications, context versions and history

- [x] Local masking, snapshot, notification and timeline checks pass. Real compaction timing and macOS notifications remain unverified.

**Covers:** F13, F52, F37, F40, N8

**Build:** `notify`, `context` with masking, the agent timeline.

**Done when**
- A waiting agent notifies you once after 30 seconds, without showing the command.
- `/compact` in Claude Code creates a version such as A41.v1, and Codex does the same.
- A transcript with ten planted secrets of different kinds is saved with all ten masked.
- The timeline shows who allowed or denied what, and where.

> Do step 10 of docs/plan.md. Read docs/architecture.md section 5. Write the masking test with planted fake secrets first. No model calls anywhere.

---

## R1c: Check out

### Step 11. Hold a draft

- [ ] Partial. The shared matcher, automatic drafts, Git status and fingerprint, offline refusal, database restart and all 17 samples passed locally. Live tool names, CLI behavior and Mac reboot remain unverified. See [checkout limits](hooks.md#hold-a-checkout-action-pretooluse-both-agents).

**Covers:** F17, F18, F20, F22

**Build:** the checkout list in the hook, `checkout`, held drafts, and git drafts with the code fingerprint.

**Done when**
- The real tool names of your MCP servers are in `config/checkout-actions.toml`, taken from the events table.
- Each listed action is held in both agents, including `git commit`, `git push` and `gh pr merge`. Writing code and running tests are never held.
- Every line of `config/checkout-samples.json` matches as listed.
- The card for a commit shows the command, the branch and the changed files.
- With the service stopped, a listed action is denied, not released.
- A draft still waits after a restart of the service, the database and the Mac.

> Do step 11 of docs/plan.md. Read docs/architecture.md section 4 and docs/hooks.md. Use a test Jira ticket, a private Slack channel and a test repository that I will name. Before any test that could post for real, stop and ask me.

### Step 12. Approve, publish and protect

- [x] Review and delivery implemented locally. A held hook can continue after approval, with an exact recheck. A late notice is queued for verified messaging, unique idle terminal delivery or manual copy.
- [x] Single-card, single-action exemptions, revocation, change requests and Protection implemented. See [operations](operations.md#checkout-review).
- [x] Local checks cover stale code, open questions, repeated calls, timeout, disconnect, unknown outcomes, lost delivery, missing or changed hooks and blocked agent routes.
- [ ] Live acceptance still needs real tool names, caller identity, typed and message-channel delivery, background sessions and real receipts. Do not treat fixture evidence as live certification.

**Covers:** F19, F54, F55, F56, F57, F65, F67

**Build:** approve by fingerprint, the go-ahead (message channel, then typing, then copy), publication tracking, the protection page, one-agent exemptions.

**Done when**
- Approving an old draft makes the agent post it once, with the exact text you saw.
- Changing one character after approval holds it again. For a commit, so does editing any file (row 22).
- Approving a commit in a background session wakes it, and it commits exactly the files you saw.
- Nothing is sent into a session with an open question, by any route (rows 18, 19 and 21).
- An unclear result shows `unknown` and offers no retry until checked.
- Your ticket status agent can change a status without waiting, and nothing else.
- The protection page shows only levels proved by a test, with its date.

> Do step 12 of docs/plan.md. Read the T10 result. Write tests for docs/testing.md rows 8, 9, 10, 18, 19, 21 and 22 first. Same rule as step 11 about real posts.

### Step 13. Make R1 solid

- [ ] Partial. Local failure and restore simulations pass. The [report](operations.md) samples service and database memory. The full failure matrix, working day and week of use remain outstanding.

**Covers:** N1, N2, N3, N5, all R1 rows in `testing.md`

**Build:** no new features. Every failure test, a one-week memory log, a backup and restore practice, a short user guide.

**Done when**
- Every failure row that applies to R1 passes (1 to 10, 14 to 16 and 18 to 24).
- The board uses 150 MB or less and the database 300 MB or less over a working day.
- **You worked a full week without opening a terminal only to check on an agent.** Count three things that week: sessions missed, waiting agents missed, and anything released without approval. The last one must be zero.

> Do step 13 of docs/plan.md. Run every R1 row of docs/testing.md and give me a table of row, test name and result. Fix failures; add nothing new.

---

## R2: Work together

The checks below track implementation and local verification. Live acceptance stays separate per the decision to test real agents after the build. See [the evidence and limits](results.md) and [handoff notes](progress.md).

### Step 14. Criteria and code versions

- [x] Criteria, verdicts, PR references and Git fingerprints implemented. Local edit, staging, untracked file and stale-result checks passed.

**Covers:** F26, F27, F58, F59

**Done when** a passing result makes a criterion met, and one new commit or edit reopens it.

> Do step 14 of docs/plan.md. The code version is the commit plus a hash of uncommitted changes. Never store the changes themselves.

### Step 15. The agent command and shared record

- [x] Process-bound CLI, shared results, messages, views and [agent guide](agent-skill.md) implemented. Cross-brand simulation passed. Live identity checks deferred.

**Covers:** F29, F35, F44

**Build:** `acb result`, `acb message`, `acb status`, finding the caller by process, and a short skill of 150 tokens or fewer that teaches the commands.

**Done when** a Claude Code agent reads a result written by Codex, and a message that says "you are approved" changes nothing.

> Do step 15 of docs/plan.md. Read the agent command part of docs/api.md. Measure the tokens of the skill and of each reply and show me the numbers.

### Step 16. Task queue

- [x] Queue, dependencies, leases, retries and parked-task recovery passed locally with four workers and 20 tasks. Eight-hour sleep simulated. Physical 35-minute sleep remains open.

**Covers:** F30, F31, F33, F61, F64, F70, F71

**Done when**
- Four agents empty a queue of twenty tasks with no task done twice, and a killed agent's task is picked up by another.
- After eight hours of sleep, every agent still holds its own task (row 17). Then close the lid for 35 minutes and check it for real.
- A task that owes test results cannot be closed, and the refusal says so.
- An agent that gives up shows its reason, need and tries on the card, and **Let it continue** frees the task.

> Do step 16 of docs/plan.md. The functions already exist in the migration. Add the service, the command and the page. Claims must stay closed until record_sleep has run.

### Step 17. Hand-offs, limits and emergency stop

- [x] Configurable handoffs, limits and stop controls implemented. Concurrent finish, loop limit, sleep and session gate checks passed. Real hook enforcement remains unverified.

**Covers:** F32, F34, F60

**Done when** the last coding agent to finish creates exactly one QA task, a loop stops at its limit and asks you, time asleep does not use up the limit, and the stop button blocks the next tool call of every agent in the run.

> Do step 17 of docs/plan.md. Start from the hand-offs I use today, described in docs/my-setup.md. Test two agents finishing at the same moment.

### Step 18. Conflicts, rules and the next prompt

- [x] Conflicts, rules, quiet/grouped notifications, question inputs, draft editing and queued prompts implemented. A session collects prompts via `acb prompt take`. Live delivery remains unverified.

**Covers:** F14, F15, F16, F21, F36, F53

**Done when** two agents editing one file raise a warning on both cards, a standing rule answers a request and is logged, and a prompt from a card reaches the right session.

> Do step 18 of docs/plan.md. Claude Code questions are answered with updatedInput and an answers object, as in docs/hooks.md.

### Step 19. Search, compare and catch up

- [x] Search, version comparison, catch-up, reported tools and usage implemented. Week-old decision and bounded context checks passed.

**Covers:** F8, F38, F39, F41, F42, F43

**Done when** you can find a decision from last week by one word, compare two versions of a session, and see what changed since yesterday on one page.

> Do step 19 of docs/plan.md. An agent asking for old context gets 500 tokens or fewer unless it asks for more.

### Step 20. The example ticket

- [x] Local ABC-123 walkthrough passed with dummy agents and simulated receipts. [Twelve evidence entries](results.md) distinguish simulations from real actions. Live acceptance remains open.

**Covers:** R2 as a whole

**Done when** the twelve-step example in `prd.md` runs from start to finish with nothing copied by hand, nothing posted without approval, and no tokens used for watching.

> Do step 20 of docs/plan.md. Run the example ticket from docs/prd.md with me. Record each step and its evidence in docs/results.md.

---

## R3: Conveniences

### Step 21. Start an agent from the board

- [x] Local launcher and card correlation implemented. Simulations passed. Live Terminal, Ghostty and paid agent acceptance are deferred.

**Covers:** F45

**Done when** choosing a folder, a brand, a prebuilt agent and a prompt opens a new Ghostty or Terminal window with that session, and its card appears.

> Do step 21 of docs/plan.md. The board opens a terminal; it never runs the agent itself.

### Step 22. Another terminal agent

- [x] OpenCode observation added in the two planned folders after the registry fix. Fixture replay, service and browser checks passed. Live plugin and process verification remain open.

**Covers:** F46

**Done when** a third brand works by adding one folder under `crates/adapters/src` and one test-data folder, with no change to other modules.

> Do step 22 of docs/plan.md. If any other module needs a change, stop and explain why the adapter interface is wrong.

## Operational readiness

### Step 23. Install in one command
- [x] Check the local toolchain, Compose context, image, private paths and both signatures. Install an isolated, versioned pair and show the hook and login changes before applying them.
- [ ] Review and install on the intended profiles.

### Step 24. Start at login
- [x] Start Rancher Desktop when needed, wait for its local engine, bring up the correct database, run migrations and start the board. Exercise repeated starts and service loss.
- [ ] Verify login with Rancher initially closed.

### Step 25. Signing and permissions
- [x] Distinguish ad hoc and persistent signing. Document manual identity, Automation, notifications and hook trust.
- [ ] Verify with the owner's account before daily use.

### Step 26. Agent integration
- [x] Run isolated simulations for both full adapters, checkout and the optional observer.
- [ ] Validate real agents from multiple terminals under separate authorization.

### Step 27. Recovery
- [x] Check service crash and restart, spool recovery, backup and fresh restore.
- [ ] Record physical reboot and sleep results separately.

### Step 28. Upgrade and rollback
- [x] Switch matched binaries together, keep the previous pair, refuse settings drift and preserve data on removal. Verify restoration against disposable files.

### Step 29. Reliability
- [x] Collect bounded local memory and service samples.
- [ ] Record one full working day and seven days of missed sessions, missed waits and unauthorized releases.

### Step 30. Release and operator guide
- [x] Produce a verified build with checksums and instructions for install, daily use, recovery, upgrade and removal.
- [ ] Promote only after the live safety checks pass.
