# Agent Control Board

A local macOS workspace for parallel engineering sessions, powered by monitored Claude Code and Codex terminals with a watch-only OpenCode section.

**Try it locally** with the [two-terminal trial](instruction/docs/operations.md#try-the-workspace-without-a-live-agent). Open Workspace for Quick Ask, separate conversations, Needs you and the Library. Choose Local simulation for an example response without a live agent. The [workspace guide](instruction/docs/workspace.md) covers terminal prompts, reviews, support drafts, isolated checkouts and handoffs. The original board is available at `/board`.

**Continuing the project?** Start with the [engineering handoff](instruction/docs/handoff.md) for the remaining work, test commands and acceptance checklist.

The local build includes session monitoring, the answer board and R2 ticket collaboration. Open **Work** on the connected board for the queue, acceptance criteria, runs, results, draft review, rules, search, comparison and catch-up.

**R3** adds **Start agent** for configured Claude Code agents and Codex profiles, plus [adapter registration](instruction/docs/architecture.md#14-adding-a-terminal-observer). Launch is off by default. See the [launch setup](instruction/docs/architecture.md#13-starting-a-session-from-the-page) and [OpenCode observer instructions](instruction/docs/hooks.md#opencode-observer).

**R1c** adds [checkout review](instruction/docs/operations.md#checkout-review). Open **Protection** to see hook status, observations and exceptions for individual agent cards. A connected approval can resume a waiting tool call. Late approvals use the delivery queue. Messaging and terminal typing are disabled by default.

**Simulation status** — R2 and R3 steps 14–22 have local test coverage. Live agent and physical sleep checks remain open. For both full adapters, recognized pre-tool actions require a matching human approval or a specific checkout exemption. See [checkout limits](instruction/docs/hooks.md#hold-a-checkout-action-pretooluse-both-agents). Keep live controls disabled and do not rely on this build to prevent external actions.

## Daily setup

Read the [operator guide](instruction/docs/operations.md) for steps 23–30. Start with `make preflight`. A human operator can review and enable login startup with `make install`. Use `make release` for a local signed archive. Live installation and week-long acceptance remain pending.

## Start here

Install the tools in [requirements](instruction/docs/requirements.md), then run these commands from the repository root.

```sh
make build
make check
make sign
make dev
```

- `make build` builds the Vite page before Cargo embeds it in `bin/acb`. Check the two binaries with `bin/acb version` and `bin/acb-hook version`.
- `make check` runs Rust tests, Clippy, formatting, cargo-deny, Vitest, the TypeScript checker and local agent simulations. It needs no database. The first build and advisory checks require network access.
- `make sign` rebuilds and verifies temporary ad hoc signatures. See the Makefile for persistent signing with `make sign SIGN_IDENTITY="ACB Local"`.
- `make dev` serves the [static card preview](http://127.0.0.1:7420/dev/cards) without the service. Stop it with Ctrl-C before starting the connected workspace.
- `make hooks` enables the repository's pre-commit check on a new clone. It refuses to override a different hooks path or existing pre-commit hook.
- `make test-db` starts an isolated PostgreSQL 18 container in local Rancher Desktop and runs the 30-connection tests. Pull `postgres:18.7-trixie` first.

See [progress](instruction/docs/progress.md) and [test evidence](instruction/docs/results.md) for the remaining live checks. The root `docs`, `config`, `db` and `deploy` links point to the original files in `instruction/`.

## Verify collaboration

Run these checks from the repository root with the local PostgreSQL image available.

```sh
make test-work
make test-storage
make test-board
make test-hook
```

The work and storage suites create disposable databases. The browser suite uses synthetic cards and a loopback API. The hook suite sends fixture input only. None needs an agent account.

See [the agent command guide](instruction/docs/agent-skill.md), [the API](instruction/docs/api.md) and [the example ticket evidence](instruction/docs/results.md). The example uses a configurable code-to-QA handoff.

## What is where

| File | Holds |
| --- | --- |
| `docs/plan.md` | Product steps 0–22 and operational steps 23–30 |
| `docs/architecture.md` | Parts, flows, security, failure behaviour |
| `docs/prd.md` | What the product must do: 73 functional and 12 other requirements |
| `docs/requirements.md` | Mac, tool and library versions, settings |
| `docs/database.md` | Tables, rules and how to change them |
| `docs/hooks.md` | What Claude Code and Codex send, and what we may answer |
| `docs/api.md` | Page API, hook socket, agent command |
| `docs/ui.md`, `docs/mockups/` | Screens, colours, parts, keyboard |
| `docs/testing.md` | Failure tests and safety tests |
| `docs/decisions.md` | Choices and reasons |
| `db/migrations/` | The database, tested |
| `db/tests/` | The 30-connection tests, ready to run on your Mac |
| `deploy/` | Compose files for Rancher Desktop |
| `config/` | Checkout list with test samples, question phrases, example hook settings |
| `instruction/CLAUDE.md`, `instruction/AGENTS.md` | Rules for Claude Code and Codex while they build this |
