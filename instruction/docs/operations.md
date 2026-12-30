# Agent Control Board on macOS

This is a local test build. Keep paid agents, real destinations, automatic answers and terminal launch disabled until the owner approves the live checks in the engineering handoff. A hook that was never installed, trusted or invoked cannot protect a tool call.

## Try the workspace without a live agent

From the repository root, stop the previous foreground trial with Ctrl-C if it is running. Use the same private ACB_HOME in both personal human terminals. The trial folder below is disposable. Keep the database running across a service restart. Boot backs up existing data and applies pending migrations.

```sh
export ACB_HOME="$PWD/target/board-trial"
bin/acb boot
```

In the second terminal, run the following commands from the same repository.

```sh
export ACB_HOME="$PWD/target/board-trial"
bin/acb open
bin/acb ask --demo '\support Draft a client creation request'
bin/acb chats
```

Open the new session in Workspace. Add a follow-up, check Outputs and handoff, then create a second conversation using **New session → Local simulation**. Select **Save locally** to keep a prompt for later pickup. The simulation uses fixed examples. It cannot search a real service. Board opens the previous dashboard. Installed users can replace `bin/acb` with `"$ACB_HOME/current/acb"` after upgrading.

A monitored agent must collect the exact queued turn with `acb chat take NUMBER` inside that agent. Reply using `acb chat reply NUMBER --body 'Result'`. Live windows, notices and hands-free delivery are opt-in. See instruction/docs/workspace.md in the source tree for verified destinations, worktrees and recovery. Never put secrets in prompts or replies. Terminal arguments can remain in history. Check the destination before retrying any uncertain action.

## 23 · Prepare and install

From source, use the pinned Rust toolchain, Node, pnpm, Xcode command line tools, PostgreSQL 18 clients and Rancher Desktop in dockerd mode. See instruction/docs/requirements.md in the repository. Start Rancher once. Check that the personal rancher-desktop context uses the local socket under ~/.rd. If the image is absent, the operator can fetch it once.

```sh
"$HOME/.rd/bin/docker" --context rancher-desktop pull postgres:18.7-trixie
make preflight
```

For a packaged build, check the archive checksum against a trusted copy before extracting it. From the extracted directory run `shasum -a 256 -c SHA256SUMS` and `./acb preflight`. Run the adjacent executable for each lifecycle command, for example `./acb install` in place of `make install`. The package includes the web app, migrations and Compose template. It still needs Rancher, the local image, PostgreSQL clients and macOS tools.

Use a separate human terminal in the intended personal environment. Confirm that CLAUDE_CONFIG_DIR and CODEX_HOME already select two dedicated, existing personal profiles. Use absolute canonical paths. Choose a third private directory for board state and keep the same ACB_HOME and ports in every terminal. Keep it out of source control. For example, from the project root on a machine with an approved private state directory inside target:

```sh
export ACB_HOME="$PWD/target/board-trial"
make install
```

Use that example for disposable data only. Cleaning target will erase it. For daily work choose a durable private directory outside the build tree. Installation requires mode 0700 and rejects shared default profile paths. The installer prints proposed hooks and the login job. Review their exact destinations before typing yes. Declining leaves profiles and login settings unchanged. Existing settings are backed up privately. Treat those copies like the original files.

## 24–25 · Login and daily use

The operator-installed job local.acb.serve runs the matched release at login. It requests Rancher Desktop if necessary, waits up to two minutes for the engine, starts only this instance's PostgreSQL project, migrates it and serves the embedded board. Launchd retries failed starts with a 30-second throttle. A loaded job alone does not prove readiness.

```sh
acb="$ACB_HOME/current/acb"
"$acb" doctor
"$acb" open
```

Check service, database, signatures, hook and module failures. Review Codex /hooks after each change. Verify Claude hook behavior separately. The configured flag only reports a setup manifest. The default HTTP and database ports are 7420 and 5433 on loopback. PostgreSQL accepts 30 connections. For a foreground trial without login integration use `bin/acb boot`, open from a second human terminal, then Ctrl-C and `bin/acb down`. Avoid starting two services for one instance.

The default signature is temporary ad hoc. For a stable identity the owner can create a code-signing certificate named ACB Local in Keychain Access and use `make install SIGN_IDENTITY="ACB Local"` and the same identity for upgrades. Verify the reported signature type. Only the owner should grant Notifications and per-terminal Automation permissions. Verify Ghostty 1.4 or newer before testing pane selection.

### If Apple Terminal cannot open the dashboard

Read the login_check field from `bin/acb doctor` in the same personal terminal as `bin/acb open`. A ready result means the CLI check passed. The service checks the caller independently. Both processes must use the updated executable. After updating a foreground trial, stop the old foreground service with Ctrl-C and restart `bin/acb boot` using the same ACB_HOME. Leave the database running.

