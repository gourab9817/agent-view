# Agent control board: product requirements, V3

Version 3 · 29 December 2026 · Gourab Choudhury

## Problem

One developer now supervises many coding agents at once, and nothing shows which agent needs them next. The work spans several sub-products, repositories, tickets and pull requests. Agents run in Claude Code and Codex, spread over many Terminal and Ghostty windows.

- **Blocked agents go unnoticed.** An agent waiting for an Allow, an answer or the next prompt looks the same as one that is working, until you open its window.
- **Finished drafts wait silently.** An agent that has drafted a comment or a document should hold it until you look, but nothing tells you it is ready.
- **One ticket fans out.** A ticket with three acceptance criteria may have several agents, in one terminal or many, with no view that groups them.
- **You carry results by hand.** Output from the coding agents is copied to a QA or review agent, which sits idle until you do it.
- **Agents come from three places.** Some are sessions you start, some are your prebuilt agents (backend review, requirements, code generation), and some are spawned by a session itself.
- **Context disappears.** When a session compacts its context, there is no numbered copy of what it knew before.

The product is a local board for one person. It shows every agent in every terminal, sorts them by who needs you, and lets you answer from the board. A local database gives agents a shared place to queue work, pass results and keep past context. It must add close to zero token cost.

## What the board can control

A click on Allow can reach the agent in both Claude Code and Codex, so a Jira-style board is possible. Both support hooks: small commands the agent runs at set moments, whose reply can allow or deny an action. Hooks work with your normal login, so the board needs no API key.

