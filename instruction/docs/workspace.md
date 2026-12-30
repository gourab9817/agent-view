# Prompt-first workspace

Open Agent View with `bin/acb open` from a separate personal human terminal. Use [the trial instructions](operations.md#try-the-workspace-without-a-live-agent) for first boot or an upgrade. The previous board is at `/board`. All prompts, results and shortcuts persist in the selected local PostgreSQL instance. The board makes no direct model calls.

## Plan and status

| Area | Local implementation | Remaining acceptance |
| --- | --- | --- |
| 1 · Session history | Complete. Ticket-optional conversations, ordered queue, pin, rename, search, archive, restore | Long-running use, large histories |
| 2 · Routing and events | Complete. Human CLI, authenticated page, peer-checked pickup, progress, replies, exact native Stop correlation, event refresh | Real hook formats, channel delivery and terminal timing |
| 3 · Workspace | Complete. Quick Ask, Needs you, Library, agent family, tools, changes, outputs and handoff | Human browser walkthrough, keyboard, mobile and accessibility checks |
| 4 · Parallel work and recovery | Complete locally. Checkout reservation, human worktree command, pause, cancellation, interruption and manual recovery | Actual worktree creation, independent agents, crash during a live turn |
| 5 · Distribution | Source build and temporary signed package. Existing operator setup retained | Owner install, trusted hooks, persistent signature and daily observation |

## Daily workflow

1. Start a separate session for each ticket or independent investigation. The first sentence becomes its title. You can add a ticket later. Unsent drafts stay in page memory while switching conversations. Save them before leaving the workspace or reloading.
2. Choose **Save locally**, **Local simulation**, an available monitored root or a configured default launch. Save locally queues without contacting anyone. Simulation returns canned examples and stays separate from real agents. Connecting a real root makes the pending queue available to it. Check the folder and all queued prompts first.
3. Type freely or choose a shortcut. Press Command-Enter or use the labelled button. The Library contains `\backend review`, `\frontend review`, `\devops review`, `\security review`, `\architecture`, `\discover`, `\plan`, `\support` and `\code`. Save custom procedures without credentials. Each turn keeps a snapshot of the instructions used.
4. Keep working elsewhere. Needs you shows questions, drafts, stalled work and unread results. Open the exact agent for permissions or approval. A chat message grants no permission. Ticket work retains the task queue, runs, acceptance criteria, search, versions and drafts.
5. Session activity shows the root and its reported children, tool names, recent events and reported files. Outputs collects replies on the current page and the latest agent summaries. Inspect the handoff before copying it. A response is evidence from the agent. Review and publication remain separate.
6. Archive when no work is queued or running. Restore from History to continue with the same agent. A binding is unique and persists through archive. Use a new conversation for a different root. Multiple conversations can share a ticket.

## Examples

| Situation | Prompt | Expected outcome |
| --- | --- | --- |
| Unclear ticket | `\discover DEMO-42 Is a change needed?` | Explanation with evidence. An answer can finish the work. |
| Parallel review | `\backend review https://example.invalid/pr/12` | Findings in this session. Run another review independently. |
| Support | `\support Prepare a request to create a client` | Draft only with placeholders and missing values called out. The page has no execute button. |
| Design | `\architecture Compare the failure modes of these two approaches` | A recommendation and tradeoffs |
| Implementation | `\code Implement the approved change and test it` | One active managed coding turn per verified checkout |

Use authorized sources only. Support and review instructions express intent to a cooperating agent. They cannot sandbox a CLI, its tools or its children. Keep write tools unavailable when only a draft or investigation is wanted. Never paste tokens, cookies or real client data. Recognized secrets in human inputs are rejected. Masking is best effort. Do not run a generated command without separately checking the host, environment, identity, body and authorization.

## Terminal workflow

Run these commands from the project in a human terminal with the same ACB_HOME. Replace IDs with the values from your instance. Quoting preserves backslashes. Terminal input can be saved in shell history.

```sh
bin/acb ask --demo '\support Draft a sample client request'
bin/acb ask --ticket DEMO-42 '\discover Is a change needed?'
bin/acb chats
bin/acb chats 2
bin/acb ask --session 2 'What evidence supports that conclusion?'
```

For an authorized live test later, `bin/acb ask --agent A41 --ticket DEMO-42 'Review the design'` creates a conversation on a free root. `--coding` requests a checkout reservation even with a freeform prompt. `--start` requests a new paid window using the configured default. A launch passes the initial prompt directly and records a single launch attempt. Check the matching card, then confirm the connection for subsequent prompts. The launch UUID is only a display hint. If the start is unconfirmed, check the window before drafting another attempt.

Inside the chosen agent, use the printed turn number. These are commands for a cooperating agent in the monitored session.

```sh
acb chat take 17
acb chat update 17 --body 'Checking the tests'
acb chat reply 17 --body 'The tests passed'
```

On failure use `acb chat fail 17 --body 'Missing fixture'` instead of replying. The agent must be able to find `acb` and the intended ACB_HOME. A session can consume only its oldest waiting prompt. New questions, a paused queue, pending hook replay or another running turn block pickup. The service never sends a freeform prompt as keystrokes. Explicit replies are preferred. A final Stop can supply the reply if the same root reported a direct pickup command and matching native turn or prompt ID. Missing correlation leaves the result in activity for manual inspection. The old `acb prompt take` remains for R2 ticket messages.

## Optional configuration for later live acceptance

Launch needs the [existing trusted folder and preset setup](architecture.md#13-starting-a-session-from-the-page). A board owner can add the following to the private instance config.toml and restart. Keep both notice settings off during simulation. Choose an executable and preset already configured in the launch section.

```toml
[workspace]
messages = false
typing = false

[workspace.default]
brand = "codex"
preset = "qa"
folder = "/absolute/path/to/personal-fixture"
terminal = "Terminal"
```

A valid default adds a single start choice. A connected user can opt into an idle-agent pickup notice by enabling an appropriate verified channel or terminal. Typing also requires terminal.enabled. A notice contains the turn number and fixed instructions only. A notice alone never marks the prompt collected. Unsupported, uncertain or unacknowledged delivery needs manual inspection. The service never retries a notice automatically.

## Parallel editing and recovery

Use a separate checkout for each writer. From a trusted canonical repository root listed in launch.folders, a human can run `acb isolate DEMO-42`. This creates branch `acb/DEMO-42` from HEAD under the ignored private directory `.acb-worktrees/DEMO-42`. It leaves the parent checkout and uncommitted edits in place. Use a personal Git identity and trusted checkout hooks and filters. Review the new path with `git worktree list`. Start the agent there and connect its verified root. Do not delete a worktree containing unsaved changes. Cleanup and merging remain human decisions.

The coding reservation applies to marked turns after pickup. It cannot stop unrelated shells, unmarked prompts, subagents sharing the same process or tools that bypass the board. The board recognizes ordinary checkouts and reciprocal project-local worktree metadata. Other linked folders can be observed with unknown branch and may be refused for coding or Git checkout. Never launch a coding turn through the direct first-prompt shortcut.

- **Queued** means available for collection. Cancel before pickup. Pause prevents new pickups.
- **Running** requires a recorded pickup. Use the agent’s own stop mechanism if necessary. Confirm that work stopped before marking it interrupted. That action releases the reservation and pauses the queue.
- **Changed identity, folder, ticket, branch or session exit** pauses the bound conversation. Inspect pending prompts, branch and external effects before resuming. Reuse as draft creates an editable copy for a deliberate retry.
- **Disconnected** disables mutations. Verify the destination after reconnecting. Check `acb chats` after a lost response before repeating a CLI command.
- **No live agents** is expected in a trial. Use simulation to verify navigation, then follow [the live checklist](handoff.md) separately.
