# Database

PostgreSQL 18, schema `agentdb`, 31 tables and 3 views. The SQL is in `db/migrations/00001_init.up.sql`; this file explains it.

## Map

```mermaid
erDiagram
    sessions ||--o{ agents : "has"
    agents ||--o{ agents : "started"
    agent_definitions ||--o{ agents : "prebuilt as"
    tickets ||--o{ sessions : "worked on in"
    tickets ||--o{ acceptance_criteria : "has"
    agents ||--o{ events : "reports"
    agents ||--o{ requests : "asks"
    agents ||--o{ drafts : "prepares"
    drafts ||--o{ publications : "released by"
    tickets ||--o{ tasks : "split into"
    chains ||--o{ tasks : "limits"
    tasks ||--o{ task_dependencies : "waits for"
    agents ||--o{ tasks : "claims"
    agents ||--o{ stops : "gives up with"
    tasks ||--o{ stops : "parked by"
    agents ||--o{ results : "publishes"
    acceptance_criteria ||--o{ results : "proved by"
    threads ||--o{ messages : "holds"
    messages ||--o{ message_recipients : "sent to"
    agents ||--o{ transcript_entries : "wrote"
    agents ||--o{ context_versions : "bookmarked as"
```

## Tables

| Group | Tables | Grows |
| --- | --- | --- |
| The work | `tickets`, `acceptance_criteria`, `repositories`, `code_versions` | Slowly |
| Who works | `sessions`, `agents`, `agent_definitions`, `session_tools`, `session_abilities` | Per session |
| What happened | `events`, `file_changes`, `token_usage` | Fast, only added to |
| Waiting for you | `requests`, `drafts`, `publications`, `rules`, `action_protection` | Per question |
| Parallel work | `tasks`, `task_dependencies`, `chains`, `results`, `handoff_rules`, `stops` | Per task |
| Talking | `threads`, `messages`, `message_recipients` | Per message |
| Context | `transcript_entries`, `context_versions` | Fastest and largest |
| Preferences and the Mac | `settings`, `excluded_paths`, `sleeps` | Fixed; one row per sleep |

## Functions the service calls

| Function | Use |
| --- | --- |
| `record_event` | Save an event and update its agent. False means it was a repeat |
| `approve_draft` | Approve only if the fingerprint is the one you saw |
| `claim_task`, `finish_task` | Take and close work. Closing is refused while the task still owes something |
| `park_task`, `resume_task` | An agent gives a task back with a reason; you free it again |
| `record_sleep` | Move task holds and run limits by the time asleep. Call it before allowing claims |
| `stop_chains` | Emergency stop |
| `record_code_version` | Note new code and mark older results out of date |
| `save_context_version` | Bookmark the context; returns a name such as `A41.v3` |

## Rules the database keeps by itself

| Rule | How |
| --- | --- |
| No release without approval | Trigger `guard_publication` |
| Changed text cancels approval | Trigger `guard_draft`, plus a check that the approved print equals the draft's |
| One live publication per draft | Unique index `one_live_publication` |
| Old passes do not count | Trigger `guard_result` and view `criteria_status` |
| No circular waiting | Trigger `guard_dependency` |
| A commit or push approval covers the code | Check on `drafts.code_version`, which is part of the fingerprint |
| A stopped agent says why, what it needs and what it tried | Checks on `stops` |
| A task holds what it promised before it closes | `finish_task` and the `task_status` view |
| A hand-off fires once | Unique `tasks.handoff_key` |

## Working with it

- **Connections:** one pool of 16 in `acb serve`. Nothing else connects.
- **Search path:** the migration sets it only for itself. The service's connection string must include `search_path=agentdb,public`. Keep `public`: sqlx creates its own `_sqlx_migrations` table there before our schema exists.
- **Transactions:** short, and never open while waiting for you. A held draft is a row, not an open transaction.
- **Changes:** never edit a migration that has run. Add the next number. Each has a `.up.sql` and a `.down.sql`, except where undoing would lose data. sqlx refuses to start if a migration that already ran was edited.
- **Backup before change:** `acb up` makes a backup before it runs a new migration.
- **Queries:** only in `crates/store`, with `sqlx::query!` and `query_as!`. The compiler checks them against the real tables. After changing one, run `cargo sqlx prepare` and commit `.sqlx/`.
- **Not built in:** deleting one session needs a function that removes its rows in the right order. Add it as `00002` in step 10, with a test.

## Size

You chose to keep everything. Transcripts will be most of it. PostgreSQL compresses long text by itself. The settings screen shows the size, and the board warns when the Mac has less than 50 GB free. If `transcript_entries` ever becomes slow, split it by month with a new migration.
