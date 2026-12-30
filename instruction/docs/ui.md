# The page

**Checkout review** lives on agent cards and under Work → Drafts. The Protection panel at `/protection` shows hook health, dated observations by card and action, current exceptions and their revocation controls. Blocked is evidence of a hold. Only seen flags a post-tool observation without a matching release. Not detected covers missing or changed hooks and observers. Not tested means evidence is insufficient. Review native CLI trust separately.

The [workspace](workspace.md) opens first. Command-Enter submits the current prompt. Browser history and session URLs restore the selected conversation. The layout and keyboard rules below describe the classic board.

One page, used all day beside your terminals. It answers one question first: **who needs me?** Open `mockups/board.html` and `mockups/checkout.html` in a browser to see the target.

## Screens

| Screen | Path | Release | Shows |
| --- | --- | --- | --- |
| Workspace | `/`, `/s/NUMBER` | Workspace | Quick Ask, session queue, outputs, handoff, activity, agent controls |
| Needs you | `/inbox` | Workspace | Questions, checkout, stalled sessions, unread results |
| Library | `/library` | Workspace | Reusable instructions and built-in shortcuts |
| Board, by agent | `/board` | R1 | Registered brand sections, seven columns |
| Start agent | `/launch` | R3 | Trusted folder, brand, preset, terminal, prompt and matching card |
| Board, by ticket | `/tickets` | R1 | One row per ticket, with its agents |
| Waiting | `/waiting` | R1 | Every request and draft, longest wait first |
| Agent | `/a/A41` | R1 | Three facts, tools, timeline, context versions |
| Draft | Agent card or Work → Drafts | R1 | Exact input, destination, approval, change request, delivery state and publication reconciliation |
| Protection | `/protection` | R1 | How well each outside action is covered |
| Health and settings | `/settings` | R1 | Checks with fixes, quiet hours, folders |
| Catch-up | `/today` | R2 | What changed since your last visit |
| Tasks | `/tasks` | R2 | Queue, chains, limits, emergency stop |
| Search | `/search` | R2 | Summaries and context versions |

Agent and Waiting open beside the board. Open a held draft through its card or the Work panel.

## Layout rules

- The two waiting columns come first and are always visible. Done and Queued are narrow and can be folded.
- A section with no sessions is one quiet line, not seven empty columns.
- A card shows at most five lines: name and origin; ticket and branch; current action; time in column; badges. Everything else is in the panel.
- A session's subagents sit inside its card as short rows. A subagent that needs you lifts the whole card.
- Order inside a column: longest wait first.
- Cards you have not opened since the agent finished carry a small **New** mark. Opening the card clears it.
- A background session shows the word **Background**. Its button says **Attach** instead of **Open terminal**.
- Nothing moves under your pointer. While you hover or drag, changes wait and a small "3 updates" chip appears.

## Look

Tokens live in `web/src/styles/tokens.css` as Tailwind 4 `@theme` values. Components use token names only, never raw colours.

| Token | Light | Dark | Use |
| --- | --- | --- | --- |
| `--color-ground` | `#F4F5F3` | `#15181A` | Page |
| `--color-surface` | `#FFFFFF` | `#1D2124` | Cards and panels |
| `--color-line` | `#D9DDD8` | `#30363A` | Borders |
| `--color-ink` | `#1B2023` | `#E8EBE9` | Main text |
| `--color-ink-2` | `#59636A` | `#9BA6AC` | Secondary text |
| `--color-answer` | `#B4540A` | `#F0A05A` | Waiting for response |
| `--color-checkout` | `#5B3FC4` | `#AC9BF5` | Waiting for checkout |
| `--color-working` | `#1C6E8C` | `#6CBAD6` | Working, In review |
| `--color-done` | `#2F7A4B` | `#78C496` | Done |
| `--color-stalled` | `#B3261E` | `#F2938C` | Stalled, failed |

- Colour is used only for state, and always with a word or an icon.
- **Type:** the system font for text, `ui-monospace` for commands, branches and agent numbers. Sizes 12, 13, 15, 20.
- **Spacing:** steps of 4. Card padding 12, column gap 12.
- **Corners:** 8 for cards, 6 for buttons. One border, no shadows except on panels.
- **Motion:** 150 ms for a card changing column. None when the system asks for reduced motion.

## Parts to build

| Part | Notes |
| --- | --- |
| `AgentCard` | The states below. The only place that draws a card |
| `StateBadge` | Icon, word and colour from one table |
| `NeedsYouBar` | Top of every page: "2 answers, 1 checkout, longest 4 min" |
| `BoardSection`, `BoardColumn` | One section per brand |
| `TicketRow` | Drop target for linking a card to a ticket |
| `SidePanel` | Radix Dialog without a dimmed background |
| `RequestView` | Full command, folder, risk, Allow, Deny with reason |
| `DraftView` | Exact text, destination, changes since the last draft |
| `GitDraftView` | The full command, folder and branch, changed files with line counts, commits to push. Says "A file changed after you looked" when the code moved |
| `StoppedView` | Three lines from the agent: why it stopped, what it needs, what it tried. Button: **Let it continue** |
| `TextQuestion` | "Looks like a question", the sentence, **Open** and **Not a question** |
| `Timeline` | Virtual list |
| `AbilityNote` | Says why a button is missing: "Codex cannot do this. Open the terminal." |
| `HealthBanner` | Only when something is wrong, with the fix. Names a part that failed three times in a row |
| `CommandMenu` | `Cmd K`: jump to an agent, ticket or screen |

### Every card state must exist

Queued, working, waiting for an answer, looks like a question, stopped with a reason, waiting for checkout, commit or push waiting, finished and not seen, background session, publish failed, publish unclear, in review, done, stalled with a reason, unknown, disconnected with a draft still waiting, and card with a waiting subagent. Build them all on one `/dev/cards` page first.

## Keyboard

| Key | Does |
| --- | --- |
| `J` / `K` | Next / previous card that needs you |
| `Enter` | Open it |
| `A` | Allow, or Approve. In the panel only, after the full text has been shown |
| `D` | Deny, or Ask for changes; moves to the reason field |
| `T` | Open its terminal, or attach |
| `G` then `B`, `W`, `T` | Go to Board, Waiting, Tickets |
| `/` | Filter |
| `Esc` | Close the panel, back to the same card |

Risky requests need the command to be scrolled to its end before `A` works. One key press can never approve two items: focus moves on, and the next item needs its own press after it is shown.

## Words

- Buttons say what happens: "Allow once", "Approve and post", "Ask for changes".
- For git: "Approve and commit", "Approve and push".
- If a question is open: "Go-ahead is waiting. This session has an open question."
- After approving: "Approved. The agent is posting it." Then "Posted to ABC-123" or "Posting failed: no permission. Try again".
- Unknown is said plainly: "No signal for 6 minutes. It may still be working."
- Empty board: "No agents yet. Start `claude` or `codex` in any terminal and it will appear here."

## Data in the page

- TanStack Query holds server data. The live stream only marks items as out of date.
- No other state library. View choices live in the address.
- Approve and Allow wait for the server's answer. Never show success early.
- Agent text, commands and drafts are always rendered as plain text.
