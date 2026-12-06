//! Durable-worker transition policy. Repository implementations must perform each
//! transition under a row lock/CAS and commit completion together with its effect.
//! Time is injected UTC epoch milliseconds. This is at-least-once processing.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Running,
    Paused,
    Draining,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Queued,
    Running,
    RetryWait,
    Succeeded,
    Quarantined,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    Invalid,
    Overflow,
    NotRunning,
    NotReady,
    Terminal,
    StaleLease,
    EffectConflict,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    Retryable,
    Permanent,
}

#[derive(Debug, Clone, Copy)]
pub struct Policy {
    max_attempts: u32,
    lease_ms: i64,
    base_backoff_ms: i64,
    max_backoff_ms: i64,
}
impl Policy {
    pub fn new(
        max_attempts: u32,
        lease_ms: i64,
        base_backoff_ms: i64,
        max_backoff_ms: i64,
    ) -> Result<Self, Error> {
        if max_attempts == 0
            || lease_ms <= 0
            || base_backoff_ms <= 0
            || max_backoff_ms < base_backoff_ms
        {
            return Err(Error::Invalid);
        }
        Ok(Self {
            max_attempts,
            lease_ms,
            base_backoff_ms,
            max_backoff_ms,
        })
    }
    pub fn backoff(self, attempts: u32) -> i64 {
        let shift = attempts.saturating_sub(1);
        if shift >= 63 {
            return self.max_backoff_ms;
        }
        self.base_backoff_ms
            .checked_mul(1_i64 << shift)
            .unwrap_or(i64::MAX)
            .min(self.max_backoff_ms)
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lease {
    pub project_id: String,
    pub job_id: String,
    pub owner: String,
    pub generation: u64,
    pub expires_at: i64,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Job {
    pub project_id: String,
    pub id: String,
    pub state: State,
    pub attempts: u32,
    pub generation: u64,
    pub available_at: i64,
    pub lease: Option<Lease>,
}
fn valid_id(s: &str) -> bool {
    !s.trim().is_empty() && s.len() <= 256
}
impl Job {
    pub fn new(project_id: &str, id: &str, now: i64) -> Result<Self, Error> {
        if !valid_id(project_id) || !valid_id(id) || now < 0 {
            return Err(Error::Invalid);
        }
        Ok(Self {
            project_id: project_id.into(),
            id: id.into(),
            state: State::Queued,
            attempts: 0,
            generation: 0,
            available_at: now,
            lease: None,
        })
    }
    pub fn claim(
        &self,
        owner: &str,
        now: i64,
        mode: Mode,
        policy: Policy,
    ) -> Result<(Self, Lease), Error> {
        if mode != Mode::Running {
            return Err(Error::NotRunning);
        }
        if !valid_id(owner) || now < 0 {
            return Err(Error::Invalid);
        }
        if matches!(self.state, State::Succeeded | State::Quarantined) {
            return Err(Error::Terminal);
        }
        if self.available_at > now || self.lease.as_ref().is_some_and(|l| l.expires_at > now) {
            return Err(Error::NotReady);
        }
        if self.attempts >= policy.max_attempts {
            return Err(Error::Terminal);
        }
        let mut next = self.clone();
        next.generation = self.generation.checked_add(1).ok_or(Error::Overflow)?;
        next.attempts = self.attempts.checked_add(1).ok_or(Error::Overflow)?;
        let lease = Lease {
            project_id: self.project_id.clone(),
            job_id: self.id.clone(),
            owner: owner.into(),
            generation: next.generation,
            expires_at: now.checked_add(policy.lease_ms).ok_or(Error::Overflow)?,
        };
        next.state = State::Running;
        next.lease = Some(lease.clone());
        Ok((next, lease))
    }
    fn fence(&self, lease: &Lease, now: i64) -> Result<(), Error> {
        if now < 0
            || self.state != State::Running
            || self.lease.as_ref() != Some(lease)
            || lease.project_id != self.project_id
            || lease.job_id != self.id
            || lease.generation != self.generation
            || now >= lease.expires_at
        {
            return Err(Error::StaleLease);
        }
        Ok(())
    }
    pub fn renew(&self, lease: &Lease, now: i64, policy: Policy) -> Result<(Self, Lease), Error> {
        self.fence(lease, now)?;
        let mut renewed = lease.clone();
        renewed.expires_at = now
            .checked_add(policy.lease_ms)
            .ok_or(Error::Overflow)?
            .max(lease.expires_at);
        let mut next = self.clone();
        next.lease = Some(renewed.clone());
        Ok((next, renewed))
    }
    pub fn complete(&self, lease: &Lease, now: i64) -> Result<Self, Error> {
        self.fence(lease, now)?;
        let mut next = self.clone();
        next.state = State::Succeeded;
        next.lease = None;
        Ok(next)
    }
    pub fn fail(
        &self,
        lease: &Lease,
        now: i64,
        failure: Failure,
        policy: Policy,
    ) -> Result<Self, Error> {
        self.fence(lease, now)?;
        let mut next = self.clone();
        next.lease = None;
        if failure == Failure::Permanent || self.attempts >= policy.max_attempts {
            next.state = State::Quarantined;
        } else {
            next.state = State::RetryWait;
            next.available_at = now
                .checked_add(policy.backoff(self.attempts))
                .ok_or(Error::Overflow)?;
        }
        Ok(next)
    }
    /// Repository must run this for expired leases before selecting claims. In
    /// particular, a crashed last attempt must not remain running indefinitely.
    pub fn reconcile_expired(&self, now: i64, policy: Policy) -> Result<Self, Error> {
        if self.state != State::Running || self.lease.as_ref().is_none_or(|l| l.expires_at > now) {
            return Err(Error::NotReady);
        }
        let mut next = self.clone();
        next.lease = None;
        next.state = if self.attempts >= policy.max_attempts {
            State::Quarantined
        } else {
            State::Queued
        };
        next.available_at = now;
        Ok(next)
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Effect {
    pub project_id: String,
    pub key: String,
    pub input_revision: String,
    pub payload: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EffectDecision {
    Insert,
    Replay,
}
pub fn effect_decision(
    existing: Option<&Effect>,
    desired: &Effect,
) -> Result<EffectDecision, Error> {
    if !valid_id(&desired.project_id)
        || !valid_id(&desired.key)
        || !valid_id(&desired.input_revision)
        || desired.payload.is_empty()
        || desired.payload.len() > 1_048_576
    {
        return Err(Error::Invalid);
    }
    match existing {
        None => Ok(EffectDecision::Insert),
        Some(old) if old == desired => Ok(EffectDecision::Replay),
        Some(_) => Err(Error::EffectConflict),
    }
}

/// Enabled by the manager when the accepted storage and analytics modules are
/// integrated. This uses the real PostgreSQL repository, never an in-memory shim.
#[cfg(feature = "postgres-worker")]
pub mod postgres {
    use super::{valid_id, Policy};
    use crate::analytics::{self, JobInfo, JobStatus, Observation, SnapshotContext};
    use crate::storage::{JobLease, ProjectStore, SnapshotInput, StorageError};
    use serde_json::Value;

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum ProcessFailure {
        InvalidInput,
        InvalidEvidence,
        UnsupportedKind,
        Injected,
        StaleInput,
    }
    #[derive(Debug)]
    pub enum WorkerError {
        InvalidOptions,
        Storage(StorageError),
    }
    impl From<StorageError> for WorkerError {
        fn from(e: StorageError) -> Self {
            Self::Storage(e)
        }
    }
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum Outcome {
        Idle,
        Completed {
            job_id: String,
        },
        LostLease {
            job_id: String,
        },
        /// Repository decides queued vs quarantined using persisted max_attempts.
        FailureRecorded {
            job_id: String,
            reason: ProcessFailure,
            retry_seconds: i64,
        },
    }
    #[derive(Debug, Clone)]
    pub struct WorkerOptions {
        worker_id: String,
        lease_seconds: i64,
        retry_policy: Policy,
    }
    impl WorkerOptions {
        pub fn new(
            worker_id: &str,
            lease_seconds: i64,
            base_retry_seconds: i64,
            max_retry_seconds: i64,
        ) -> Result<Self, WorkerError> {
            if !valid_id(worker_id)
                || !(1..=3600).contains(&lease_seconds)
                || base_retry_seconds < 1
                || !(base_retry_seconds..=86400).contains(&max_retry_seconds)
            {
                return Err(WorkerError::InvalidOptions);
            }
            // The pure model's unit is milliseconds; the SQL repository uses
            // seconds. Bounds above make these multiplications non-overflowing.
            let retry_policy = Policy::new(
                u32::MAX,
                lease_seconds * 1000,
                base_retry_seconds * 1000,
                max_retry_seconds * 1000,
            )
            .map_err(|_| WorkerError::InvalidOptions)?;
            Ok(Self {
                worker_id: worker_id.into(),
                lease_seconds,
                retry_policy,
            })
        }
        pub fn retry_seconds(&self, attempts: i32) -> Result<i64, WorkerError> {
            if attempts <= 0 {
                return Err(WorkerError::InvalidOptions);
            }
            Ok(self.retry_policy.backoff(attempts as u32) / 1000)
        }
    }
    /// Synchronous, bounded pure processing only. Never publish or perform an
    /// external side effect here: retries and cancellation may repeat processing.
    /// Tests can inject a processor that returns Injected on an exact attempt.
    pub trait Processor {
        fn process(
            &mut self,
            lease: &JobLease,
            input: &Value,
            now_seconds: i64,
        ) -> Result<SnapshotInput, ProcessFailure>;
    }
    pub struct AggregateProcessor;
    fn text<'a>(v: &'a Value, key: &str) -> Result<&'a str, ProcessFailure> {
        v.get(key)
            .and_then(Value::as_str)
            .filter(|s| valid_id(s))
            .ok_or(ProcessFailure::InvalidInput)
    }
    fn question(lease: &JobLease) -> Result<(&str, i32), ProcessFailure> {
        if lease.kind != "aggregate" {
            return Err(ProcessFailure::UnsupportedKind);
        }
        let revision = lease
            .payload
            .get("question_revision")
            .and_then(Value::as_i64)
            .and_then(|n| i32::try_from(n).ok())
            .filter(|n| *n > 0)
            .ok_or(ProcessFailure::InvalidInput)?;
        Ok((text(&lease.payload, "question_id")?, revision))
    }
    impl Processor for AggregateProcessor {
        fn process(
            &mut self,
            lease: &JobLease,
            input: &Value,
            now_seconds: i64,
        ) -> Result<SnapshotInput, ProcessFailure> {
            let (question_id, revision) = question(lease)?;
            if now_seconds < 0
                || text(input, "question_id")? != question_id
                || input.get("question_revision").and_then(Value::as_i64)
                    != Some(i64::from(revision))
            {
                return Err(ProcessFailure::InvalidInput);
            }
            // Scope comes from the restricted ProjectStore's repeatable-read
            // envelope, not from a client, worker option or fabricated row label.
            let project_id = text(input, "project_id")?;
            let epoch = input
                .get("epoch")
                .and_then(Value::as_i64)
                .filter(|n| *n >= 0)
                .ok_or(ProcessFailure::InvalidInput)?;
            let rows = input
                .get("rows")
                .and_then(Value::as_array)
                .filter(|r| r.len() <= analytics::MAX_RECORDS)
                .ok_or(ProcessFailure::InvalidInput)?;
            let mut observations = Vec::with_capacity(rows.len());
            let mut source_updated_at: Option<i64> = None;
            for row in rows {
                if text(row, "question_id")? != question_id
                    || row.get("question_revision").and_then(Value::as_i64)
                        != Some(i64::from(revision))
                    || row
                        .get("project_id")
                        .is_some_and(|p| p.as_str() != Some(project_id))
                {
                    return Err(ProcessFailure::InvalidInput);
                }
                let answer = row
                    .get("answer")
                    .ok_or(ProcessFailure::InvalidInput)?
                    .clone();
                let missing_reason = match row.get("missing_reason") {
                    Some(Value::Null) => None,
                    Some(Value::String(s)) => Some(s.clone()),
                    _ => return Err(ProcessFailure::InvalidInput),
                };
                let observed_at = row
                    .get("observed_at")
                    .and_then(Value::as_i64)
                    .filter(|n| *n >= 0)
                    .ok_or(ProcessFailure::InvalidInput)?;
                source_updated_at =
                    Some(source_updated_at.map_or(observed_at, |old| old.max(observed_at)));
                observations.push(Observation {
                    project_id: project_id.into(),
                    observation_id: text(row, "observation_id")?.into(),
                    source_id: text(row, "source_id")?.into(),
                    question_id: question_id.into(),
                    question_revision: revision as u32,
                    answer,
                    missing_reason,
                    active: true,
                });
            }
            let context = SnapshotContext {
                snapshot: "pending-envelope-id".into(),
                data_revision: epoch.to_string(),
                project_id: project_id.into(),
                question_id: question_id.into(),
                question_revision: revision as u32,
                // UTC Unix seconds, matching storage and analytics boundaries.
                computed_at: now_seconds,
                source_updated_at,
                job: JobInfo {
                    id: Some(lease.job_id.clone()),
                    status: JobStatus::Succeeded,
                },
                categories: vec![],
            };
            let snapshot = analytics::aggregate(context, &observations)
                .map_err(|_| ProcessFailure::InvalidEvidence)?;
            let mut payload =
                serde_json::to_value(snapshot).map_err(|_| ProcessFailure::InvalidEvidence)?;
            if payload.to_string().len() > 1_048_576 {
                return Err(ProcessFailure::InvalidEvidence);
            }
            let snapshot_id = uuid::Uuid::new_v4().to_string();
            payload["snapshot"] = serde_json::json!(snapshot_id);
            Ok(SnapshotInput {
                question_id: question_id.into(),
                question_revision: revision,
                input_epoch: epoch,
                payload,
                snapshot_id,
            })
        }
    }
    async fn record_failure(
        store: &ProjectStore,
        options: &WorkerOptions,
        lease: &JobLease,
        reason: ProcessFailure,
    ) -> Result<Outcome, WorkerError> {
        let retry_seconds = options.retry_seconds(lease.attempts)?;
        if store
            .fail_job(lease, &options.worker_id, retry_seconds)
            .await?
        {
            Ok(Outcome::FailureRecorded {
                job_id: lease.job_id.clone(),
                reason,
                retry_seconds,
            })
        } else {
            Ok(Outcome::LostLease {
                job_id: lease.job_id.clone(),
            })
        }
    }
    /// One durable claim, one bounded computation, one atomic effect completion.
    /// Dropping this future is safe: an unfinished lease expires for reclamation.
    /// Clock is injected for snapshot metadata; SQL uses authoritative DB time for
    /// leases and retry eligibility (a process clock cannot forge a live fence).
    pub async fn run_one<P: Processor, C: FnMut() -> i64>(
        store: &ProjectStore,
        options: &WorkerOptions,
        processor: &mut P,
        clock_seconds: &mut C,
    ) -> Result<Outcome, WorkerError> {
        let Some(lease) = store
            .claim_job(&options.worker_id, options.lease_seconds)
            .await?
        else {
            return Ok(Outcome::Idle);
        };
        let (question_id, revision) = match question(&lease) {
            Ok(value) => value,
            Err(reason) => return record_failure(store, options, &lease, reason).await,
        };
        let input = store.aggregate_input(question_id, revision).await?;
        let snapshot = match processor.process(&lease, &input, clock_seconds()) {
            Ok(snapshot) => snapshot,
            Err(reason) => return record_failure(store, options, &lease, reason).await,
        };
        // Long computations must not resuscitate an already-expired worker.
        if !store
            .renew_job(&lease, &options.worker_id, options.lease_seconds)
            .await?
        {
            return Ok(Outcome::LostLease {
                job_id: lease.job_id,
            });
        }
        let effect_key = format!("aggregate:v1:{}:{}", lease.job_id, snapshot.input_epoch);
        match store
            .complete_job(&lease, &options.worker_id, &effect_key, Some(&snapshot))
            .await
        {
            Ok(true) => Ok(Outcome::Completed {
                job_id: lease.job_id,
            }),
            // False means no mutation, NOT proof that this worker completed it.
            Ok(false) => Ok(Outcome::LostLease {
                job_id: lease.job_id,
            }),
            Err(StorageError::Stale) => {
                record_failure(store, options, &lease, ProcessFailure::StaleInput).await
            }
            Err(error) => Err(error.into()),
        }
    }
    /// A bounded dispatch batch, not a polling service. Idle includes paused,
    /// drained or delayed retry work. Manager owns scheduling/shutdown and must
    /// not busy-loop this call. Each claim observes persisted pause independently.
    pub async fn run_until_idle<P: Processor, C: FnMut() -> i64>(
        store: &ProjectStore,
        options: &WorkerOptions,
        processor: &mut P,
        clock_seconds: &mut C,
        max_jobs: usize,
    ) -> Result<Vec<Outcome>, WorkerError> {
        if !(1..=100).contains(&max_jobs) {
            return Err(WorkerError::InvalidOptions);
        }
        let mut outcomes = Vec::with_capacity(max_jobs);
        for _ in 0..max_jobs {
            let outcome = run_one(store, options, processor, clock_seconds).await?;
            let idle = outcome == Outcome::Idle;
            outcomes.push(outcome);
            if idle {
                break;
            }
            tokio::task::yield_now().await;
        }
        Ok(outcomes)
    }
    pub async fn set_mode(store: &ProjectStore, mode: super::Mode) -> Result<(), WorkerError> {
        store.set_paused(mode != super::Mode::Running).await?;
        Ok(())
    }
}