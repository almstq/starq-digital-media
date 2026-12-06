//! Operator-gated real SQLx regression. No service startup, migrations, DDL or credential defaults.
//! Fresh fixture only: postgres/tests/storage_fixture.sql, explicit URLs for two restricted logins.
//! RED/GREEN execution deferred until manager allocates build and DB resources.
#[path = "../src/storage.rs"]
mod storage;
use serde_json::json;
use sqlx::Row;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use storage::{ObservationInput, PreviewInput, ProjectStore, SnapshotInput, StorageError};

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64
}
fn row(key: &str, answer: serde_json::Value) -> ObservationInput {
    ObservationInput {
        external_key: key.into(),
        missing_reason: if answer.is_null() {
            Some("declined".into())
        } else {
            None
        },
        answer,
    }
}
fn preview(key: &str) -> PreviewInput {
    PreviewInput {
        actor_id: "synthetic-researcher".into(),
        source_id: "10000000-0000-0000-0000-000000000001".into(),
        question_id: "AI-001".into(),
        question_revision: 1,
        consent_scope: "research".into(),
        consent_version: 1,
        expires_at: now() + 600,
        hash: "a".repeat(64),
        rows: vec![row(key, json!(0)), row("missing", json!(null))],
    }
}
#[tokio::test]
#[ignore = "requires manager-authorized fresh isolated PG17 fixture; run --ignored --test-threads=1"]
async fn durable_intake_fenced_jobs_lineage_and_snapshot_regressions() {
    let url_a = std::env::var("SI04_TEST_URL_A").expect("explicit test URL A required");
    let url_b = std::env::var("SI04_TEST_URL_B").expect("explicit test URL B required");
    let a = ProjectStore::connect(&url_a, "00000000-0000-0000-0000-000000000001")
        .await
        .unwrap();
    let b = ProjectStore::connect(&url_b, "00000000-0000-0000-0000-000000000002")
        .await
        .unwrap();
    assert!(
        ProjectStore::connect(&url_a, "00000000-0000-0000-0000-000000000002")
            .await
            .is_err()
    );
    let pool = sqlx::postgres::PgPoolOptions::new()
        .max_connections(1)
        .connect(&url_a)
        .await
        .unwrap();
    assert!(sqlx::query("UPDATE si04.consents SET active=false")
        .execute(&pool)
        .await
        .is_err());
    assert!(sqlx::query("UPDATE si04.instruments SET approved=false")
        .execute(&pool)
        .await
        .is_err());
    sqlx::query("SELECT set_config('starq.project_id',$1,false)")
        .bind("00000000-0000-0000-0000-000000000002")
        .execute(&pool)
        .await
        .unwrap();
    let bound: String = sqlx::query_scalar("SELECT si04.bound_project()::text")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(bound, "00000000-0000-0000-0000-000000000001");
    let visible: i64 = sqlx::query_scalar("SELECT count(*) FROM si04.projects")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(visible, 1);
    let mut p = preview("zero");
    p.consent_version = 2;
    assert!(matches!(
        a.save_preview(&p).await,
        Err(StorageError::Forbidden)
    ));
    p.consent_version = 1;
    let mut invalid = p.clone();
    invalid.rows[0].answer = json!("wrong type");
    assert!(matches!(
        a.save_preview(&invalid).await,
        Err(StorageError::InvalidInput)
    ));
    invalid.rows[0].answer = json!(6);
    assert!(matches!(
        a.save_preview(&invalid).await,
        Err(StorageError::InvalidInput)
    ));
    let mut short = p.clone();
    short.expires_at = now() + 2;
    let short_id = a.save_preview(&short).await.unwrap();
    tokio::time::sleep(Duration::from_millis(2200)).await;
    assert!(matches!(
        a.commit_preview(&short_id, &p.actor_id, &p.hash, "expired")
            .await,
        Err(StorageError::Expired)
    ));
    let id = a.save_preview(&p).await.unwrap();
    assert!(matches!(
        b.commit_preview(&id, &p.actor_id, &p.hash, "k").await,
        Err(StorageError::Forbidden)
    ));
    assert!(matches!(
        a.commit_preview(&id, "foreign-actor", &p.hash, "k").await,
        Err(StorageError::Conflict)
    ));
    let (left, right) = tokio::join!(
        a.commit_preview(&id, &p.actor_id, &p.hash, "k"),
        a.commit_preview(&id, &p.actor_id, &p.hash, "k")
    );
    let left = left.unwrap();
    let right = right.unwrap();
    assert_eq!(left.batch_id, right.batch_id);
    assert_ne!(left.replayed, right.replayed);
    assert_eq!(left.row_count, 2);
    assert!(matches!(
        a.commit_preview(&id, &p.actor_id, &"b".repeat(64), "k")
            .await,
        Err(StorageError::Conflict)
    ));
    assert!(matches!(
        a.commit_preview(&id, &p.actor_id, &p.hash, "other-key")
            .await,
        Err(StorageError::Conflict)
    ));
    let duplicate = a.save_preview(&p).await.unwrap();
    assert!(matches!(
        a.commit_preview(&duplicate, &p.actor_id, &p.hash, "dup")
            .await,
        Err(StorageError::Conflict)
    ));
    let batches: i64 = sqlx::query_scalar("SELECT count(*) FROM si04.import_batches")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(
        batches, 1,
        "failed duplicate import must roll back its batch"
    );
    assert_eq!(
        a.aggregate_input("AI-001", 1).await.unwrap()["rows"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    assert!(b.aggregate_input("AI-001", 1).await.unwrap()["rows"]
        .as_array()
        .unwrap()
        .is_empty());
    a.set_paused(true).await.unwrap();
    assert!(a.claim_job("w", 60).await.unwrap().is_none());
    a.set_paused(false).await.unwrap();
    let first = a.claim_job("w-old", 1).await.unwrap().unwrap();
    assert!(a.claim_job("w-other", 60).await.unwrap().is_none());
    tokio::time::sleep(Duration::from_millis(1200)).await;
    let second = a.claim_job("w-new", 60).await.unwrap().unwrap();
    assert_eq!(first.job_id, second.job_id);
    assert!(second.generation > first.generation);
    assert!(!a.renew_job(&first, "w-old", 60).await.unwrap());
    assert!(!a.fail_job(&first, "w-old", 0).await.unwrap());
    assert!(!a
        .complete_job(&first, "w-old", "aggregate", None)
        .await
        .unwrap());
    assert!(a.fail_job(&second, "w-new", 0).await.unwrap());
    let third = a.claim_job("w", 60).await.unwrap().unwrap();
    assert_eq!(third.attempts, 3);
    let input = a.aggregate_input("AI-001", 1).await.unwrap();
    let snapshot = SnapshotInput {
        question_id: "AI-001".into(),
        question_revision: 1,
        input_epoch: input["epoch"].as_i64().unwrap(),
        payload: json!({"denominator":2,"missing":1,"zero":1}),
        snapshot_id: "88888888-8888-8888-8888-888888888888".into(),
    };
    assert!(a
        .complete_job(&third, "w", "aggregate", Some(&snapshot))
        .await
        .unwrap());
    assert!(!a
        .complete_job(&third, "w", "aggregate", Some(&snapshot))
        .await
        .unwrap());
    assert_eq!(
        a.latest_snapshot("AI-001", 1).await.unwrap().unwrap()["stale"],
        false
    );
    assert_eq!(
        a.latest_snapshot("AI-001", 1).await.unwrap().unwrap()["input_manifest"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    let zero = input["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["external_key"] == "zero")
        .unwrap()["observation_id"]
        .as_str()
        .unwrap();
    let replacement = a
        .correct_observation(zero, &p.actor_id, &row("zero", json!(1)))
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
    assert!(!a
        .withdraw_observation(&replacement, &p.actor_id)
        .await
        .unwrap());
    assert_eq!(
        a.aggregate_input("AI-001", 1).await.unwrap()["rows"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    let history = sqlx::query("SELECT count(*) AS n FROM si04.observation_events")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(history.get::<i64, _>("n"), 2);
    // Withdrawal is not permission to ingest the same source key again.
    let mut resurrection = p.clone();
    resurrection.rows = vec![row("zero", json!(0))];
    let resurrect = a.save_preview(&resurrection).await.unwrap();
    assert!(matches!(
        a.commit_preview(&resurrect, &p.actor_id, &p.hash, "resurrect")
            .await,
        Err(StorageError::Conflict)
    ));
    // A stale aggregate must not leave an effect or success state.
    let lease = a.claim_job("stale", 60).await.unwrap().unwrap();
    assert!(matches!(
        a.complete_job(&lease, "stale", "aggregate", Some(&snapshot))
            .await,
        Err(StorageError::Stale)
    ));
    let effects: i64 =
        sqlx::query_scalar("SELECT count(*) FROM si04.job_effects WHERE job_id=$1::text::uuid")
            .bind(&lease.job_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(effects, 0);
    assert!(a.fail_job(&lease, "stale", 0).await.unwrap());
    // Retry exhaustion is durable, bounded and does not consume the next job.
    for attempt in 2..=5 {
        let retry = a.claim_job("retry", 60).await.unwrap().unwrap();
        assert_eq!(retry.job_id, lease.job_id);
        assert_eq!(retry.attempts, attempt);
        assert!(a.fail_job(&retry, "retry", 0).await.unwrap());
    }
    let state: String =
        sqlx::query_scalar("SELECT state FROM si04.jobs WHERE job_id=$1::text::uuid")
            .bind(&lease.job_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(state, "quarantined");
    let next = a.claim_job("next", 60).await.unwrap().unwrap();
    assert_ne!(next.job_id, lease.job_id);
    // Reconnect sees exact replay and active rows: no in-memory persistence substitute.
    drop(a);
    let restarted = ProjectStore::connect(&url_a, "00000000-0000-0000-0000-000000000001")
        .await
        .unwrap();
    assert_eq!(
        restarted
            .commit_preview(&id, &p.actor_id, &p.hash, "k")
            .await
            .unwrap()
            .batch_id,
        left.batch_id
    );
    assert_eq!(
        restarted.aggregate_input("AI-001", 1).await.unwrap()["rows"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
}