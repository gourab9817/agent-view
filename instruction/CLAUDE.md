# Agent Control Board

A local board that shows every Claude Code and Codex agent on this Mac, lets the user answer them, and holds finished drafts, commits and pushes until approved. Two Rust programs (`acb` and the small `acb-hook`), PostgreSQL 18 in Rancher Desktop, React page.

## Read before working

| Doing | Read |
| --- | --- |
| Any step | That step in `docs/plan.md`, and the files its prompt names |
| Rust code | `docs/architecture.md` sections 1, 2 and 12 |
| Sessions, sleep, go-aheads | `docs/architecture.md` sections 4, 7 and 7a |
| Hooks | `docs/hooks.md` |
| SQL | `docs/database.md` |
| API or agent command | `docs/api.md` |
| The page | `docs/ui.md`, `docs/mockups/` |

Do not read all of `docs/` at once. `docs/prd.md` is the final word on what the product does; `docs/decisions.md` on why.

## Rules that are never broken

1. No approval by default. A timeout, crash or error never allows or publishes anything.
2. A checkout hook answers **deny** before its time limit. Codex runs the tool if a hook times out.
3. Our failure never stops an agent. A hook exits 0 with no output on any internal error, except a checkout action, which is denied.
4. No model calls. No HTTP client for any host except this Mac.
5. Unknown is shown as `unknown`. Never guess a state.
6. Agents never get an approve route, a login code or the database password.
7. Never send anything into a session that has an open question, or type without exactly one match.
8. Never change the user's real Claude Code or Codex settings without showing the difference and getting a yes.
9. Never post to a real Jira, Confluence, Slack or GitHub place in a test without asking first.
10. While building this project: show the changes and wait for a yes before every commit and every push.

## Way of working

- One plan step per session. Stop at its "Done when" list and show evidence for each line.
- Failure tests come before the code they test, with the fake agent and fake clock in `crates/testkit`.
- New dependency: ask first, then add it to `docs/decisions.md`.
- A migration that has run is never edited. Add the next number.
- If a document is wrong, say so and fix the document in the same change.
- Keep `docs/progress.md` short: what was done, what surprised us, what is next.

## Commands

`make build`, `make check`, `make test-db`, `make sign`, `make dev`. They exist after step 0.

## Style

- Rust: plain code the user can learn from. Each module starts with a short comment that says what it does. Traits in `crates/core`. No `unwrap` or `expect` outside tests, no `unsafe` outside `crates/core/src/macos.rs`, no macros of our own. Errors say what was being done. Only `crates/store` uses sqlx. Time comes from `Clock`, never from the system directly.
- `crates/hook` starts on every agent action: no async, no new library without a measurement.
- TypeScript: strict, no `any`, function components, tokens from `docs/ui.md` only.
- Text people see: short, plain English. Say what happened and what to do next.
