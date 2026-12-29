# Progress

Newest first. Three lines per step: what was done, what surprised us, what is next.

## 2026-12-29 — Step 1, local probes complete

- Ran all eleven probes. T4 and T8 passed on PostgreSQL 18.7. T9 measured a preview. Eight simulated agent checks still need live confirmation.
- Docker can change the mapped port on restart. Rediscovering it fixed the recovery test.
- Next, use [the evidence and remaining checks](results.md) to finish live validation before enabling any agent controls.

## 2026-12-29 — Step 0, foundation

- Built the six-crate workspace and embedded React preview. Both version commands, quality checks, dependency guard and pre-commit hook passed.
- Both binaries passed ad hoc signing. The owner will create the persistent signing identity separately.
- Next, run the step 1 feasibility checks.

## 2026-12-29 — Database test plan

- Aligned the PostgreSQL benchmark with the 30-connection Compose limit.
- Kept the 50-agent application target and the earlier PostgreSQL 16 results.
- Next, run T4 on PostgreSQL 18 and record the measurements in `results.md`.
