#[path = "../src/intake.rs"]
mod intake;
#[path = "../src/intake_http.rs"]
mod intake_http;
#[path = "../src/storage.rs"]
mod storage;
#[path = "../src/synthetic_auth.rs"]
mod synthetic_auth;

use intake_http::{parse_commit, parse_preview, PreviewRequest, MAX_COMMIT_BYTES};
use serde_json::json;

fn request() -> serde_json::Value {
    json!({"sourceId":"00000000-0000-0000-0000-000000000001",
        "questionId":"AI-001", "questionRevision":2,
        "consentScope":"research", "consentVersion":3,
        "rows":[{"externalKey":"a","answer":0}]})
}

#[test]
fn preview_http_contract_rejects_client_authority_and_unknown_fields() {
    let good = request();
    let parsed: PreviewRequest = parse_preview(good.to_string().as_bytes()).unwrap();
    assert_eq!(parsed.question_revision, 2);
    for field in ["projectId", "actorId", "expiresAt", "hash", "synthetic"] {
        let mut forged = good.clone();
        forged[field] = json!("forged");
        assert!(
            parse_preview(forged.to_string().as_bytes()).is_err(),
            "{field}"
        );
    }
}

#[test]
fn commit_contract_is_bounded_and_exact_hash_only() {
    let body = json!({"previewId":"00000000-0000-0000-0000-000000000002",
        "previewHash":"a".repeat(64), "idempotencyKey":"request-1"});
    assert!(parse_commit(body.to_string().as_bytes()).is_ok());
    for hash in ["A".repeat(64), "a".repeat(63), "g".repeat(64)] {
        let mut invalid = body.clone();
        invalid["previewHash"] = json!(hash);
        assert!(parse_commit(invalid.to_string().as_bytes()).is_err());
    }
    let mut forged = body.clone();
    forged["projectId"] = json!("other");
    assert!(parse_commit(forged.to_string().as_bytes()).is_err());
    let mut blank = body;
    blank["idempotencyKey"] = json!(" ");
    assert!(parse_commit(blank.to_string().as_bytes()).is_err());
    assert!(parse_commit(&vec![b' '; MAX_COMMIT_BYTES + 1]).is_err());
}

#[test]
fn preview_wire_rejects_missing_zero_and_duplicate_metadata() {
    let mut zero = request();
    zero["questionRevision"] = json!(0);
    assert!(parse_preview(zero.to_string().as_bytes()).is_err());
    zero = request();
    zero["consentVersion"] = json!(0);
    assert!(parse_preview(zero.to_string().as_bytes()).is_err());
    for field in [
        "sourceId",
        "questionId",
        "questionRevision",
        "consentScope",
        "consentVersion",
        "rows",
    ] {
        let mut missing = request();
        missing.as_object_mut().unwrap().remove(field);
        assert!(
            parse_preview(missing.to_string().as_bytes()).is_err(),
            "{field}"
        );
    }
    for field in ["questionRevision", "consentVersion"] {
        let mut overflow = request();
        overflow[field] = json!(i32::MAX as u64 + 1);
        assert!(parse_preview(overflow.to_string().as_bytes()).is_err());
    }
    let mut too_large = request().to_string().into_bytes();
    too_large.resize(intake::MAX_INPUT_BYTES + 1, b' ');
    assert!(parse_preview(&too_large).is_err());
    let duplicate = br#"{"sourceId":"00000000-0000-0000-0000-000000000001","questionId":"AI-001","questionRevision":1,"questionRevision":2,"consentScope":"research","consentVersion":3,"rows":[]}"#;
    assert!(parse_preview(duplicate).is_err());
}