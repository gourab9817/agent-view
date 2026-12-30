# Database

## Checkout review and delivery

Migration 00012 adds a delivery state and timestamp on drafts, card-scoped checkout evidence, a projection of checkout exemptions, and serialized delivery claims. A crash after claiming leaves an uncertain notice after 30 seconds. Claims wait for all session questions to close. A pending connected hook has priority over a notice. Revocation changes the rule to ask, preserving its audit link.

Migration 00013 retires exemptions and unused approvals when a process changes or ends. A changed in-flight snapshot returns to held. Unresolved publications prevent repeat releases. Review notes are visible only on the caller’s own draft list through the agent command. The browser uses the authenticated Work projection. Restore a compatible backup before a downgrade that would discard review history.

## Intercepted tool calls

Migration 00011 adds drafts.hook_tool and publications.hook_call. A row lock serializes checkout by actor. The existing fingerprint and publication constraints bind approval to the reviewed content and code version. An intercepted draft cannot be edited or released through the explicit draft commands. Post-tool events correlate by actor, tool and call ID. Failures and expired attempts require manual reconciliation. The down migration refuses to remove an active checkout history.

PostgreSQL 18, schema `agentdb`, 31 original tables plus session, request and transcript extensions. `00001_init` is the tested baseline. Board, context and session behavior live in additive migrations `00002` through `00004`. The application pool uses 16 connections.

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
- **Queries:** only in `crates/store`, with `sqlx::query!` and `query_as!`. The compiler checks them against the real tables. After changing one, run `cargo sqlx prepare` and commit `.sqlx/`. Offline compilation is saved.
- Session deletion, atomic event ingest, timeline snapshots and request expiry are in `00002` through `00004`. Disposable database tests cover their current local paths.

## Size

You chose to keep everything. Transcripts will be most of it. PostgreSQL compresses long text by itself. The settings screen shows the size, and the board warns when the Mac has less than 50 GB free. If `transcript_entries` ever becomes slow, split it by month with a new migration.

## R2 storage and recovery

| Migration | Responsibility |
| --- | --- |
| 00005 | Ticket acceptance, criteria, task dependencies and output checks, role handoffs, run limits, messages, prompts, rule decisions and draft receipts |
| 00006 | Serialize concurrent selections and completions on the ticket with a transaction-scoped advisory lock |
| 00007 | File collisions, usage reported by tools, searchable history and version comparison |
| 00008 | Card warnings and stops, actor-specific reads, session stop checks, tool inventory and Git revision checks |
| 00009 | Prevent stale events from renewing expired leases. Reopen an accepted ticket on new work or criteria. |

The board passes a null actor to the store only on authenticated human operations. The socket supplies the agent number. PostgreSQL restricts each operation and checks task ownership. A claim lasts 30 minutes. Recent events renew live claims, and wake reconciliation adjusts leases and run time before agents may claim again.

Run `node tests/work.mjs` against disposable PostgreSQL to replay the ticket, contention and recovery checks. Use `node tests/work.mjs --prepare` after changing checked store queries to refresh offline metadata. Both modes create and remove their own database.

## R3 launch correlation

Migration 00010 adds a nullable launch UUID to agents and exposes it on cards. A session start carrying the preset name and UUID links the root card to a prebuilt definition. These fields are for display only. The existing session ownership checks still apply.

## Workspace storage

Migration 00014 adds conversations, conversation_turns and procedures. Each root maps to at most one conversation. A unique request UUID deduplicates submissions. The conversation lock serializes collection, pause, archive and interruption. Partial unique indexes guard one running turn per conversation and one running marked writer per checkout. Queued prompts and closed replies survive restarts. A change in session ownership, branch, folder or ticket interrupts active work and pauses the queue. A linked root cannot be deleted while it owns a conversation.

Migration 00015 adds native pickup references and receipt checks, stale target protection, direct launch restrictions and a separate queue head for paginated conversations. Automatic completion needs the same actor, a recognized direct pickup, a matching native identifier, a current timestamp and a final state. Unrelated and duplicate events cannot overwrite the result. The prior agentdb.work interface remains compatible. Both down migrations protect active or retained history.
