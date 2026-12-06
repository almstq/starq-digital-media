#[cfg(feature = "postgres-worker")]
#[path = "../src/analytics.rs"]
mod analytics;
#[path = "../src/jobs.rs"]
mod jobs;
#[cfg(feature = "postgres-worker")]
#[path = "../src/storage.rs"]
mod storage;
use jobs::*;

#[cfg(feature = "postgres-worker")]
mod processor_tests {
    use super::*;
    use jobs::postgres::{AggregateProcessor, ProcessFailure, Processor, WorkerOptions};
    use serde_json::json;

    // No database defaults, DDL, cluster startup or migrations. Run only after
    // manager resets Cell A's isolated storage_fixture.sql in a fresh target.
    #[tokio::test]
    #[ignore = "manager-only: fresh isolated PG17 storage fixture and explicit SI04_TEST_URL_A/B; single test thread"]
    async fn real_runner_retry_restart_replay_pause_and_invalidation() {
        use jobs::postgres::{run_one, run_until_idle, set_mode, Outcome};
        use std::time::{Duration, SystemTime, UNIX_EPOCH};
        use storage::{ObservationInput, PreviewInput, ProjectStore};
        let mut clock = || {
            i64::try_from(
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .as_secs(),
            )
            .unwrap()
        };
        let url_a = std::env::var("SI04_TEST_URL_A").expect("explicit isolated restricted URL A");
        let url_b = std::env::var("SI04_TEST_URL_B").expect("explicit isolated restricted URL B");
        let a = ProjectStore::connect(&url_a, "00000000-0000-0000-0000-000000000001")
            .await
            .unwrap();
        let b = ProjectStore::connect(&url_b, "00000000-0000-0000-0000-000000000002")
            .await
            .unwrap();
        let p = PreviewInput {
            actor_id: "synthetic-researcher".into(),
            source_id: "10000000-0000-0000-0000-000000000001".into(),
            question_id: "AI-001".into(),
            question_revision: 1,
            consent_scope: "research".into(),
            consent_version: 1,
            expires_at: clock() + 600,
            hash: "a".repeat(64), // opaque storage fixture, not domain hash validation
            rows: vec![
                ObservationInput {
                    external_key: "worker-zero".into(),
                    answer: json!(0),
                    missing_reason: None,
                },
                ObservationInput {
                    external_key: "worker-missing".into(),
                    answer: json!(null),
                    missing_reason: Some("declined".into()),
                },
            ],
        };
        let preview = a.save_preview(&p).await.unwrap();
        let committed = a
            .commit_preview(&preview, &p.actor_id, &p.hash, "worker-test")
            .await
            .unwrap();
        let options = WorkerOptions::new("synthetic-worker", 30, 1, 10).unwrap();
        set_mode(&a, Mode::Draining).await.unwrap();
        assert_eq!(
            run_one(&a, &options, &mut AggregateProcessor, &mut clock)
                .await
                .unwrap(),
            Outcome::Idle
        );
        assert!(a.latest_snapshot("AI-001", 1).await.unwrap().is_none());
        set_mode(&a, Mode::Running).await.unwrap();
        struct FailOnce(bool);
        impl Processor for FailOnce {
            fn process(
                &mut self,
                lease: &storage::JobLease,
                input: &serde_json::Value,
                now: i64,
            ) -> Result<storage::SnapshotInput, ProcessFailure> {
                if self.0 {
                    self.0 = false;
                    Err(ProcessFailure::Injected)
                } else {
                    AggregateProcessor.process(lease, input, now)
                }
            }
        }
        let mut processor = FailOnce(true);
        assert!(matches!(
            run_one(&a, &options, &mut processor, &mut clock)
                .await
                .unwrap(),
            Outcome::FailureRecorded {
                reason: ProcessFailure::Injected,
                retry_seconds: 1,
                ..
            }
        ));
        assert!(
            a.latest_snapshot("AI-001", 1).await.unwrap().is_none(),
            "failure must have no effect"
        );
        drop(a);
        tokio::time::sleep(Duration::from_millis(1200)).await; // bounded delay, never poll
        let a = ProjectStore::connect(&url_a, "00000000-0000-0000-0000-000000000001")
            .await
            .unwrap();
        assert_eq!(
            run_one(&a, &options, &mut processor, &mut clock)
                .await
                .unwrap(),
            Outcome::Completed {
                job_id: committed.job_id.clone()
            }
        );
        let stored = a.latest_snapshot("AI-001", 1).await.unwrap().unwrap();
        assert_eq!(stored["payload"]["denominator"], 2);
        assert_eq!(stored["payload"]["answered"], 1);
        assert_eq!(stored["payload"]["missing"], 1);
        assert_eq!(stored["stale"], false);
        assert!(b.latest_snapshot("AI-001", 1).await.unwrap().is_none());
        assert_eq!(
            run_one(&b, &options, &mut processor, &mut clock)
                .await
                .unwrap(),
            Outcome::Idle
        );
        let replay = a
            .commit_preview(&preview, &p.actor_id, &p.hash, "worker-test")
            .await
            .unwrap();
        assert!(replay.replayed);
        assert_eq!(replay.job_id, committed.job_id);
        assert_eq!(
            run_one(&a, &options, &mut processor, &mut clock)
                .await
                .unwrap(),
            Outcome::Idle
        );
        assert_eq!(
            a.latest_snapshot("AI-001", 1).await.unwrap().unwrap(),
            stored
        );
        let input = a.aggregate_input("AI-001", 1).await.unwrap();
        let id = input["rows"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["external_key"] == "worker-zero")
            .unwrap()["observation_id"]
            .as_str()
            .unwrap();
        let replacement = a
            .correct_observation(
                id,
                &p.actor_id,
                &ObservationInput {
                    external_key: "worker-zero".into(),
                    answer: json!(1),
                    missing_reason: None,
                },
            )
            .await
            .unwrap();
        assert_eq!(
            a.latest_snapshot("AI-001", 1).await.unwrap().unwrap()["stale"],
            true
        );
        assert!(a
            .withdraw_observation(&replacement, &p.actor_id)
            .await
            .unwrap());
        let outcomes = run_until_idle(&a, &options, &mut processor, &mut clock, 10)
            .await
            .unwrap();
        assert!(outcomes
            .iter()
            .any(|o| matches!(o, Outcome::Completed { .. })));
        assert_eq!(outcomes.last(), Some(&Outcome::Idle));
        let after = a.latest_snapshot("AI-001", 1).await.unwrap().unwrap();
        assert_eq!(after["payload"]["denominator"], 1);
        assert_eq!(after["payload"]["missing"], 1);
        assert_eq!(after["stale"], false);
    }
    fn lease() -> storage::JobLease {
        storage::JobLease {
            job_id: "job-1".into(),
            generation: 1,
            attempts: 1,
            kind: "aggregate".into(),
            payload: json!({"question_id":"Q", "question_revision":1}),
        }
    }
    fn input() -> serde_json::Value {
        json!({"project_id":"p", "question_id":"Q", "question_revision":1,"epoch":2,"rows":[
            {"observation_id":"o1","source_id":"s","question_id":"Q","question_revision":1,"answer":false,"missing_reason":null,"observed_at":100},
            {"observation_id":"o2","source_id":"s","question_id":"Q","question_revision":1,"answer":null,"missing_reason":"declined","observed_at":101},
            {"observation_id":"o3","source_id":"s","question_id":"Q","question_revision":1,"answer":0,"missing_reason":null,"observed_at":102}
        ]})
    }
    #[test]
    fn real_processor_produces_reproducible_scoped_snapshot() {
        let mut processor = AggregateProcessor;
        let first = processor.process(&lease(), &input(), 200).unwrap();
        assert_eq!(first.input_epoch, 2);
        assert_eq!(first.payload["denominator"], 3);
        assert_eq!(first.payload["answered"], 2);
        assert_eq!(first.payload["missing"], 1);
        assert_eq!(first.payload["project_id"], "p");
        assert_eq!(first.payload["source_updated_at"], 102);
        let mut shuffled = input();
        shuffled["rows"].as_array_mut().unwrap().reverse();
        let mut second = processor.process(&lease(), &shuffled, 200).unwrap();
        second.payload["snapshot"] = first.payload["snapshot"].clone();
        assert_eq!(first.payload, second.payload);
    }
    #[test]
    fn real_processor_rejects_wrong_revision_malformed_rows_and_duplicate_evidence() {
        let mut processor = AggregateProcessor;
        let mut bad = input();
        bad["question_revision"] = json!(2);
        assert!(matches!(
            processor.process(&lease(), &bad, 200),
            Err(ProcessFailure::InvalidInput)
        ));
        let mut bad = input();
        bad["rows"][0]["question_id"] = json!("foreign");
        assert!(processor.process(&lease(), &bad, 200).is_err());
        let mut bad = input();
        bad["rows"][0].as_object_mut().unwrap().remove("answer");
        assert!(processor.process(&lease(), &bad, 200).is_err());
        let mut bad = input();
        bad["rows"][1]["observation_id"] = json!("o1");
        assert!(matches!(
            processor.process(&lease(), &bad, 200),
            Err(ProcessFailure::InvalidEvidence)
        ));
    }
    #[test]
    fn retry_options_are_seconds_and_bounded() {
        assert!(WorkerOptions::new("w", 0, 1, 10).is_err());
        let options = WorkerOptions::new("w", 30, 2, 60).unwrap();
        assert_eq!(options.retry_seconds(1).unwrap(), 2);
        assert_eq!(options.retry_seconds(2).unwrap(), 4);
        assert_eq!(options.retry_seconds(i32::MAX).unwrap(), 60);
        assert!(options.retry_seconds(0).is_err());
    }
}

