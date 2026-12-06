# SI-06 worker contract — Cell C candidate

Owns only prototype/intelligence/src/jobs.rs, tests/jobs.rs and this document. Synthetic only; no Cargo/main/storage edits, services, DB execution, credentials, push or deployment.

## Manager wiring (required)

- Integrate A storage.rs and D analytics.rs; declare mod storage; mod analytics; mod jobs. No runtime sibling-worktree imports.
- Add Cargo feature `[features] postgres-worker = []`, enable for application builds/tests (optionally default). **Without it the PostgreSQL runner is not compiled/wired.** A needs SQLx postgres,json and uuid v4. Worker adds no dependency.
- Construct jobs::postgres::WorkerOptions::new(worker_id, lease_seconds, base_retry_seconds, max_retry_seconds): lease 1–3600s, retries 1–86400s capped exponential. Worker ID must be unique per concurrently active process.
- Call run_one(&store, &options, &mut AggregateProcessor, &mut clock) or run_until_idle(..., max_jobs) (1–100). Clock is FnMut() -> i64 Unix seconds. Manager owns cadence, scheduling, cancellation, trusted auth/routes. No background service/polling starts implicitly. Idle includes paused/empty/delayed; never busy-loop.
- set_mode(store, Paused/Draining) persists set_paused(true), refusing claims but allowing current fenced completion. Running persists false. This admission control does not acknowledge all processes stopped.

## Real repository path

Read A's actual source/contract. run_one calls actual ProjectStore claim_job, aggregate_input, renew_job, complete_job, fail_job; no fake repository or worker SQL. Claims, DB-time leases, fencing, attempts/quarantine and atomic effects remain A authority. Cancellation leaves recoverable expiring lease; final crashed attempt quarantines on next claim. False completion is LostLease, not success. Stale epoch records fenced retry; storage/network errors propagate and leave recoverable lease.

Actual kind=aggregate payload question_id + positive i32 question_revision. Actual aggregate envelope project_id/question_id/question_revision/epoch/**rows**, each row observation_id/source_id/question_id/question_revision/answer/missing_reason/observed_at. Scope comes from restricted repository envelope, not worker option. Malformed/foreign/revision mismatches fail closed. D provides sorted typed buckets, denominator, answered/missing and sources. No approved category list in current storage: categories empty, no invented zero categories.

SnapshotInput wraps D serialized Snapshot. Handle job_id:epoch; revision=epoch string. computed_at and source_updated_at are **numeric i64 Unix seconds, not ISO dates**; UI must preserve unit or format explicitly. Freshness is max active observed_at, None for empty. Counts/order reproduce on identical input; full payload with identical injected clock. Effect key aggregate:v1:{job_id}:{epoch} excludes claim generation/time. Completion atomically persists effect+snapshot+success. Processor is injected pure synchronous bounded logic, never external side effects. Rows bounded by D MAX_RECORDS, groups MAX_GROUPS, payload 1 MiB; repository loads input first, so DB-level read cap remains a gap.

## Pure oracle vs storage

Pure injected UTC epoch milliseconds; runtime uses Unix seconds. Options explicitly multiply seconds to milliseconds for backoff policy and divide back; no inferred timestamp conversion. Pure clone-based transitions model claim/expiry/reclaim/renew, generation and owner/project/job fences, retries/max attempts/quarantine, pause/drain, strict effect decisions. SQL queued+available_at corresponds to pure RetryWait.

No exactly-once claim: computation at least once, effects rely on transactions. Pure effect_decision validates scope/key/revision and bounded payload, rejecting divergent replay. **A effect table currently stores job/key/generation, not payload fingerprint: strict divergent-payload comparison is domain-only until A adds it.** Normal runner effects are job+epoch scoped and transactionally fenced. A fail_job has no permanent-failure flag: runtime failures retry boundedly until persisted max attempts, not immediate quarantine; pure model supports permanent failure. FailureRecorded does not promise queued vs quarantined.

## Evidence and remaining gates

Executed std-only rustc --test: **9 passed**, no DB/network. rustfmt edition2021 skip_children=true (storage/analytics absent locally); git diff --check. First seven tests authored before code but no observed behavioral RED. Invalid-effect regression observed assertion RED then GREEN. Renew observed missing-method compilation failure then GREEN, not behavioral RED. Initial linker failed with shell /tmp TMPDIR; explicit profile scratch TMP/TEMP and native output fixed it. No Cargo builds.

Authored feature tests **not compiled/run**: 3 processor/options tests (typed missing oracle, shuffled reproducibility, foreign/malformed/duplicate refusal, seconds/cap bounds), 1 ignored real PG runner test. PG test requires fresh A storage_fixture.sql and explicit SI04_TEST_URL_A/B, starts no service/DDL. Covers preview→commit, drain, injected failure/no snapshot, bounded wait, reconnect/retry, stored counts, tenant denial, replay/no repeat work, correction/withdrawal invalidation/recompute. Hash is opaque repository fixture sentinel, not domain digest evidence.

Manager after integration/allocation:
- cargo test --locked --features postgres-worker --test jobs
- fresh isolated A PG17 fixture + explicit restricted URLs, then cargo test --locked --features postgres-worker --test jobs real_runner_retry_restart_replay_pause_and_invalidation -- --ignored --test-threads=1
- A suite separately proves concurrent DB claims/fencing, effect cardinality/rollback, final-attempt expiry, tenancy/privileges. Pure tests are not DB proof.
- Locked app build/tests, actual entrypoint wiring and independent exact-candidate review remain gates. No runtime/integrated acceptance yet.