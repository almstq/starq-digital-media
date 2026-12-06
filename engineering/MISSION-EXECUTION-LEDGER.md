# Research pipeline mission execution ledger

Status: IN PROGRESS, not acceptance. Authority: `MISSION-RESEARCH-PIPELINE.md` and Founder mission order. VISION acknowledged 2026-12-04 09:19 UTC+05; six-working-hour cutoff 15:19 UTC+05. Stop new implementation at cutoff and consolidate actual evidence. No percentage estimates.

## Exact intake

Clean main fast-forwarded to `b5d4b2b15a7f2c5973852cfb7c3457bb08f7073f`. Open PR #7 head at intake: `8550d42066967f5ab578a7306bc80044b60fb814`. Existing local SI-04-GUARD and SI-05 edits preserved, not reset or overwritten.

## Exclusive cells

| Cell | Builder | Initial base | Exclusive paths | Budget | Independent gate |
|---|---|---|---|---|---|
| A storage | native engineering A | `8550d42066967f5ab578a7306bc80044b60fb814` plus preserved scoped WIP | postgres tree, src/storage.rs, tests/storage*.rs, mission-storage-contract | 75min first checkpoint | distinct QA exact-SHA static + actual PG gates |
| B intake | native engineering B | `68102642dd8240ca3378fcc44f9f956ae45c18a2` plus preserved intake WIP | src/intake.rs, src/intake_http.rs, tests/intake*.rs, mission-intake-contract | 60min first checkpoint | distinct QA intake/replay/consent/lineage |
| C jobs | native engineering C | `68102642dd8240ca3378fcc44f9f956ae45c18a2` | src/jobs.rs, tests/jobs.rs, mission-jobs-contract | 60min first checkpoint | distinct QA fence/restart/retry/effect |
| D analytical slice | native engineering D | current main | src/analytics.rs, ui/pipeline.html, tests/analytics.rs, tests/pipeline-ui.test.cjs, mission-analytics-contract | 60min first checkpoint | distinct QA oracle + real browser |
| E tooling | native tooling engineer | current main | tools/mission_runtime.py, tools/test_mission_runtime.py, tools/mission_cluster.py | 25min first checkpoint | manager safety review, distinct QA before live use |
| E independent QA | registered Codex seat (own ACK verified) | current main | tests/mission_e2e.py, engineering/mission-qa-plan.md | 30min preparation | own test code is not self-certification of pipeline |
| Integration | VISION | current main | Cargo manifests/lock, module/router/config glue and consolidated evidence | mission cutoff | independent review of actual integrated commit |

Native work is attributed to the actual native cells, never to a registered engineering identity they do not own. No recursive delegation. One writer per path; Cargo/main/router and expensive builds are exclusively manager-owned. Existing SI-05 SHA dependency checkpoint may preserve its original manifest edits; new shared dependency changes are manager-only.

## Interface and dependency gates

A publishes a concrete ProjectStore interface before B/C/D durable composition. B and C begin pure tested logic independently; D begins deterministic aggregate and UI contract independently. They may read sibling contracts but cannot edit a sibling implementation. A's actual PostgreSQL role/migration/storage gates must pass before durable downstream acceptance; pure logic is never full integration.

Serial integration: hardened foundation -> storage adapter -> persistent intake/jobs -> aggregate snapshot -> HTTP/auth/browser composition -> full synthetic workflow. Each reviewed source candidate is pinned by SHA; subsequent changes invalidate the affected gate. Serial VISION integration under the mission's delegated technical authority is permitted after required independent evidence, not self-approval. No failed required runtime/security gate may merge.

## Resource and security boundaries

Initial measured RAM: 1.8GiB free of 15.31GiB; CPU load 19%. Shared model allowance UNKNOWN, no account rotation or additional paid resources. No concurrent Cargo builds; `CARGO_BUILD_JOBS=1`, inspect memory before allocation. Native cells initially hold builds/service access. Do not interrupt other studios, healthy services, or occupied seats.

Runtime restricted to disposable verified PostgreSQL 17.11 loopback port 55439 / synthetic test database and a separate loopback application port selected after collision check. Existing PostgreSQL port 5432 and other-studio services are excluded. No migrations at application startup, no implicit DB fallback. No real Account integration: explicitly server-configured synthetic identities only. Runtime secrets stay outside Git in ACL-restricted scratch; never echo connection strings or raw credentials.

No production, public application publication, live data, provider/account/security changes, privileged installations, expenditure, shared service/firewall changes or other-studio modifications. Existing hosted CI account restriction remains a release limitation; do not retry it or alter billing.

## Required consolidated evidence

For each deliverable report ACCEPTED/COMPLETED, PARTIAL or BLOCKED, plus exact candidate/reviewer/test evidence. Minimum cross-cell fixture: 100 observations across two projects with a declared distribution and missing values. Assert valid/invalid batch atomicity, exact/conflicting replay, denied foreign access, induced failed/retried job, restart persistence, stale fence rejection, no duplicate effects, correction/withdrawal invalidation and exact stored/browser counts.

Commands/results must name exits and skips. Actual restricted login sessions, migration privilege/FK probes, backup/restore, concurrent approval consumption/rollback/current issuer/revision checks, native Rust locked tests/release build, relevant Node tests, actual browser interactions/layout/states, formatting, diff and secret review remain required. No mock/fixture/Node DOM harness substitutes for real PG or browser evidence. Publication/membership mutation APIs are not authorized by this slice.

Room acknowledgement #21570 and Codex QA ACK #21571 verified. GitHub issue #1 mission receipt: https://github.com/almstq/starq-digital-media/issues/1#issuecomment-7401269977 (body read back, newline-normalized exact).
