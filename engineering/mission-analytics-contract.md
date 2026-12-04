# Cell D — limited SI-07 analytics integration contract

Status: implementation candidate, not integrated/accepted SI-07. Manager owns main/router/Cargo. No Cargo build, database or service run by Cell D. Existing ui/index.html unchanged. Only synthetic scalar aggregation; no findings/export/Control Tower acceptance.

## Frozen route surface for manager

- `GET /pipeline`: serve `ui/pipeline.html` (include_str). No fixture data embedded; scope is entered explicitly. Reuses prototype tokens/pagination; original intake is preserved.
- `GET /pipeline/analytics?project_id=<UUID>&question_id=<UUID>&question_revision=<positive i32>&limit=50&offset=0[&snapshot=<opaque UUID>]`: return serialized `analytics::Page` below, `Cache-Control: private, no-store`. Authorize verified identity/project first on **every request**. Client scope is not authority. Reject invalid query with 422; denied 401/403; absent/stale snapshot 409 or 410; storage unavailable 503 with no fallback. Offset > 0 requires snapshot. Limit 1..100. Never return partial successful results on any limit/error.
- Add `mod analytics;` to main. No new crate requirements: serde/serde_json/std only. Standalone integration test includes module by relative path; run manager-allocated `cargo test --locked --test analytics` in prototype/intelligence. UI focused test: `node --test prototype/intelligence/tests/pipeline-ui.test.cjs` from repo root. No routes are installed by this cell.

## Domain/repository seam

Aligned to sibling Cell A `engineering/mission-storage-contract.md` initial surface: canonical UUID string IDs, Unix-second timestamps, scalar `serde_json::Value`, project epoch invalidation. Cell D accepts names in pure tests only; trusted storage adapter validates UUIDs.

1. Worker calls project-bound `aggregate_input(question_id, revision)`. Repository returns **complete canonical active observations and epoch from one repeatable-read view**. Map observation_id/source_id/question_id/question_revision/answer/missing_reason to `analytics::Observation`, trusted project_id from bound store, active=true. Do not combine superseded ancestors with replacements. Pure module also excludes active=false rows for tests. Refuse >100,000 inputs or >10,000 groups rather than truncating. Repository must detect overflow (not just SQL LIMIT N).
2. Build `SnapshotContext`: snapshot=server allocated immutable UUID, data_revision=decimal project epoch **as string** (no JS integer precision loss); exact project/question/revision; computed_at=actual UTC Unix seconds; source_updated_at=actual source watermark or null (never invent one); job=id/status from durable job, or explicitly null/unavailable. Categories=approved instrument scalar categories for optional zero-count groups, or empty if no approved enumeration. Categories seed zero buckets, not an answer-validation substitute. Instrument validation remains intake/storage responsibility.
3. `aggregate(context, rows)` returns `Snapshot`. Denominator includes active missing answers; answered=denominator-missing; counts are observations, not participants. Sources are sorted actual source IDs. Null requires nonblank missing_reason; other scalar types forbid it. String empty, string "0", number 0, false, and each missing reason stay separate. Deterministic bucket order: missing reason, boolean, number, string; lexical JSON encoding inside type. Not numeric rank order; snapshot serialization version is this initial SI-07 scalar contract.
4. Complete through `complete_job(lease, worker, effect_key, SnapshotInput { question_id, question_revision, input_epoch, payload: serialized Snapshot })`, fencing and epoch compare atomically. **No successful aggregate may be exposed until storage accepts that completion.** Snapshot payload's job status is job state at computation, not a live worker claim; UI labels it accordingly.
5. Route reads `latest_snapshot` immutable envelope, rejects stale=true or mismatched input/current epoch. For supplied snapshot handle, require exact envelope ID match; initial small seam may return 410 when it is no longer latest (no unbounded cache/history necessary). Deserialize stored Snapshot or retain typed instance; every page uses `Snapshot::page(bound_project, handle, current_epoch_string, offset, limit)`. Recheck question and revision too, before serving; reject unknown snapshots, never silently replace handle with latest. Read generation+stale/payload consistently with correction/withdrawal transaction; no stale-window check/read split. Epoch comparison is deliberately conservative: any project evidence change invalidates paging, even append-only intake.
6. Corrections append replacement and supersede old row, withdrawals tombstone active row; repository increments epoch and invalidates snapshots atomically. Old pages must return 409/410 even if job has not recomputed. Browser clears all previous rows/metadata on loading, denied/error/stale or scope edits. It is refresh-based, not live/polling; evidence can change after a page was retrieved and UI explicitly says refresh to check.

