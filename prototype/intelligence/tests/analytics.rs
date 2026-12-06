#[path = "../src/analytics.rs"]
mod analytics;
use analytics::*;
use serde_json::{json, Value};

fn context() -> SnapshotContext {
    SnapshotContext {
        snapshot: "snap-1".into(),
        data_revision: "rev-1".into(),
        project_id: "synthetic-a".into(),
        question_id: "Q-AI".into(),
        question_revision: 1,
        computed_at: 1_796_360_400,
        source_updated_at: None,
        job: JobInfo {
            id: None,
            status: JobStatus::Unavailable,
        },
        categories: vec![
            json!("yes"),
            json!("no"),
            json!(0),
            json!(""),
            json!("unused"),
        ],
    }
}
fn oracle() -> Vec<Observation> {
    (0..100)
        .map(|i| {
            let answer = match i % 10 {
                0 => Value::Null,
                1 => json!(""),
                2 => json!(0),
                3..=6 => json!("yes"),
                _ => json!("no"),
            };
            Observation {
                project_id: if i < 60 { "synthetic-a" } else { "synthetic-b" }.into(),
                observation_id: format!("obs-{i:03}"),
                source_id: "fixture".into(),
                question_id: "Q-AI".into(),
                question_revision: 1,
                missing_reason: answer.is_null().then(|| "not_answered".into()),
                answer,
                active: true,
            }
        })
        .collect()
}
#[test]
fn hundred_observation_oracle_separates_projects_and_null_zero_empty() {
    let rows = oracle();
    assert_eq!(rows.len(), 100);
    let a = aggregate(context(), &rows).unwrap();
    assert_eq!((a.denominator, a.answered, a.missing), (60, 54, 6));
    for (value, count) in [
        (Value::Null, 6),
        (json!(""), 6),
        (json!(0), 6),
        (json!("yes"), 24),
        (json!("no"), 18),
        (json!("unused"), 0),
    ] {
        assert_eq!(
            a.items.iter().find(|b| b.answer == value).unwrap().count,
            count
        );
    }
    let mut c = context();
    c.project_id = "synthetic-b".into();
    let b = aggregate(c, &rows).unwrap();
    assert_eq!((b.denominator, b.missing), (40, 4));
    assert_eq!(a.sources, vec!["fixture"]);
    let mut reversed = rows;
    reversed.reverse();
    assert_eq!(a, aggregate(context(), &reversed).unwrap());
}

