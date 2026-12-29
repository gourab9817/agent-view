# System requirements and versions

For installation, use [the operator guide](operations.md). Run `make preflight` to verify the build, signatures, PostgreSQL 18 clients, local Rancher context, Compose and image availability. It does not verify account selection, hook trust or macOS Automation permissions.

Checked on 29 December 2026. "Confirmed" means the version was seen in a release list or changelog that day. The foundation pins direct versions in `Cargo.toml` and `web/package.json`. Commit both lockfiles when changing dependencies.

## Your Mac

| Need | Requirement |
| --- | --- |
| macOS | 14 or newer (proposed minimum; check your version with `sw_vers`) |
| Memory | 16 GB or more. Rancher Desktop's virtual machine takes its own share; 2 GB for it is enough for this project |
| Disk | 20 GB free to start. The board shows the folder size |
| Disk encryption | FileVault on, because transcripts are kept |
| Ghostty | 1.4 or newer, for exact control of a pane |
| Permissions | Automation for Ghostty and Terminal, and Notifications. macOS asks the first time |
| Ports | 7420 (page) and 5433 (database), both on `127.0.0.1` only |

## Container

| Item | Version | Status | Why |
| --- | --- | --- | --- |
| Rancher Desktop | 1.25.0 | Confirmed | Do not use a version before 1.22.3: its notes mention a macOS fault that kept volume data in memory only |
| Container engine | dockerd (moby) | Setting | Gives the `docker compose` command |
| Volume mount type | virtiofs | Setting | The default on recent versions |
| Kubernetes | Off | Setting | Not needed, saves memory |
| PostgreSQL image | `postgres:18.7-trixie` | Confirmed | Version 18 keeps its files under `/var/lib/postgresql`, not `/var/lib/postgresql/data` |

PostgreSQL 19 is out, but it is new. Version 18 has every feature we use.

## Agents

| Agent | Requirement | Why |
| --- | --- | --- |
| Claude Code | 2.1.295 or newer | `onFailure: "block"` for hooks was added then. This also has the message channel (2.1.224) |
| Codex CLI | A version whose `/hooks` lists PreToolUse, PermissionRequest, SubagentStart and PreCompact | Hooks must be reviewed and trusted there after every change |

OpenCode is optional for live observer testing. The adapter tests use fixture events without an installed or signed-in OpenCode CLI. See [observer setup](hooks.md#opencode-observer).

## Backend

| Tool | Version | Status | Used for |
| --- | --- | --- | --- |
| Rust | 1.100.1 or newer stable, edition 2024 | Confirmed | Both programs. The tested version in `rust-toolchain.toml` is 1.101.0 |
| `tokio` | 1.54.2 | Confirmed | Runs the service's modules side by side. Not used in `acb-hook` |
| `axum` | 0.8.9 | Confirmed | Page, API and live stream (server-sent events are built in) |
| `sqlx` | 0.9.1, features `postgres`, `macros`, `migrate` | Confirmed | PostgreSQL driver, pool, numbered database changes, and SQL checked while building. Needs Rust 1.94 or newer |
| `serde`, `serde_json` | 1.0.230, 1.0.157 | Pinned | JSON |
| `regex-lite` | 0.1.9 | Pinned | Checkout patterns. Chosen over `regex` because it starts faster and is smaller; it has no look-around |
| `toml`, `toml_edit` | 0.9.8, 0.23.9 | Pinned | Read our settings; change your Codex settings and keep comments |
| `clap` | 4.6.10 | Pinned | Commands of `acb`. Not used in `acb-hook` |
| `tracing`, `tracing-subscriber`, `tracing-appender` | 0.1.45, 0.3.24, 0.2.6 | Pinned | Logs |
| `notify` | 9.0.1 | Pinned | Follow transcript files |
| `rust-embed` | 8.14.0 | Pinned | Put the page inside `acb` |
| `sha2`, `uuid`, `time` | 0.11.3, 1.30.0, 0.3.55 | Pinned | Fingerprints, event keys, times |
| `libc` | 0.2.192 | Pinned | Process number behind a socket, and the two macOS clocks |

That is the full list. A new dependency needs an entry in `decisions.md`.

On the Mac you also need Apple's command line tools: `xcode-select --install`.

## Page

| Tool | Version | Status | Used for |
| --- | --- | --- | --- |
| Node.js | 26 LTS (26.15.1) | Confirmed | Building only. Not needed to run the board |
| pnpm | 12.31.0 | Confirmed | Packages |
| React and React DOM | 19.3.1 | Confirmed | The page |
| TypeScript | 7.0.2 | Confirmed | 7.1 was at release-candidate stage in early December |
| Vite | 8.4.6 | Confirmed | Build |
| Tailwind CSS | 4.3.5, with `@tailwindcss/vite` | Confirmed | Styling. No `tailwind.config.js`; tokens live in CSS |
| TanStack Query | 5.109.0 | Pinned | Server data and live updates |
| TanStack Router | 1.172.1 | Pinned | Pages and links |
| TanStack Virtual | 3.15.4 | Pinned | Long timelines and transcripts |
| Radix primitives, through shadcn/ui | 1.10.1 | Pinned | Dialog, menu, tooltip, tabs. Copied into `web/src/ui`, so you own them |
| `lucide-react` | 1.96 | Confirmed | Icons |
| `@dnd-kit/react` | 0.5.4 | Pinned | Drag a card to a ticket |

## Test and quality tools

| Tool | Used for |
| --- | --- |
| `cargo test`, `cargo clippy -D warnings`, `cargo fmt --check` | Backend tests and checks |
| `cargo-deny` | Refuses libraries with known faults or the wrong licence |
| `sqlx-cli` 0.9.1 | `cargo sqlx prepare` saves the query checks into `.sqlx/` |
| `crates/testkit` | Fake agents and a fake clock: sleep, crashes and limits in milliseconds |
| `pgbench` | The 30-connection tests in `db/tests` |
| Vitest and Testing Library | Page parts |
| Playwright | Whole flows in a real browser |
| `axe-core` | Accessibility |

## Settings

The service reads `~/agent-db/config.toml`. Every value has a default.

| Key | Default | Meaning |
| --- | --- | --- |
| `http.port` | `7420` | Page address |
| `answers.hold_seconds` | `540` | How long a permission request waits for you. `0` = always use the terminal |
| `checkout.hold_seconds` | `540` | How long a draft waits before the agent is told to stop. Never above 570 |
| `notify.after_seconds` | `30` | How long an agent waits before macOS tells you |
| `notify.show_text` | `false` | Show commands and drafts in notifications |
| `context.capture` | `full` | `full`, `results` or `off`, also per folder |
| `sessions.check_seconds` | `10` | How often sessions are checked, including Claude Code's background sessions |
| `goahead.use_message_channel` | `true` | Send go-aheads through Claude Code's own channel first. `false` = always type |
| `questions.from_text` | `true` | Show plain-text questions. Phrases are in `question-phrases.toml` |
| `sleep.min_seconds` | `10` | Shorter gaps are not treated as sleep |
| `backup.keep` | `14` | Daily backups to keep |
| `disk.warn_free_gb` | `50` | Warn when the Mac has less free space |