fn policy() -> Policy {
    Policy::new(3, 10, 5, 20).unwrap()
}
fn job() -> Job {
    Job::new("project-a", "job-1", 0).unwrap()
}

#[test]
fn claim_reclaim_fences_expired_worker() {
    let j = job();
    let (first, old) = j.claim("worker-a", 0, Mode::Running, policy()).unwrap();
    assert_eq!(first.attempts, 1);
    assert_eq!(
        first.claim("worker-b", 9, Mode::Running, policy()),
        Err(Error::NotReady)
    );
    assert_eq!(first.complete(&old, 10), Err(Error::StaleLease));
    let (second, current) = first
        .claim("worker-b", 10, Mode::Running, policy())
        .unwrap();
    assert_eq!(current.generation, 2);
    assert_eq!(second.complete(&old, 11), Err(Error::StaleLease));
    assert_eq!(
        second.complete(&current, 11).unwrap().state,
        State::Succeeded
    );
    assert_eq!(j.state, State::Queued); // pure transitions never mutate caller
}

#[test]
fn pause_and_drain_refuse_claims_but_finish_inflight() {
    for mode in [Mode::Paused, Mode::Draining] {
        assert_eq!(job().claim("w", 0, mode, policy()), Err(Error::NotRunning));
    }
    let (j, lease) = job().claim("w", 0, Mode::Running, policy()).unwrap();
    assert_eq!(j.complete(&lease, 1).unwrap().state, State::Succeeded);
}