If login_check names an agent environment variable or agent ancestor, use a fresh personal Apple Terminal window launched independently of the agent. Preserve the safety checks. For an unresolved lookup failure, report just the login_check message. An unmanaged hook or an older Ghostty version does not block dashboard login.

## 26–27 · Acceptance and recovery

Use the repository's isolated tests first. Run `make check`, `make test-hook`, `make test-work`, `make test-storage`, `make test-board` and `make test-db`. The storage test creates a disposable database, forces the service to exit, restarts it, interrupts PostgreSQL for a minute, compares all 1,000 event IDs and restores a dump into a fresh database.

For live acceptance use two authorized personal terminals and synthetic destinations. Confirm the correct profile and exactly one card per session, review a held action, test refusal with the service offline, then verify reconnect after login, reboot and 35 minutes asleep. Reconcile uncertain deliveries at the destination before retrying. Record each outcome separately.

If offline, check Rancher, available ports and the private logs/service.log. Retry install with the same inputs to load a missing job. If settings drifted, compare hook-backups with the selected profiles before doing anything else. Keep the original instance, .env, postgres, spool and backups together. Never reinitialize over them. Events queued during downtime replay after recovery.

Run `"$acb" backup` before maintenance. Daily and manual dumps share a 14-file rotation under backups. Keep a separate protected copy before an upgrade. To validate a dump, use PostgreSQL 18 pg_restore with --exit-on-error into a **fresh empty database** on an isolated local instance. Verify migration versions, event IDs and draft and publication counts against the source snapshot. The runnable rehearsal is tests/storage.mjs. Stop writers before any cutover. Never restore over the only copy or infer that an unanswered delivery failed.

## 28 · Upgrade, roll back or remove

From source run `make upgrade` with unchanged environment and the intended signing choice. Confirm the backup and switch. The installer rotates current and previous release links and reloads the login job. A bootstrap error triggers an attempt to restore the old pair. Check doctor again after startup. If needed run `make rollback` with the same environment. Rollback switches binaries only. An older binary can reject a newer database. Check migration compatibility first and retain a verified pre-upgrade dump.

Use `make uninstall` to unload the job, restore unchanged profile files, stop the instance and remove active release links. Keep the build binaries available for this command. Later settings edits stop automatic restoration. Release copies, dumps and private data are retained. If the engine was unavailable during removal, retry `bin/acb down` with the same instance once it returns.

## 29–30 · Reliability and release

The service samples its RSS, database container memory, readiness and module failures locally every 15 minutes. Run `"$acb" report`. At the end of each observed UTC day run `"$acb" record-day MISSED_SESSIONS MISSED_WAITS UNAPPROVED_RELEASES` with three actual nonnegative counts. Only one entry is accepted per UTC day. Save redacted results daily. The rolling report retains today and six prior UTC dates, up to 1,024 samples. A missing sample or incident entry is unknown.

Compare peak memory over a working day with the 150 MB service and 300 MB database goals, accounting for the report's MiB units. Check sample gaps, unhealthy readings and seven days of counts. Require zero unapproved releases. Record whether a terminal was opened just to check status.

`make release` builds a signed archive and SHA-256 file under target for this CPU architecture. Checksums detect corruption. They do not establish publisher identity. Promote only after the live and reliability evidence has been reviewed.

## Checkout review

Open **Protection** to see each brand and outside action, per-agent evidence with dates, installed hook status and active exemptions. Configured means the current managed files match their installed copies and the hook binary passes signature verification. Confirm trust in the CLI separately. A missing, unmanaged or changed hook requires inspection before any outside action. A missing hook cannot deny anything. An unrecognized script can still perform actions the board never sees.

Review drafts on the agent card or under **Work → Drafts**. Approve only the displayed revision, request changes with a short note, or discard. An active hook waits up to 90 seconds with the board connected. Approval resumes that same call after another fingerprint check. The CLI can still ask for its own permission. A disconnected or expired call is denied. The draft stays in the database.

Late approvals queue a notice. The defaults below keep external delivery disabled. A human operator may change these settings in the private board config.toml and restart the service after testing on isolated profiles.

```toml
[checkout]
wait_seconds = 90
messages = false
typing = false
```

The maximum connected wait is 530 seconds. Zero disables the wait. The optional Claude Code channel uses process-verified local sockets. Terminal typing additionally requires terminal.enabled, an idle root agent and exactly one matching terminal. Neither route types the original command. A question anywhere in the session defers notices. For manual delivery, inspect the session before copying the displayed notice and acknowledge only after sending it. A notice never grants permission. Check uncertain notices manually. Never retry an unknown publication until you verify its outcome at the destination.

An exemption targets one current agent card and one listed action. It does not cover a second action, compound shell commands, unidentified calls, other agents or the OpenCode observer. Revoke it on the same page. Repeated identical deliveries can require fresh review even under an exemption. Exemption history remains visible on drafts.
