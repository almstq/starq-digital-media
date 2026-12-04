#[path = "../src/intake.rs"]
mod intake;

use intake::*;
use serde_json::json;

fn context() -> TrustedContext {
    TrustedContext {
        actor_id: "actor-a".into(),
        project_id: "project-a".into(),
        source_id: "source-a".into(),
        question_id: "AI-001".into(),
        question_revision: 2,
        consent_scope: "research".into(),
        consent_version: 3,
        expires_at: 2000,
    }
}
fn instrument() -> SyntheticInstrument {
    SyntheticInstrument {
        project_id: "project-a".into(),
        source_id: "source-a".into(),
        question_id: "AI-001".into(),
        question_revision: 2,
        consent_scope: "research".into(),
        consent_version: 3,
        answer_type: AnswerType::Integer { min: 0, max: 10 },
        missing_reasons: vec!["declined".into()],
        active: true,
    }
}
fn preview(answer: serde_json::Value) -> ValidatedPreview {
    validate_preview(
        json!({"rows":[{"externalKey":"a","answer":answer}]})
            .to_string()
            .as_bytes(),
        context(),
        1,
    )
    .unwrap()
}

#[test]
fn known_digest_vector_is_stable() {
    let raw = br#"{"rows":[{"answer":"yes","externalKey":"b"},{"externalKey":"a","answer":0}]}"#;
    let p = validate_preview(raw, context(), 10).unwrap();
    assert_eq!(
        p.hash,
        "4f9cd7fbe48c80a6f01aa04829ae2c693fee4582d2c3cd2aa704c3b0cc28e33a"
    );
}

#[test]
fn typed_instrument_checks_source_scope_revision_and_entire_batch() {
    assert!(validate_instrument(&preview(json!(0)), &instrument()).is_ok());
    assert_eq!(
        validate_instrument(&preview(json!("0")), &instrument()),
        Err(IntakeError::InvalidAnswer)
    );
    assert_eq!(
        validate_instrument(&preview(json!(11)), &instrument()),
        Err(IntakeError::InvalidAnswer)
    );
    let mut spec = instrument();
    spec.source_id = "other".into();
    assert_eq!(
        validate_instrument(&preview(json!(0)), &spec),
        Err(IntakeError::InvalidContext)
    );
    spec = instrument();
    spec.consent_version += 1;
    assert_eq!(
        validate_instrument(&preview(json!(0)), &spec),
        Err(IntakeError::InvalidContext)
    );
    spec = instrument();
    spec.active = false;
    assert_eq!(
        validate_instrument(&preview(json!(0)), &spec),
        Err(IntakeError::InvalidContext)
    );
    let raw = br#"{"rows":[{"externalKey":"a","answer":0},{"externalKey":"b","answer":false}]}"#;
    let p = validate_preview(raw, context(), 1).unwrap();
    assert_eq!(
        validate_instrument(&p, &instrument()),
        Err(IntakeError::InvalidAnswer)
    );
}

#[test]
fn every_approval_binding_is_required_and_integer_bounds_are_inclusive() {
    let p = preview(json!(0));
    let mut variants = Vec::new();
    let mut s = instrument();
    s.project_id = "project-b".into();
    variants.push(s);
    let mut s = instrument();
    s.question_id = "AI-002".into();
    variants.push(s);
    let mut s = instrument();
    s.question_revision += 1;
    variants.push(s);
    let mut s = instrument();
    s.consent_scope = "publication".into();
    variants.push(s);
    for spec in variants {
        assert_eq!(
            validate_instrument(&p, &spec),
            Err(IntakeError::InvalidContext)
        );
    }
    for answer in [json!(0), json!(10)] {
        assert!(validate_instrument(&preview(answer), &instrument()).is_ok());
    }
    for answer in [json!(-1), json!(11), json!(1.5), json!(false), json!("")] {
        assert_eq!(
            validate_instrument(&preview(answer), &instrument()),
            Err(IntakeError::InvalidAnswer)
        );
    }
}

#[test]
fn text_and_choice_contracts_are_exact_without_coercion() {
    let mut spec = instrument();
    spec.answer_type = AnswerType::Text {
        max_bytes: 2,
        allow_empty: false,
    };
    assert!(validate_instrument(&preview(json!("é")), &spec).is_ok());
    assert!(validate_instrument(&preview(json!("éx")), &spec).is_err());
    assert!(validate_instrument(&preview(json!("")), &spec).is_err());
    spec.answer_type = AnswerType::Choice {
        options: vec!["yes".into(), "no".into()],
    };
    assert!(validate_instrument(&preview(json!("yes")), &spec).is_ok());
    for answer in [json!("YES"), json!(" yes"), json!(1)] {
        assert!(validate_instrument(&preview(answer), &spec).is_err());
    }
}