#[test]
fn paging_is_complete_stable_and_fails_closed() {
    let snapshot = aggregate(context(), &oracle()).unwrap();
    let mut collected = vec![];
    let mut offset = 0;
    loop {
        let page = snapshot
            .page("synthetic-a", "snap-1", "rev-1", offset, 2)
            .unwrap();
        assert_eq!((page.denominator, page.total_groups), (60, 6));
        collected.extend(page.items);
        match page.next_offset {
            Some(next) => offset = next,
            None => break,
        }
    }
    assert_eq!(collected, snapshot.items);
    for (project, handle, epoch) in [
        ("synthetic-b", "snap-1", "rev-1"),
        ("synthetic-a", "other", "rev-1"),
        ("synthetic-a", "snap-1", "rev-2"),
    ] {
        assert_eq!(
            snapshot.page(project, handle, epoch, 0, 2).unwrap_err(),
            AnalyticsError::SnapshotUnavailable
        );
    }
    for (offset, limit) in [(0, 0), (0, 101), (6, 2), (usize::MAX, 2)] {
        assert_eq!(
            snapshot
                .page("synthetic-a", "snap-1", "rev-1", offset, limit)
                .unwrap_err(),
            AnalyticsError::InvalidPage
        );
    }
}
#[test]
fn correction_and_withdrawal_invalidate_then_recompute_exactly() {
    let mut rows = oracle();
    let old = aggregate(context(), &rows).unwrap();
    // Repository-equivalent canonical replacement: supersede old; append corrected row.
    rows[3].active = false;
    let mut corrected = rows[3].clone();
    corrected.active = true;
    corrected.observation_id = "correction-003".into();
    corrected.answer = json!("no");
    rows.push(corrected);
    let mut c = context();
    c.snapshot = "snap-2".into();
    c.data_revision = "rev-2".into();
    let fresh = aggregate(c, &rows).unwrap();
    assert_eq!(fresh.denominator, 60);
    assert_eq!(
        fresh
            .items
            .iter()
            .find(|b| b.answer == json!("yes"))
            .unwrap()
            .count,
        23
    );
    assert_eq!(
        fresh
            .items
            .iter()
            .find(|b| b.answer == json!("no"))
            .unwrap()
            .count,
        19
    );
    assert_eq!(
        old.page("synthetic-a", "snap-1", "rev-2", 0, 50)
            .unwrap_err(),
        AnalyticsError::SnapshotUnavailable
    );
    rows[0].active = false;
    let mut c = context();
    c.snapshot = "snap-3".into();
    c.data_revision = "rev-3".into();
    let withdrawn = aggregate(c, &rows).unwrap();
    assert_eq!(
        (withdrawn.denominator, withdrawn.answered, withdrawn.missing),
        (59, 54, 5)
    );
    assert_eq!(
        fresh
            .page("synthetic-a", "snap-2", "rev-3", 0, 50)
            .unwrap_err(),
        AnalyticsError::SnapshotUnavailable
    );
}
#[test]
fn revisions_missing_reasons_and_scalar_types_do_not_coalesce() {
    let mut rows = oracle();
    rows.truncate(6);
    rows[0].missing_reason = Some("declined".into());
    rows[1].answer = Value::Null;
    rows[1].missing_reason = Some("not_answered".into());
    rows[2].answer = json!(0);
    rows[3].answer = json!("0");
    rows[4].answer = json!(false);
    rows[5].question_revision = 2;
    let mut c = context();
    c.categories.clear();
    let s = aggregate(c.clone(), &rows).unwrap();
    assert_eq!((s.denominator, s.missing, s.items.len()), (5, 2, 5));
    assert_ne!(s.items[0].missing_reason, s.items[1].missing_reason);
    c.question_revision = 2;
    assert_eq!(aggregate(c, &rows).unwrap().denominator, 1);
}
#[test]
fn empty_has_known_zero_denominator_and_unknown_freshness_job() {
    let s = aggregate(context(), &[]).unwrap();
    assert_eq!((s.denominator, s.answered, s.missing), (0, 0, 0));
    assert!(s.sources.is_empty());
    assert!(s.items.iter().all(|b| b.count == 0));
    assert_eq!(s.context.source_updated_at, None);
    assert_eq!(s.context.job.status, JobStatus::Unavailable);
    let mut c = context();
    c.categories.clear();
    let empty = aggregate(c, &[]).unwrap();
    assert!(empty
        .page("synthetic-a", "snap-1", "rev-1", 0, 50)
        .unwrap()
        .items
        .is_empty());
}
#[test]
fn invalid_evidence_is_not_silently_dropped() {
    let rows = oracle();
    for mut bad in [rows[0].clone(), rows[1].clone(), rows[2].clone()] {
        bad.answer = match bad.answer {
            Value::Null => json!([]),
            Value::String(_) => json!({"bad":true}),
            _ => Value::Null,
        };
        assert_eq!(
            aggregate(context(), &[bad]).unwrap_err(),
            AnalyticsError::InvalidEvidence
        );
    }
    assert_eq!(
        aggregate(context(), &[rows[0].clone(), rows[0].clone()]).unwrap_err(),
        AnalyticsError::DuplicateEvidence
    );
    let mut bad = rows[0].clone();
    bad.missing_reason = None;
    assert_eq!(
        aggregate(context(), &[bad]).unwrap_err(),
        AnalyticsError::InvalidEvidence
    );
    let mut c = context();
    c.categories.push(json!("yes"));
    assert_eq!(
        aggregate(c, &rows).unwrap_err(),
        AnalyticsError::InvalidContext
    );
    let mut c = context();
    c.job.status = JobStatus::Succeeded;
    assert_eq!(
        aggregate(c, &rows).unwrap_err(),
        AnalyticsError::InvalidContext
    );
    let mut c = context();
    c.source_updated_at = Some(c.computed_at + 1);
    assert_eq!(
        aggregate(c, &rows).unwrap_err(),
        AnalyticsError::InvalidContext
    );
    let excess = vec![rows[0].clone(); MAX_RECORDS + 1];
    assert_eq!(
        aggregate(context(), &excess).unwrap_err(),
        AnalyticsError::LimitExceeded
    );
}
#[test]
fn persisted_snapshot_roundtrip_preserves_paging_contract() {
    let original = aggregate(context(), &oracle()).unwrap();
    let payload = serde_json::to_value(&original).unwrap();
    assert!(payload.get("categories").is_none());
    let restored: Snapshot = serde_json::from_value(payload).unwrap();
    assert_eq!(
        original
            .page("synthetic-a", "snap-1", "rev-1", 0, 50)
            .unwrap()
            .items,
        restored
            .page("synthetic-a", "snap-1", "rev-1", 0, 50)
            .unwrap()
            .items
    );
}