#[test]
fn retries_are_delayed_capped_and_exhausted() {
    let (j, l) = job().claim("w", 0, Mode::Running, policy()).unwrap();
    let j = j.fail(&l, 1, Failure::Retryable, policy()).unwrap();
    assert_eq!(j.available_at, 6);
    assert_eq!(
        j.claim("w", 5, Mode::Running, policy()),
        Err(Error::NotReady)
    );
    let (j, l) = j.claim("w", 6, Mode::Running, policy()).unwrap();
    let j = j.fail(&l, 7, Failure::Retryable, policy()).unwrap();
    assert_eq!(j.available_at, 17);
    let (j, l) = j.claim("w", 17, Mode::Running, policy()).unwrap();
    assert_eq!(
        j.fail(&l, 18, Failure::Retryable, policy()).unwrap().state,
        State::Quarantined
    );
    assert_eq!(policy().backoff(u32::MAX), 20);
}

#[test]
fn crashed_last_attempt_is_quarantined_without_extra_execution() {
    let p = Policy::new(1, 10, 5, 20).unwrap();
    let (j, _) = job().claim("w", 0, Mode::Running, p).unwrap();
    assert_eq!(j.reconcile_expired(9, p), Err(Error::NotReady));
    let j = j.reconcile_expired(10, p).unwrap();
    assert_eq!(j.state, State::Quarantined);
    assert_eq!(j.claim("w", 10, Mode::Running, p), Err(Error::Terminal));
}

