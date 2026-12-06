#[path = "../src/intake.rs"]
mod intake;

use intake::{
    validate_preview, IntakeError, TrustedContext, CANONICALIZATION_VERSION, MAX_INPUT_BYTES,
    MAX_ROWS, MIN_ROWS,
};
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
        expires_at: 2_000,
    }
}

fn body(rows: serde_json::Value) -> Vec<u8> {
    json!({"rows": rows}).to_string().into_bytes()
}

fn parse(
    raw: &[u8],
    ctx: TrustedContext,
    now: i64,
) -> Result<intake::ValidatedPreview, IntakeError> {
    validate_preview(raw, ctx, now)
}

#[test]
fn accepts_minimum_and_maximum_batch_boundaries() {
    let one = body(json!([{"externalKey":"k0","answer":""}]));
    assert_eq!(parse(&one, context(), 1).unwrap().rows.len(), MIN_ROWS);
    let rows = (0..MAX_ROWS)
        .map(|i| json!({"externalKey":format!("k{i:03}"),"answer":i}))
        .collect::<Vec<_>>();
    assert_eq!(
        parse(&body(json!(rows)), context(), 1).unwrap().rows.len(),
        MAX_ROWS
    );
}

#[test]
fn rejects_empty_or_oversized_batches_and_oversized_raw_json() {
    assert_eq!(
        parse(&body(json!([])), context(), 1),
        Err(IntakeError::InvalidRowCount)
    );
    let rows = (0..=MAX_ROWS)
        .map(|i| json!({"externalKey":format!("k{i:03}"),"answer":i}))
        .collect::<Vec<_>>();
    assert_eq!(
        parse(&body(json!(rows)), context(), 1),
        Err(IntakeError::InvalidRowCount)
    );
    let mut exact_limit = body(json!([{"externalKey":"k","answer":"valid"}]));
    exact_limit.resize(MAX_INPUT_BYTES, b' ');
    assert_eq!(exact_limit.len(), MAX_INPUT_BYTES);
    assert!(parse(&exact_limit, context(), 1).is_ok());

    let mut over_limit = body(json!([{"externalKey":"k","answer":"valid"}]));
    over_limit.resize(MAX_INPUT_BYTES + 1, b' ');
    assert_eq!(over_limit.len(), MAX_INPUT_BYTES + 1);
    assert_eq!(
        parse(&over_limit, context(), 1),
        Err(IntakeError::InputTooLarge)
    );
}

#[test]
fn rejects_mixed_valid_invalid_batch_without_returning_partial_rows() {
    let raw = body(json!([
        {"externalKey":"valid","answer":"yes"},
        {"externalKey":"invalid","answer":null,"missingReason":"  "}
    ]));
    assert_eq!(
        parse(&raw, context(), 1),
        Err(IntakeError::InvalidMissingReason)
    );
}

#[test]
fn canonical_identity_ignores_client_field_and_row_order() {
    let a = br#"{"rows":[{"answer":"yes","externalKey":"b"},{"externalKey":"a","answer":0}]}"#;
    let b = br#"{"rows":[{"externalKey":"a","answer":0},{"externalKey":"b","answer":"yes"}]}"#;
    let left = parse(a, context(), 10).unwrap();
    let right = parse(b, context(), 10).unwrap();
    assert_eq!(left.hash, right.hash);
    assert_eq!(left.canonicalization_version, CANONICALIZATION_VERSION);
    assert_eq!(left.rows[0].external_key, "a");
    assert_eq!(left.rows[1].external_key, "b");
}

#[test]
fn every_trusted_binding_changes_hash() {
    let raw = body(json!([{"externalKey":"key","answer":"value"}]));
    let baseline = parse(&raw, context(), 10).unwrap().hash;
    let mut variants = Vec::new();
    let mut c = context();
    c.actor_id = "actor-b".into();
    variants.push(c);
    let mut c = context();
    c.project_id = "project-b".into();
    variants.push(c);
    let mut c = context();
    c.source_id = "source-b".into();
    variants.push(c);
    let mut c = context();
    c.question_id = "AI-002".into();
    variants.push(c);
    let mut c = context();
    c.question_revision = 4;
    variants.push(c);
    let mut c = context();
    c.consent_scope = "other".into();
    variants.push(c);
    let mut c = context();
    c.consent_version = 4;
    variants.push(c);
    let mut c = context();
    c.expires_at += 1;
    variants.push(c);
    for changed in variants {
        assert_ne!(baseline, parse(&raw, changed, 10).unwrap().hash);
    }
}

#[test]
fn preserves_empty_zero_false_and_explicit_missing() {
    let raw = body(json!([
        {"externalKey":"empty","answer":""},
        {"externalKey":"zero","answer":0},
        {"externalKey":"false","answer":false},
        {"externalKey":"missing","answer":null,"missingReason":"declined"}
    ]));
    let preview = parse(&raw, context(), 1).unwrap();
    assert_eq!(
        preview
            .rows
            .iter()
            .find(|r| r.external_key == "empty")
            .unwrap()
            .answer,
        json!("")
    );
    assert_eq!(
        preview
            .rows
            .iter()
            .find(|r| r.external_key == "zero")
            .unwrap()
            .answer,
        json!(0)
    );
    assert_eq!(
        preview
            .rows
            .iter()
            .find(|r| r.external_key == "false")
            .unwrap()
            .answer,
        json!(false)
    );
    let missing = preview
        .rows
        .iter()
        .find(|r| r.external_key == "missing")
        .unwrap();
    assert!(missing.answer.is_null());
    assert_eq!(missing.missing_reason.as_deref(), Some("declined"));
}

#[test]
fn null_requires_reason_and_non_null_forbids_reason() {
    for row in [
        json!({"externalKey":"k","answer":null}),
        json!({"externalKey":"k","answer":null,"missingReason":" "}),
        json!({"externalKey":"k","answer":"x","missingReason":"declined"}),
    ] {
        assert!(parse(&body(json!([row])), context(), 1).is_err());
    }
}

#[test]
fn rejects_duplicate_keys_unknown_fields_and_non_scalar_answers() {
    let duplicate = body(json!([
        {"externalKey":"same","answer":"one"},
        {"externalKey":"same","answer":"two"}
    ]));
    assert_eq!(
        parse(&duplicate, context(), 1),
        Err(IntakeError::DuplicateExternalKey("same".into()))
    );
    assert!(parse(
        br#"{"rows":[{"externalKey":"k","answer":true,"extra":1}]}"#,
        context(),
        1
    )
    .is_err());
    assert!(parse(br#"{"rows":[],"actorId":"forged"}"#, context(), 1).is_err());
    assert!(parse(
        br#"{"rows":[{"externalKey":"k","answer":[]}]}"#,
        context(),
        1
    )
    .is_err());
}

#[test]
fn rejects_expired_context_and_invalid_context() {
    let raw = body(json!([{"externalKey":"k","answer":"x"}]));
    assert_eq!(parse(&raw, context(), 2_000), Err(IntakeError::Expired));
    let mut invalid = context();
    invalid.question_revision = 0;
    assert_eq!(parse(&raw, invalid, 1), Err(IntakeError::InvalidContext));
}

#[test]
fn rejects_malformed_json_and_non_object_root() {
    assert_eq!(parse(b"{", context(), 1), Err(IntakeError::InvalidJson));
    assert_eq!(parse(b"[]", context(), 1), Err(IntakeError::InvalidRoot));
}