| From the board | Claude Code | Codex |
| --- | --- | --- |
| See sessions and subagents | Yes | Yes |
| Allow or deny a request | [Yes](https://code.claude.com/docs/en/hooks) | [Yes](https://learn.chatgpt.com/docs/hooks.md) |
| Hold a comment, save or publish until you approve | Yes; needs a test | Yes; needs a test |
| Save the full context before it is compacted | Yes | Yes |
| Answer a multiple-choice question | [Yes](https://code.claude.com/docs/en/hooks) | Not confirmed |
| Send a go-ahead or the next prompt | Through its own [message channel](https://code.claude.com/docs/en/cross-session-messaging.md), or typed into its terminal; needs a test | Typed into its terminal |
| See background sessions, which have no window | [Yes](https://code.claude.com/docs/en/agent-view) | No such list |
| Open the right terminal | Yes | Yes |

Where an action cannot be sent, the card shows **Open terminal** instead of a button that might fail.

Five limits shape the requirements:

- **Answers have a time limit.** Both agents wait 10 minutes for a hook by default. A request left longer must return to the terminal prompt, and a draft left longer must stay held.
- **Terminal and board may compete.** Claude Code's documentation does not say whether its own prompt stays usable while a hook waits. This is the first thing to test.
- **Codex asks for trust.** It skips new or changed hooks until you review them, so each board update that changes a hook needs one approval.
- **Typing must reach the right window.** Ghostty can be [controlled by script](https://ghostty.org/docs/features/applescript), and a [guide tested on version 1.4](https://flaviocopes.com/ghostty-applescript/) shows text sent to one exact pane. Apple's Terminal needs its own test. Without an exact match, the board must not type anything.
- **A message is not your consent.** Claude Code tells an agent that a message from outside can never approve anything. The board's go-ahead only says "try again"; the checkout step still decides.

### The board says what it can really do

Every session shows one of three labels, based on what was tested for that agent and terminal:

- **You can answer here:** Allow, Deny and checkout work from the board.
- **Open the terminal:** the board shows the request, but you answer in the terminal.
- **Watch only:** the board shows status and nothing else.

Each outside action, such as a Jira comment, also shows how well checkout covers it for each agent brand.

| Protection | Meaning |
| --- | --- |
| Blocked | The action cannot happen until you approve it |
| Only seen | The board records the action but cannot stop it |
| Not detected | The board would not notice the action |
| Not tested | Treated as unprotected until a test proves otherwise |

## Existing tools

The board gets its own core and borrows the best ideas from five tools. Their source code and documents were read on 29 December 2026; none was run. None of them holds a finished comment, message, commit or push until you approve that exact content.

| Tool | Taken from it | Gap for you | Licence |
| --- | --- | --- | --- |
| [Claude Code Agent View](https://code.claude.com/docs/en/agent-view) | Background sessions and their list; attach to a session | Sessions you open with plain `claude` stay hidden until sent to the background; subagents get no row; no Codex | Built in |
| [Lightcycle](https://github.com/kenmclennan/lightcycle) | Sleep does not count; stopped agents say why; tasks state what they need and leave; one failing part does not stop the rest; crash tests with a fake clock | Runs only the Claude workers it starts itself | No licence file found |
| [Zoes](https://github.com/usezoes/zoes) | Nothing is sent while a question is open; the caller is taken from macOS; finished but not seen | Manages the terminals it opens, not your own Ghostty windows | Restricted |
| [Claude Command Center](https://github.com/shaihi/claude-command-center) | Finding questions in plain text; it reports that 7 or 8 of 14 sessions needed a person while the official signals showed none | For Ghostty it brings only the app forward, not the exact pane | Non-commercial |
| [Agent Monitor](https://github.com/hoangsonww/Claude-Code-Agent-Monitor) | Both agents on one board, with subagents | Its hook only watches; it cannot hold anything | MIT |

Code may be reused only from Agent Monitor. The others supply ideas.

## Board columns

The board is one page in your local browser, with a section for Claude Code and a section for Codex. Each section has the same seven columns, and cards move on their own as agents report events.

```mermaid
stateDiagram-v2
    direction LR
    state "Waiting for response" as WR
    state "In review" as IR
    state "Waiting for checkout" as WC
    [*] --> Queued
    Queued --> Working
    Working --> WR: asks
    WR --> Working: you answer
    Working --> IR
    IR --> WC
    Working --> WC: no review step
    IR --> Working: changes requested
    WC --> Working: changes requested
    WC --> Done: you approve
    Working --> Stalled: closed, failed, unknown or out of quota
```

| Column | Meaning |
| --- | --- |
| Queued | Not started, or waiting on another agent |
| Working | Agent running, with a timer on the card |
| Waiting for response | Permission, question or next prompt |
| In review | A review or QA agent is checking it |
| Waiting for checkout | Work is drafted; nothing is posted |
| Done | You approved it |
| Stalled | Closed, failed, unknown or out of quota |

- **Waiting for checkout means finished and drafted, but not released.** The agent has done its work and holds it before commenting, saving, publishing, sending, committing or pushing anything. The card shows the draft and where it would go.
- **Finished is not the same as seen.** A card you have not opened since its agent finished carries a **New** mark. Only accepting it moves it to Done.
- **Review is optional.** Work with no review step goes straight from Working to Waiting for checkout.
- **Two views, same cards.** The agent view groups sessions by section, with their agents inside. The ticket view groups the same agents by ticket and acceptance criterion.
- **A ticket shows its most urgent agent.** If one of three agents is blocked, the ticket sits in Waiting for response.
- **Only you, or a rule you write, moves a card to Done.** An agent started by a session hands its work back to that session, so only the session's card waits for you.
- **Dragging never pretends.** Dragging a card records your decision or starts a hand-off. It cannot make a blocked agent run.

### Three facts behind every card

An agent can be finished, in review and waiting for your checkout at the same time. The board therefore keeps three separate facts, and works out the column from them.

| Fact | Possible values |
| --- | --- |
| What the agent is doing | Queued, working, waiting, idle, finished, failed, stopped, disconnected, unknown |
| Stage of the work | Research, planning, coding, testing, review, writing |
| What it needs from you | Nothing, an answer, a checkout, or a check on a failed or unclear publish |

What an agent needs from you always decides the column first. A state the board cannot confirm is shown as Unknown, never guessed.

## Functional requirements

R1 lets you see every agent, answer it and check out its work. R2 connects agents to each other, and R3 adds conveniences. To change a release, edit its Release column.

### See every agent

| ID | Requirement | Release |
| --- | --- | --- |
| F1 | Any Claude Code or Codex session you start in Terminal or Ghostty appears by itself after a one-time setup | R1 |
| F2 | Claude Code and Codex each have their own section, listing sessions, their agents and each agent's status | R1 |
| F3 | Agents appear under the session that started them, marked as one of your prebuilt agents (by name) or created by the session | R1 |
| F4 | Each card shows ticket, repository, branch, model, current action and time in column | R1 |
| F5 | Sessions started while the board was closed are picked up when it opens | R1 |
| F6 | A closed terminal, crash or used-up quota moves the card to Stalled, with the reason | R1 |
| F7 | One click brings the exact terminal window or tab to the front | R1 |
| F8 | Each session lists its connected MCP servers, plugins and skills | R2 |
| F47 | Each card shows three separate facts: what the agent is doing, the stage of the work, and what it needs from you | R1 |
| F48 | Each session shows whether you can answer it, only open its terminal, or only watch it; an unconfirmed state shows as Unknown | R1 |
| F49 | A resumed session keeps its earlier history, and one session never appears twice | R1 |
| F50 | Folders you exclude are never watched or stored | R1 |
| F51 | When the Mac wakes from sleep, every session is checked again before its state is shown | R1 |
| F66 | Claude Code background sessions appear by themselves, marked Background, and open with one click | R1 |
| F69 | Work that finished, failed or stopped is marked New until you open it, separately from Done | R1 |
| F73 | The board takes the identity of an agent from macOS, so one agent cannot report or act as another | R1 |

### Answer agents

| ID | Requirement | Release |
| --- | --- | --- |
| F9 | Waiting for response lists every request, longest wait first, with the full command and folder | R1 |
| F10 | Allow once, or Deny with a reason; commands that delete, push or deploy must be opened first | R1 |
| F11 | If the board is closed, fails or times out, a permission request returns to the terminal prompt; nothing is ever allowed by default | R1 |
| F12 | Answering in the terminal clears the card on the board | R1 |
| F13 | A macOS notification appears when an agent has waited longer than a time you set | R1 |
| F14 | Answer multiple-choice questions and approve plans, for Claude Code | R2 |
| F15 | Send the next prompt from the card into that session | R2 |
| F16 | Standing rules you write, such as "always allow the test command in this repository" or "never allow a force push" | R2 |
| F52 | Notifications hide commands and draft text unless you choose to show them | R1 |
| F53 | Quiet hours, and grouping of several alerts into one | R2 |
| F65 | Nothing is sent or typed into a session while it has an open question, and hidden control characters are always removed | R1 |
| F67 | Go-aheads and prompts reach Claude Code through its own message channel; typing is the second choice and copying the last | R1 |
| F68 | A question written in plain text, such as "paused for your review", also shows as Waiting for response, and you can mark it as not a question; no model is used | R1 |

### Check out finished work

| ID | Requirement | Release |
| --- | --- | --- |
| F17 | A finished draft moves to Waiting for checkout, showing the draft and where it would go | R1 |
| F18 | These wait for your approval, even if the agent is normally allowed to do them: Jira comments and status changes, Confluence comments and pages, opening, reviewing or commenting on a pull request, Slack messages, emails, saving files outside the project folder, every git commit and push, and merging a pull request | R1 |
| F19 | Approve, ask for changes with a note, or discard | R1 |
| F20 | A draft can wait for days and never approves itself, even if the board or database stops | R1 |
| F21 | Edit the draft on the card before approving, for Claude Code | R2 |
| F22 | Work inside the project never waits for checkout, for any agent: planning, research, writing code, running tests and reviewing. Commits and pushes do wait | R1 |
| F54 | Approval covers only the exact text and destination you saw; any change cancels it and the draft waits again. For a commit or push it also covers the code: one edited file cancels it | R1 |
| F55 | Approved and published are tracked separately; a failed try can be repeated, an unclear one must be checked first, and the same approved draft is never deliberately posted twice | R1 |
| F56 | One page lists every outside action per agent brand as Blocked, Only seen, Not detected or Not tested | R1 |
| F57 | You can let one named agent skip checkout for one action, such as your ticket status agent changing a status, or a trusted agent committing | R1 |

### Organise work by ticket

| ID | Requirement | Release |
| --- | --- | --- |
| F23 | Group agents by ticket across repositories, terminals and both agent brands | R1 |
| F24 | Recognise the ticket number in the branch, folder or prompt text, without contacting Jira; drag to correct it | R1 |
| F25 | Cards can exist without a repository or pull request, for research and status work | R1 |
| F26 | Split a ticket into acceptance criteria and show which agent covers each | R2 |
| F27 | Show the pull request link and review verdict that the session's own agents report | R2 |
| F58 | A criterion counts as met only when a passing result covers the current code; it reopens when that code changes | R2 |

### Let agents work together

| ID | Requirement | Release |
| --- | --- | --- |
| F28 | Save each agent's final message as its summary, with no extra model call | R1 |
| F29 | Agents read and write a shared record: result, files changed, tests run, open questions | R2 |
| F30 | A task queue: an agent claims a task, no task is claimed twice, and a failed task returns to the queue | R2 |
| F31 | Tasks on a ticket run side by side or in order, as you choose | R2 |
| F32 | Hand-off rules, such as "when all coding agents on this ticket finish, send their results to the QA agent" | R2 |
| F33 | A queued card names the agents it is waiting for | R2 |
| F34 | Every automatic run has limits on steps, retries, total time and agents working at once | R2 |
| F35 | A message from another agent is information; it can never grant a permission or approve a checkout | R2 |
| F36 | Warn when two running agents change the same file or branch | R2 |
| F59 | Every test or review result names the code version it is about, and is marked out of date when that code changes | R2 |
| F60 | An emergency stop for one run or all runs: no new task starts, and running agents are refused their next action | R2 |
| F61 | Tasks that would wait for each other in a circle are refused | R2 |
| F64 | Time the Mac is asleep never costs an agent its task and never uses up a run's time limit | R2 |
| F70 | An agent that stops on a task must say why, what it needs from you and what it already tried; the task waits until you let it continue | R2 |
| F71 | Each task lists what it needs and what it must leave; it does not start without the first and does not close without the second | R2 |

### Keep the context and look back

| ID | Requirement | Release |
| --- | --- | --- |
| F37 | Before a session compacts its context, save the full transcript as a numbered version of that session | R1 |
| F38 | Open any version of a session and compare it with another | R2 |
| F39 | An agent can fetch one part of an old version by its reference (session and version number) | R2 |
| F40 | A timeline per agent, with a log of what was allowed, denied and checked out | R1 |
| F41 | A catch-up view of everything that changed since you last looked | R2 |
| F42 | Search summaries and context versions by ticket, repository, agent or words | R2 |
| F43 | Token use per agent and ticket, read from the agents' own records | R2 |
| F44 | Every view is available to AI agents as short, structured text from one command | R2 |
| F45 | Start an agent from the board, choosing one of your prebuilt agents | R3 |
| F46 | Add a section for another terminal-based agent | R3 |

### Install and maintain

| ID | Requirement | Release |
| --- | --- | --- |
| F62 | Setup shows every hook change before making it, keeps a copy of your old settings, and can undo the change | R1 |
| F63 | A health check shows what works, what is broken and what is untested for each agent, terminal and the database, with the fix; it also runs after an agent updates | R1 |
| F72 | If one part of the board fails, the others keep working; a part that fails three times in a row is named on the board | R1 |

## Database design

Everything is stored in one PostgreSQL 18 database with 31 tables, run as a container in Rancher Desktop. PostgreSQL handles many writers at once and gives each task to exactly one agent.

```mermaid
flowchart TB
    W["<b>What the work is</b><br/>tickets, acceptance_criteria,<br/>repositories, code_versions"] --- A
    S["<b>Who is working</b><br/>sessions, agent_definitions,<br/>session_tools, session_abilities"] --- A
    H["<b>What happened</b><br/>events, file_changes,<br/>token_usage"] --- A
    A["<b>agents</b><br/>one row per card"]
    A --- P["<b>Parallel and queued work</b><br/>tasks, task_dependencies,<br/>chains, results, handoff_rules,<br/>stops"]
    A --- T["<b>Agents talking</b><br/>threads, messages,<br/>message_recipients"]
    A --- Q["<b>What waits for you</b><br/>requests, drafts, publications,<br/>rules, action_protection"]
    A --- C["<b>Session and agent context</b><br/>transcript_entries,<br/>context_versions"]
```

### What each part stores

| Need | Tables | How it works |
| --- | --- | --- |
| Sessions and agents | `sessions`, `agents`, `agent_definitions`, `session_tools`, `session_abilities` | One row per terminal session and one per agent. Each agent points to the agent that started it. A session's abilities decide which buttons appear |
| Tickets and code | `tickets`, `acceptance_criteria`, `repositories`, `code_versions` | The ticket number is plain text; nothing is fetched from Jira. The newest code seen on each branch is noted |
| Session and agent context | `transcript_entries`, `context_versions` | Each transcript line is stored once. A version is a numbered bookmark over those lines |
| Agents talking | `threads`, `messages`, `message_recipients` | One message can go to many agents, and each has its own read mark. Messages link to results instead of pasting them |
| Agents working in parallel | `tasks`, `task_dependencies`, `chains`, `results`, `handoff_rules`, `stops` | Tasks with no dependency run side by side; the others wait for the tasks they name. A chain is one automatic run with its limits. A stop holds an agent's reason for giving up |
| Waiting for you | `requests`, `drafts`, `publications`, `rules`, `action_protection` | Approval is tied to a fingerprint of the exact draft. Each try at publishing is its own row |
| History | `events`, `file_changes`, `token_usage` | Added to, never changed |
| Preferences and the Mac | `settings`, `excluded_paths`, `sleeps` | Quiet hours, alert times, folders to ignore, and when the Mac slept |

Three views do the thinking for the screen. `board` works out each card's column from the three facts, `criteria_status` decides whether a criterion is met, and `task_status` lists what a task still needs and owes.

### Rules the database enforces itself

These hold even if the board has a bug, because the database refuses anything that breaks them.

- **No release without approval.** A draft that is not approved cannot be published.
- **No approval of changed text.** Changing a draft's text or destination cancels its approval.
- **No second post.** A new try is possible only after the last one is confirmed as failed.
- **No old passes.** A result about older code never counts towards a criterion.
- **No circular waiting.** A dependency that would close a circle is refused.
- **No commit of changed code.** Approval of a commit or push covers the code you saw.
- **No unfinished hand-over.** A task that still owes something cannot be closed, and an agent cannot stop without a reason.
- **No run past its limits.** A run that is stopped, out of time, out of steps or at its agent limit gets no new tasks.

### How many agents write at once

- **Each agent writes its own rows.** Agents add new rows instead of editing shared ones, so they do not wait for each other.
- **Two agents never get the same task.** Claiming a task skips any task another agent is taking at that moment.
- **A lost agent does not block work.** Its task is freed after 30 minutes of silence, not counting time the Mac was asleep. If another agent then takes the task, the first one can no longer close it.
- **Repeats and late arrivals are safe.** Every event has its own key, so a repeat is ignored and a late event never moves a card backwards.
- **A hand-off fires once,** even if two coding agents finish at the same moment.

The schema was run on a PostgreSQL 16 test server with 50 connections working together. The PostgreSQL 18 benchmark on your Mac uses 30 concurrent connections. The application target remains 50 agents sharing the connection pool.

| Test with 50 connections | Result |
| --- | --- |
| 10,000 events written | All stored; 95% of writes done within 19 ms |
| 2,000 tasks claimed | Each claimed exactly once |
| 200 tries to publish one approved draft | Published once |
| 200 claims on a run limited to 4 agents | Never more than 4 at work |

### How context versions work

Each version has a short reference, such as **A41.v3** for agent 41, version 3. A version is saved before every compaction, when a session ends, and whenever you ask. The versions of a session's main agent are the session's own history. Because a version only marks a range of lines, keeping every version costs almost no extra space.

### Where the files live

The folder is `~/agent-db`, in your home folder on the Mac.

| Inside `~/agent-db` | Purpose |
| --- | --- |
| `postgres/` | The live database files |
| `spool/` | Events saved while the container is stopped, loaded when it returns |
| `backups/` | One automatic backup a day |
| `compose.yaml` | The container settings; the database accepts connections from this Mac only |
| `hook-backups/` | Copies of your Claude Code and Codex settings from before each change, used to undo it |

PostgreSQL has a [known permission problem](https://dev.to/saurabhnemade/rancher-desktop-on-mac-45d0) with Mac folders in Rancher Desktop. If the test on your Mac fails, the live files move to a storage volume managed by Rancher Desktop. An hourly backup then goes to `~/agent-db/backups`. The tables stay the same either way.

Agents reach the database through one command and never hold its password, so a mistaken agent cannot wipe the tables.

Every column, limit and function is in `db/migrations/00001_init.up.sql`, explained in `database.md`.

## Token budget

Watching, sorting, summarising, approving and saving context must use zero extra tokens. Hooks report events directly, transcripts are copied as files, and agents hand over their final message, so no model needs to read anything.

| Activity | Budget |
| --- | --- |
| Monitoring, column changes, approvals, notifications, saved summaries, context versions | 0 tokens |
| Go-ahead after a draft has waited longer than the hook allows | One short prompt to that session |
| Instructions that teach an agent to use the shared record and queue | 150 tokens or fewer per session, only on tickets that use them |
| Reading one hand-off or one part of an old context version | 500 tokens or fewer, never a full transcript |
| Optional small-model help, such as merging several long summaries | Off by default; Haiku class only, with a daily cap you set |

- **No API key, ever.** Optional model help runs through an agent you are already logged in to, and counts against that plan.
- **A command, not a large toolset.** Agents reach the board through one short command, because tool descriptions loaded into every session cost tokens.
- **The cost is visible.** The board shows its own token use beside the agents' use.

## Non-functional requirements

The board must be light enough to forget and must never slow or stop an agent. The numbers are proposed targets for you to confirm.

| ID | Area | Requirement |
| --- | --- | --- |
| N1 | Speed | An event shows on the board within 2 seconds; each hook adds 50 ms or less, except while waiting for your answer |
| N2 | Parallel writing | 50 agents can write at once; 95% of writes finish within 50 ms and none is lost |
| N3 | Weight | 150 MB of memory or less for the board and 300 MB or less for the database; the container app adds its own on a Mac |
| N4 | Setup | One command starts the board and database, and one removes them, leaving your existing hooks and data folder untouched |
| N5 | Independence | Stopping the board or database never stops an agent; saved events survive a restart |
| N6 | No company connections | The software never contacts Jira, Confluence, GitHub, Slack or any other service, to read or to write. Only agents inside your sessions do, with the access they already have |
| N7 | Security | Board and database are reachable only from your own Mac, with a login token so another program or web page cannot click Allow |
| N8 | Privacy | Nothing leaves the machine; passwords and keys are masked before saving; everything is kept until you delete it, one session at a time or all at once |
| N9 | Adding agents | Each agent brand is a separate adapter, so a new one needs no change to the board |
| N10 | AI-friendly | Documented, versioned data format; the command returns short structured text |
| N11 | Usability | Allow, Deny, checkout and moving between waiting cards all work from the keyboard |
| N12 | Tested failures | Sleep, crashes, lost agents and expired limits are tested on every change, with a fake clock and fake agents |

## When things go wrong

A failure must never approve something, post something twice or stop an agent. Each row below becomes a test.

| What happens | What must follow |
| --- | --- |
| The board is closed or crashes | Agents keep running; permission requests return to the terminal; held drafts stay held |
| The database stops | Events are saved to a file and loaded later; the board says it is running on limited information |
| The Mac sleeps or restarts | Every session is checked again; anything unconfirmed shows as Unknown |
| An agent crashes or its terminal closes | The card moves to Stalled with the reason; its drafts stay available |
| An agent runs out of quota | The card moves to Stalled and shows the limit |
| You answer in the terminal first | The board's request is cleared and can no longer be answered |
| A request expires before you answer | It is marked expired; a late click does nothing |
| A draft changes after you approve it | The approval is cancelled and the draft waits again |
| Publishing fails | The card returns to Waiting for checkout with the error, and you can try again |
| It is unclear whether publishing worked | No retry until you or the agent checks the destination |
| Code changes after QA passes | The pass is marked out of date and the criterion reopens |
| Two agents claim the same task | One gets it; the other is given a different task or none |
| The Mac sleeps while agents hold tasks | Each agent keeps its task and each run keeps its remaining time |
| You approve a draft while its session has an open question | Nothing is sent until the question is closed |
| A file changes after you approve a commit | The approval is cancelled and the commit waits again |
| One part of the board keeps failing | The rest works; the board names the part |
| Agents keep handing work back and forth | The run stops at its limit and asks you |
| Two sessions look like the target for a prompt | Nothing is typed; the card offers Open terminal |
| An agent update changes its hooks | The health check reports it, and affected buttons are hidden until tested |
| Context cannot be fully saved | The version is still kept and marked incomplete |

## Example: one ticket from start to finish

This example is the acceptance test for R2. Ticket ABC-123 has three criteria: a backend change, a frontend change, and a test of both together.

1. You start Claude Code in Ghostty on a branch named after the ticket. The session appears on the board under ABC-123.
2. Your requirements agent records the three criteria. The board shows it as a prebuilt agent under that session.
3. A Claude Code backend agent starts on the first criterion, and you start Codex in Terminal for the second.
4. The backend agent asks to run a command. Its card moves to Waiting for response, and you allow it from the board.
5. Both agents finish. Each commit waits for your checkout with its changed files. You approve them, and each agent saves its result with the code version it covers.
6. The hand-off rule creates one QA task. The QA agent reads both short results instead of two full transcripts.
7. QA finds a frontend bug. That criterion stays open, and the Codex agent gets the finding.
8. Codex fixes it and you approve the commit. The code has changed, so earlier passes on that branch are marked out of date and QA runs again.
9. All three criteria pass on the current code. The review agent drafts a pull request comment.
10. The draft waits in Waiting for checkout. You change one line, which gives the draft a new fingerprint, and approve that version.
11. The review agent posts it once, and the board records the link.
12. You accept the ticket, and its card moves to Done.

The test passes if you copied nothing by hand, nothing was posted without approval, and watching the agents used no tokens.

## Releases

Eleven small tests come first, because their results decide which buttons the board can have.

1. **Tests before building.** Confirm on your Mac that:
   - a Claude Code or Codex request can be answered from either the board or the terminal, whichever comes first;
   - a held draft stays held in both agents after the hook's time limit, and when the board is closed;
   - a prompt reaches the exact Ghostty pane or Terminal tab, and nothing is typed when there is no match;
   - PostgreSQL 18 runs reliably in Rancher Desktop with its files in `~/agent-db`, and the 30-connection database tests pass;
   - prebuilt agents and agents started by a session appear under the right parent;
   - the board's hooks work beside your existing hooks and plugins, and removing them restores your settings;
   - context is saved before compaction in both Claude Code and Codex;
   - nothing is lost or repeated when the board or database is stopped by force;
   - Claude Code's message channel wakes a session and the agent then repeats the held action;
   - background sessions run the board's hooks, appear in Claude Code's list and can be attached;
   - total memory is acceptable with Rancher Desktop, the database, the board and the browser page counted together.
2. **R1: see, answer and check out.** Both sections, Allow and Deny, checkout, database and context versions. Ready when you work a full week without opening a terminal just to check on an agent.
3. **R2: work together.** Acceptance criteria, shared record, task queue and hand-off rules. Ready when the example ticket above runs from start to finish.
4. **R3: conveniences.** Starting agents from the board and adding other terminal-based agents.

R1 now holds 42 of the 73 requirements, so it is built in three usable steps: see every agent, then answer, then check out.

Out of scope: agents that run inside an editor, direct connections to Jira or other company tools, team accounts, running agents in the cloud, and merging code without you.

## Success measures

The main measure is how long a blocked agent waits for you. The targets are proposals; the first week of R1 sets the baseline.

| Measure | Target |
| --- | --- |
| Typical wait before a blocked agent gets an answer | Half the first-week figure |
| Permission requests answered from the board | 80% or more |
| Comments, posts or saves on the checkout list released without your approval | None |
| Sessions that appear on the board without manual work | All |
| Cards in the correct column | 95% or more |
| Compactions with a saved context version | All |
| Results copied by hand on tickets with hand-off rules | None |
| Tokens used by monitoring with default settings | 0 |
| Approved drafts posted twice | None |

## Risks

The largest risk is a draft getting out without your approval, because an agent can post in more ways than any list covers.

| Risk | Response |
| --- | --- |
| An agent posts through a route the checkout list misses, such as a script it writes | Hold known tools and commands, show the protection label for every action, log outside calls the board can see, and add a missed route with one click |
| An agent update breaks an adapter | Rely on documented hooks, not transcript layout; Codex [says its transcript format may change](https://learn.chatgpt.com/docs/hooks.md). Show "adapter needs update" rather than wrong data |
| A card lands in the wrong column, because an agent ends its turn with a question in plain text | Score the last message for questions and hand-over phrases, without a model; correct it with one click |
| Waiting for every commit slows coding agents down | Show the changed files so a commit takes seconds to approve; exempt one trusted agent for commits while pushes still wait |
| Claude Code's message channel changes, because its exact format is not documented | Test it at every update; fall back to typing, then to copying |
| Fast clicking approves something harmful | Show the full command or draft; risky commands must be opened before Allow appears |
| Agents pass work back and forth without end | Limits on steps, retries, time and agents (F34), and an emergency stop (F60) |
| Everything is kept forever, including company code and possible secrets | Mask secrets before saving, keep the Mac's disk encryption on, show the folder size on the board, and check your company's policy before use on work repositories |
| PostgreSQL cannot use a Mac folder through Rancher Desktop | Test this first; if it fails, use a Rancher Desktop volume with hourly backups to the folder |
| R1 takes too long, because it now holds 42 requirements | Build it in three usable steps, and start using the board after the first one |

## Decisions made

V3 rests on these decisions.

| Topic | Decision |
| --- | --- |
| Build or extend | Own core, borrowing ideas from Agent View, Lightcycle, Zoes, Command Center and Agent Monitor |
| Language | Rust for the service and the hook; React for the page |
| Main aim | Monitor every agent in every terminal session, in Claude Code and Codex sections |
| Database | Local PostgreSQL in a Rancher Desktop container, with its files in `~/agent-db`; kept after comparing it with SQLite |
| Waiting for checkout | Work is finished and drafted; the agent holds it before commenting, saving, publishing, sending, committing or pushing |
| Screen | One page in the local browser, plus macOS notifications |
| Computer | macOS, with Terminal and Ghostty |
| Jira and other company tools | No connection from the software; only agents inside your sessions may act |
| Users | Only you for now; shared as open source later if it proves useful |
| Agents | Terminal-based only: Claude Code and Codex first |
| Checkout list | Jira comments and status changes, Confluence comments and pages, opening, reviewing or commenting on a pull request, Slack messages, emails, files saved outside the project folder, git commits and pushes, merging a pull request; more can be added later |
| Who skips checkout | It depends on the action, not the agent's name: writing code and running tests never wait, and anything on the checkout list always does unless you write a rule |
| How long to keep data | Everything, until you delete it |

## Still open

One answer is missing, and it does not hold up the architecture or R1.

- **How does your current multi-agent setup work?** Its agents, hooks and hand-offs decide the first hand-off rules in R2.

## Sources

Pages and source code read, in full or in part, on 29 December 2026:

- [Claude Code hooks reference](https://code.claude.com/docs/en/hooks)
- [Claude Code agent view](https://code.claude.com/docs/en/agent-view)
- [Claude Code message channel](https://code.claude.com/docs/en/cross-session-messaging.md)
- [Codex hooks](https://learn.chatgpt.com/docs/hooks.md)
- [Lightcycle](https://github.com/kenmclennan/lightcycle), [Zoes](https://github.com/usezoes/zoes), [Claude Command Center](https://github.com/shaihi/claude-command-center) and [Agent Monitor](https://github.com/hoangsonww/Claude-Code-Agent-Monitor): design documents and key code
- The version 2.0 PRD that Codex wrote from the same brief, supplied by Gourab on 29 December 2026

Seen only as search extracts, so check these before relying on them:

- The message line format of Claude Code's channel, from [public reports](https://github.com/anthropics/claude-code/issues/103123)
- [Ghostty scripting](https://ghostty.org/docs/features/applescript) and a [Ghostty 1.4 guide](https://flaviocopes.com/ghostty-applescript/)
- [PostgreSQL container image](https://hub.docker.com/_/postgres), for version 18 and its data folder
- [PostgreSQL permission error in Rancher Desktop on a Mac](https://dev.to/saurabhnemade/rancher-desktop-on-mac-45d0)