#[test]
fn typed_missing_empty_boolean_and_zero_remain_distinct() {
    let mut spec = instrument();
    spec.answer_type = AnswerType::Text {
        max_bytes: 10,
        allow_empty: true,
    };
    assert!(validate_instrument(&preview(json!("")), &spec).is_ok());
    spec.answer_type = AnswerType::Boolean;
    assert!(validate_instrument(&preview(json!(false)), &spec).is_ok());
    assert!(validate_instrument(&preview(json!(0)), &spec).is_err());
    let raw = br#"{"rows":[{"externalKey":"a","answer":null,"missingReason":"declined"}]}"#;
    let p = validate_preview(raw, context(), 1).unwrap();
    assert!(validate_instrument(&p, &spec).is_ok());
    spec.missing_reasons.clear();
    assert_eq!(
        validate_instrument(&p, &spec),
        Err(IntakeError::InvalidMissingReason)
    );
}

#[test]
fn replay_binding_detects_conflicts_and_foreign_expired_preview() {
    let p = preview(json!(0));
    let binding = CommitBinding {
        preview_id: "preview-a".into(),
        actor_id: "actor-a".into(),
        project_id: "project-a".into(),
        preview_hash: p.hash.clone(),
        idempotency_key: "request-1".into(),
    };
    assert_eq!(
        validate_commit_binding("preview-a", &p, &binding, 1),
        Ok(())
    );
    assert_eq!(
        validate_commit_binding("preview-a", &p, &binding, 2000),
        Err(IntakeError::Expired)
    );
    let mut changed = binding.clone();
    changed.actor_id = "actor-b".into();
    assert_eq!(
        validate_commit_binding("preview-a", &p, &changed, 1),
        Err(IntakeError::InvalidContext)
    );
    changed = binding.clone();
    changed.preview_hash = "a".repeat(64);
    assert_eq!(
        validate_commit_binding("preview-a", &p, &changed, 1),
        Err(IntakeError::ReplayConflict)
    );
    assert_eq!(
        classify_replay(Some(&binding), &binding),
        Ok(ReplayDecision::ExactReplay)
    );
    assert_eq!(
        classify_replay(Some(&binding), &changed),
        Err(IntakeError::ReplayConflict)
    );
    changed = binding.clone();
    changed.preview_id = "preview-b".into();
    assert_eq!(
        validate_commit_binding("preview-a", &p, &changed, 1),
        Err(IntakeError::ReplayConflict)
    );
    assert_eq!(
        classify_replay(Some(&binding), &changed),
        Err(IntakeError::ReplayConflict)
    );
    assert_eq!(classify_replay(None, &binding), Ok(ReplayDecision::New));
}

#[test]
fn replay_policy_rejects_blank_identity_and_malformed_keys() {
    let valid = CommitBinding {
        preview_id: "preview-a".into(),
        actor_id: "actor-a".into(),
        project_id: "project-a".into(),
        preview_hash: "a".repeat(64),
        idempotency_key: "request-1".into(),
    };
    for key in [
        "".to_string(),
        " ".into(),
        "x".repeat(129),
        "request/1".into(),
    ] {
        let mut incoming = valid.clone();
        incoming.idempotency_key = key;
        assert!(classify_replay(None, &incoming).is_err());
    }
    let mut incoming = valid;
    incoming.preview_id.clear();
    assert!(classify_replay(None, &incoming).is_err());
}

#[test]
fn preview_digest_distinguishes_key_value_type_and_missing_reason() {
    let mut hashes = std::collections::BTreeSet::new();
    for row in [
        json!({"externalKey":"a","answer":0}),
        json!({"externalKey":"a","answer":false}),
        json!({"externalKey":"a","answer":""}),
        json!({"externalKey":"b","answer":0}),
        json!({"externalKey":"a","answer":null,"missingReason":"declined"}),
        json!({"externalKey":"a","answer":null,"missingReason":"unavailable"}),
    ] {
        let raw = json!({"rows":[row]}).to_string();
        assert!(hashes.insert(validate_preview(raw.as_bytes(), context(), 1).unwrap().hash));
    }
    assert_eq!(hashes.len(), 6);
}

#[test]
fn correction_and_withdrawal_require_current_same_project_lineage() {
    let current = ObservationHead {
        project_id: "project-a".into(),
        observation_id: "obs-a".into(),
        revision: 2,
        withdrawn: false,
    };
    let request = LineageChange {
        observation_id: "obs-a".into(),
        expected_revision: 2,
        operation: LineageOperation::Correct,
    };
    assert_eq!(
        validate_lineage_change("project-a", &current, &request),
        Ok(3)
    );
    assert!(validate_lineage_change("project-b", &current, &request).is_err());
    let mut stale = request.clone();
    stale.expected_revision = 1;
    assert_eq!(
        validate_lineage_change("project-a", &current, &stale),
        Err(IntakeError::ReplayConflict)
    );
    let mut withdrawn = current.clone();
    withdrawn.withdrawn = true;
    assert!(validate_lineage_change("project-a", &withdrawn, &request).is_err());
    let mut overflow = current.clone();
    overflow.revision = u32::MAX;
    let mut latest = request.clone();
    latest.expected_revision = u32::MAX;
    assert_eq!(
        validate_lineage_change("project-a", &overflow, &latest),
        Err(IntakeError::ReplayConflict)
    );
    let mut withdrawal = request;
    withdrawal.operation = LineageOperation::Withdraw;
    assert_eq!(
        validate_lineage_change("project-a", &current, &withdrawal),
        Ok(3)
    );
}