#[test]
fn permanent_failure_quarantines_and_wrong_tenant_is_fenced() {
    let (j, l) = job().claim("w", 0, Mode::Running, policy()).unwrap();
    let mut foreign = l.clone();
    foreign.project_id = "project-b".into();
    assert_eq!(j.complete(&foreign, 1), Err(Error::StaleLease));
    let mut wrong_owner = l.clone();
    wrong_owner.owner = "other".into();
    assert_eq!(j.complete(&wrong_owner, 1), Err(Error::StaleLease));
    assert_eq!(
        j.fail(&l, 1, Failure::Permanent, policy()).unwrap().state,
        State::Quarantined
    );
}

#[test]
fn idempotent_effect_replay_requires_identical_scope_input_and_output() {
    let e = Effect {
        project_id: "p".into(),
        key: "aggregate:b1:v1".into(),
        input_revision: "r1".into(),
        payload: "{\"count\":2}".into(),
    };
    assert_eq!(effect_decision(None, &e), Ok(EffectDecision::Insert));
    assert_eq!(effect_decision(Some(&e), &e), Ok(EffectDecision::Replay));
    for field in 0..4 {
        let mut changed = e.clone();
        match field {
            0 => changed.project_id.push('x'),
            1 => changed.key.push('x'),
            2 => changed.input_revision.push('x'),
            _ => changed.payload.push('x'),
        }
        assert_eq!(
            effect_decision(Some(&e), &changed),
            Err(Error::EffectConflict)
        );
    }
}

#[test]
fn renewal_extends_only_live_current_fence() {
    let (j, old) = job().claim("w", 0, Mode::Running, policy()).unwrap();
    let (renewed, current) = j.renew(&old, 5, policy()).unwrap();
    assert_eq!(current.expires_at, 15);
    assert_eq!(current.generation, old.generation);
    assert_eq!(renewed.complete(&old, 6), Err(Error::StaleLease));
    assert_eq!(
        renewed.renew(&current, 15, policy()),
        Err(Error::StaleLease)
    );
    let done = renewed.complete(&current, 14).unwrap();
    assert_eq!(
        done.claim("w", 16, Mode::Running, policy()),
        Err(Error::Terminal)
    );
    assert_eq!(done.complete(&current, 14), Err(Error::StaleLease));
}

#[test]
fn effect_rejects_empty_identity_or_unbounded_payload() {
    let mut e = Effect {
        project_id: "p".into(),
        key: " ".into(),
        input_revision: "r".into(),
        payload: "{}".into(),
    };
    assert_eq!(effect_decision(None, &e), Err(Error::Invalid));
    e.key = "k".into();
    e.payload = "x".repeat(1_048_577);
    assert_eq!(effect_decision(None, &e), Err(Error::Invalid));
}

#[test]
fn invalid_configuration_and_overflow_fail_closed() {
    assert!(Policy::new(0, 10, 5, 20).is_err());
    assert!(Policy::new(3, 0, 5, 20).is_err());
    assert!(Policy::new(3, 10, 21, 20).is_err());
    assert!(Job::new(" ", "j", 0).is_err());
    assert_eq!(
        job().claim("", 0, Mode::Running, policy()),
        Err(Error::Invalid)
    );
    assert_eq!(
        job().claim("w", i64::MAX, Mode::Running, policy()),
        Err(Error::Overflow)
    );
    let mut j = job();
    j.generation = u64::MAX;
    assert_eq!(
        j.claim("w", 0, Mode::Running, policy()),
        Err(Error::Overflow)
    );
}