`Snapshot`, `Page`, `SnapshotContext`, `Bucket`, `JobInfo`, `JobStatus` are public. Persisted types derive `Deserialize` for manager readback; skipped categories default empty and are only needed during computation, not paging. Snapshot.page checks project, handle and epoch, not authentication; no pure helper can provide HTTP authorization. Job status enum: unavailable, queued, running, retry_scheduled, succeeded, quarantined, cancelled. Adapter maps actual durable states without inventing success.

## JSON success schema

All keys required, nullable where shown. `categories` is internal and skipped from serialized context. `items` is complete page slice, never the whole input evidence.

```text
{
 snapshot: string, data_revision: string,
 project_id: string, question_id: string, question_revision: u32 (>0, storage <= i32::MAX),
 computed_at: integer UTC Unix seconds (>=0), source_updated_at: integer|null,
 job: {id: string|null, status: enum above},
 denominator: integer, answered: integer, missing: integer,
 sources: string[], total_groups: integer, offset: integer, next_offset: integer|null,
 items: [{answer: string|number|boolean|null, missing_reason: string|null, count: integer >=0}]
}
```

Unknown freshness/job is null/unavailable, not zero or success. UI refuses unsafe integer numeric answers rather than displaying silently rounded labels; this limited browser scalar contract does not cover arbitrary-precision numerics. Empty input can have declared zero-count categories but denominator/answered/missing all zero and sources empty. Nonempty input cannot have no sources. Snapshot metadata is frozen across pages; mismatches fail closed in UI. HTTP content is rendered with textContent, not HTML.

## Reproducible oracle (test-only, never UI fallback)

`tests/analytics.rs` generates exactly 100 observations: i=0..99; A owns 0..59 and B 60..99. i%10=0 null/not_answered; 1 empty string; 2 numeric zero; 3..6 yes; 7..9 no. Exact question Q-AI revision 1, source fixture. A: denominator60, answered54, missing6, empty6, numeric-zero6, yes24, no18, unused declared category0. B: denominator40, answered36, missing4, empty4, numeric-zero4, yes16, no12, unused0. Replace obs-003 yes→no: A yes23/no19, denominator60. Withdraw obs-000 null: A denominator59/answered54/missing5. Epoch changes invalidate old handle before recompute. Manager/QA must use approved synthetic UUID instrument/source/project IDs when translating this oracle into actual storage.

## Evidence boundaries

Node VM tests use controlled fetch responses to test client validation/render behavior only; production HTML contains no mocked data. Rust tests are written but native execution deferred by manager resource allocation. No DB, real HTTP or browser integration proof in this cell. Independent reviewer and manager/QA browser verification remain required.

Cell-local verification: `node --test prototype/intelligence/tests/pipeline-ui.test.cjs prototype/intelligence/tests/ui.test.cjs` returned **18 passed, 0 failed** (10 new, 8 preserved UI regressions). Observed discriminating RED→GREEN: nonempty response with empty sources originally rendered 3 rows instead of 0; added provenance guard. Future source-watermark response also originally rendered 3 rows instead of 0; added timestamp-order validation and unsafe-integer rejection, then green. Other client tests cover response races, pagination/scope/identity binding, missing/empty/typed zero, empty state, malformed rows/totals/jobs, denied/stale/unavailable clearing and scope edits during request. `rustfmt --edition 2021 --check` on the two owned Rust files and `git diff --check` returned exit 0. Seven Rust behavioral test declarations are present but **not executed**; formatting is syntax/format evidence only, not Rust compilation or semantic proof. No full TDD claim for unexecuted Rust tests.