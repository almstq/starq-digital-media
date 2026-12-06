//! Pure SI-05 JSON intake, approved instrument checks and preview/replay/lineage policy.
//!
//! No IO, persistence, authentication, live consent lookup or transactional commit.
//! `TrustedContext` and `SyntheticInstrument` come from the trusted HTTP adapter,
//! never client authority. Storage must enforce current consent and atomic effects.
//! A well-formed context alone proves neither authorization nor live consent.

use serde_json::{Map, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::fmt::{self, Write as FmtWrite};

/// Version of the deterministic preview serialization and SHA-256 identity.
pub const CANONICALIZATION_VERSION: u32 = 1;
/// Maximum size of the raw JSON request, measured in bytes.
pub const MAX_INPUT_BYTES: usize = 64 * 1024;
/// Minimum and maximum accepted batch sizes.
pub const MIN_ROWS: usize = 1;
pub const MAX_ROWS: usize = 100;

/// All authority-bearing and binding values come from a separate trusted caller argument.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrustedContext {
    pub actor_id: String,
    pub project_id: String,
    pub source_id: String,
    pub question_id: String,
    pub question_revision: u32,
    pub consent_scope: String,
    pub consent_version: u32,
    /// Unix timestamp in seconds; this is the preview's expiry, not current time.
    pub expires_at: i64,
}

/// Parsed row accepted by the pure validator.
#[derive(Clone, Debug, PartialEq)]
pub struct IntakeRow {
    pub external_key: String,
    pub answer: Value,
    pub missing_reason: Option<String>,
}

/// Validated, canonically ordered preview input and digest.
#[derive(Clone, Debug, PartialEq)]
pub struct ValidatedPreview {
    pub canonicalization_version: u32,
    pub context: TrustedContext,
    pub rows: Vec<IntakeRow>,
    /// Lowercase hexadecimal SHA-256 of the versioned canonical representation.
    pub hash: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum IntakeError {
    InputTooLarge,
    InvalidJson,
    InvalidContext,
    Expired,
    InvalidRoot,
    UnknownField(String),
    MissingField(&'static str),
    InvalidField(&'static str),
    InvalidRowCount,
    DuplicateExternalKey(String),
    InvalidAnswer,
    InvalidMissingReason,
    Canonicalization,
    ReplayConflict,
}

impl fmt::Display for IntakeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InputTooLarge => write!(f, "JSON input exceeds the 64 KiB limit"),
            Self::InvalidJson => write!(f, "invalid JSON"),
            Self::InvalidContext => write!(f, "invalid trusted preview context"),
            Self::Expired => write!(f, "preview expiry must be later than current time"),
            Self::InvalidRoot => write!(f, "request must be a JSON object"),
            Self::UnknownField(field) => write!(f, "unknown field: {field}"),
            Self::MissingField(field) => write!(f, "missing required field: {field}"),
            Self::InvalidField(field) => write!(f, "invalid field: {field}"),
            Self::InvalidRowCount => write!(f, "batch must contain between 1 and 100 rows"),
            Self::DuplicateExternalKey(key) => write!(f, "duplicate external key: {key}"),
            Self::InvalidAnswer => write!(
                f,
                "answer must be a scalar string, number, boolean, or null"
            ),
            Self::InvalidMissingReason => write!(
                f,
                "null answer requires a nonblank missingReason; other answers forbid it"
            ),
            Self::Canonicalization => write!(f, "could not canonicalize validated input"),
            Self::ReplayConflict => write!(f, "request conflicts with current evidence identity"),
        }
    }
}

impl std::error::Error for IntakeError {}

/// Parse bounded client JSON, validate all rows without dropping any, sort rows by
/// external key, and hash the explicit versioned canonical representation.
/// `now_unix_seconds` is injected to make expiry checks deterministic in tests.
pub fn validate_preview(
    raw_json: &[u8],
    context: TrustedContext,
    now_unix_seconds: i64,
) -> Result<ValidatedPreview, IntakeError> {
    if raw_json.len() > MAX_INPUT_BYTES {
        return Err(IntakeError::InputTooLarge);
    }
    validate_context(&context)?;
    if context.expires_at <= now_unix_seconds {
        return Err(IntakeError::Expired);
    }

    let body: Value = serde_json::from_slice(raw_json).map_err(|_| IntakeError::InvalidJson)?;
    let mut root = match body {
        Value::Object(object) => object,
        _ => return Err(IntakeError::InvalidRoot),
    };
    reject_unknown(&mut root, &["rows"])?;
    let rows_value = root
        .remove("rows")
        .ok_or(IntakeError::MissingField("rows"))?;
    let input_rows = rows_value
        .as_array()
        .ok_or(IntakeError::InvalidField("rows"))?;
    if !(MIN_ROWS..=MAX_ROWS).contains(&input_rows.len()) {
        return Err(IntakeError::InvalidRowCount);
    }

    let mut rows = Vec::with_capacity(input_rows.len());
    let mut keys = BTreeSet::new();
    for row_value in input_rows {
        let mut row = match row_value {
            Value::Object(object) => object.clone(),
            _ => return Err(IntakeError::InvalidField("row")),
        };
        reject_unknown(&mut row, &["externalKey", "answer", "missingReason"])?;
        let external_key = take_nonblank_string(&mut row, "externalKey")?;
        if external_key.len() > 256 {
            return Err(IntakeError::InvalidField("externalKey"));
        }
        if !keys.insert(external_key.clone()) {
            return Err(IntakeError::DuplicateExternalKey(external_key));
        }
        let answer = row
            .remove("answer")
            .ok_or(IntakeError::MissingField("answer"))?;
        if !is_scalar_answer(&answer) {
            return Err(IntakeError::InvalidAnswer);
        }
        let missing_reason = match (answer.is_null(), row.remove("missingReason")) {
            (true, Some(Value::String(reason)))
                if !reason.trim().is_empty() && reason.len() <= 128 =>
            {
                Some(reason)
            }
            (true, _) => return Err(IntakeError::InvalidMissingReason),
            (false, None) => None,
            (false, Some(_)) => return Err(IntakeError::InvalidMissingReason),
        };
        rows.push(IntakeRow {
            external_key,
            answer,
            missing_reason,
        });
    }
    rows.sort_by(|a, b| a.external_key.cmp(&b.external_key));

    let mut preview = ValidatedPreview {
        canonicalization_version: CANONICALIZATION_VERSION,
        context,
        rows,
        hash: String::new(),
    };
    let canonical = canonical_bytes(&preview)?;
    preview.hash = to_hex(&Sha256::digest(canonical));
    Ok(preview)
}

fn validate_context(context: &TrustedContext) -> Result<(), IntakeError> {
    if context.actor_id.trim().is_empty()
        || context.project_id.trim().is_empty()
        || context.source_id.trim().is_empty()
        || context.question_id.trim().is_empty()
        || context.question_revision == 0
        || context.consent_scope.trim().is_empty()
        || context.consent_version == 0
        || context.expires_at <= 0
    {
        return Err(IntakeError::InvalidContext);
    }
    Ok(())
}

fn reject_unknown(object: &mut Map<String, Value>, allowed: &[&str]) -> Result<(), IntakeError> {
    if let Some(field) = object.keys().find(|key| !allowed.contains(&key.as_str())) {
        return Err(IntakeError::UnknownField(field.clone()));
    }
    Ok(())
}

fn take_nonblank_string(
    object: &mut Map<String, Value>,
    field: &'static str,
) -> Result<String, IntakeError> {
    match object.remove(field) {
        None => Err(IntakeError::MissingField(field)),
        Some(Value::String(value)) if !value.trim().is_empty() => Ok(value),
        _ => Err(IntakeError::InvalidField(field)),
    }
}

fn is_scalar_answer(value: &Value) -> bool {
    match value {
        Value::Null | Value::String(_) | Value::Bool(_) => true,
        Value::Number(number) => {
            number.is_i64() || number.is_u64() || number.as_f64().is_some_and(f64::is_finite)
        }
        Value::Array(_) | Value::Object(_) => false,
    }
}

// Canonical JSON uses a fixed field order, sorted row order and normalized JSON scalar
// representation. Context fields are deliberately explicit so every binding affects identity.
fn canonical_bytes(preview: &ValidatedPreview) -> Result<Vec<u8>, IntakeError> {
    let context = &preview.context;
    // Serialize object keys in explicit lexical order rather than depending on the
    // serde_json map feature configuration; this byte representation is versioned.
    let mut output = String::new();
    write!(
        output,
        "{{\"canonicalizationVersion\":{},\"context\":{{\"actorId\":{},\"consentScope\":{},\"consentVersion\":{},\"expiresAt\":{},\"projectId\":{},\"questionId\":{},\"questionRevision\":{},\"sourceId\":{}}},\"rows\":[",
        preview.canonicalization_version,
        serde_json::to_string(&context.actor_id).map_err(|_| IntakeError::Canonicalization)?,
        serde_json::to_string(&context.consent_scope).map_err(|_| IntakeError::Canonicalization)?,
        context.consent_version,
        context.expires_at,
        serde_json::to_string(&context.project_id).map_err(|_| IntakeError::Canonicalization)?,
        serde_json::to_string(&context.question_id).map_err(|_| IntakeError::Canonicalization)?,
        context.question_revision,
        serde_json::to_string(&context.source_id).map_err(|_| IntakeError::Canonicalization)?,
    )
    .map_err(|_| IntakeError::Canonicalization)?;
    for (index, row) in preview.rows.iter().enumerate() {
        if index > 0 {
            output.push(',');
        }
        write!(
            output,
            "{{\"answer\":{},\"externalKey\":{}",
            serde_json::to_string(&row.answer).map_err(|_| IntakeError::Canonicalization)?,
            serde_json::to_string(&row.external_key).map_err(|_| IntakeError::Canonicalization)?,
        )
        .map_err(|_| IntakeError::Canonicalization)?;
        if let Some(reason) = &row.missing_reason {
            write!(
                output,
                ",\"missingReason\":{}",
                serde_json::to_string(reason).map_err(|_| IntakeError::Canonicalization)?,
            )
            .map_err(|_| IntakeError::Canonicalization)?;
        }
        output.push('}');
    }
    output.push_str("]}");
    Ok(output.into_bytes())
}

fn to_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut output = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        output.push(HEX[(byte >> 4) as usize] as char);
        output.push(HEX[(byte & 0x0f) as usize] as char);
    }
    output
}

/// Server-approved synthetic instrument; never deserialize this from client JSON.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SyntheticInstrument {
    pub project_id: String,
    pub source_id: String,
    pub question_id: String,
    pub question_revision: u32,
    pub consent_scope: String,
    pub consent_version: u32,
    pub answer_type: AnswerType,
    pub missing_reasons: Vec<String>,
    pub active: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AnswerType {
    Boolean,
    Integer { min: i64, max: i64 },
    Text { max_bytes: usize, allow_empty: bool },
    Choice { options: Vec<String> },
}

/// Validate every row against the exact approved source/question/consent revision.
/// Empty strings, zero, false and explicit missing are deliberately not coerced.
pub fn validate_instrument(
    preview: &ValidatedPreview,
    instrument: &SyntheticInstrument,
) -> Result<(), IntakeError> {
    let c = &preview.context;
    if !instrument.active
        || c.project_id != instrument.project_id
        || c.source_id != instrument.source_id
        || c.question_id != instrument.question_id
        || c.question_revision != instrument.question_revision
        || c.consent_scope != instrument.consent_scope
        || c.consent_version != instrument.consent_version
    {
        return Err(IntakeError::InvalidContext);
    }
    for row in &preview.rows {
        if row.answer.is_null() {
            if !row
                .missing_reason
                .as_ref()
                .is_some_and(|reason| instrument.missing_reasons.contains(reason))
            {
                return Err(IntakeError::InvalidMissingReason);
            }
            continue;
        }
        let valid = match &instrument.answer_type {
            AnswerType::Boolean => row.answer.is_boolean(),
            AnswerType::Integer { min, max } => row
                .answer
                .as_i64()
                .is_some_and(|n| min <= max && n >= *min && n <= *max),
            AnswerType::Text {
                max_bytes,
                allow_empty,
            } => row
                .answer
                .as_str()
                .is_some_and(|s| s.len() <= *max_bytes && (*allow_empty || !s.is_empty())),
            AnswerType::Choice { options } => row
                .answer
                .as_str()
                .is_some_and(|s| options.iter().any(|option| option == s)),
        };
        if !valid {
            return Err(IntakeError::InvalidAnswer);
        }
    }
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommitBinding {
    pub preview_id: String,
    pub actor_id: String,
    pub project_id: String,
    pub preview_hash: String,
    pub idempotency_key: String,
}

/// This is a preflight only. The storage transaction must repeat expiry/identity
/// checks while locking the saved preview and idempotency key.
pub fn validate_commit_binding(
    saved_preview_id: &str,
    preview: &ValidatedPreview,
    binding: &CommitBinding,
    now: i64,
) -> Result<(), IntakeError> {
    if binding.actor_id != preview.context.actor_id
        || binding.project_id != preview.context.project_id
    {
        return Err(IntakeError::InvalidContext);
    }
    if binding.preview_id != saved_preview_id
        || saved_preview_id.trim().is_empty()
        || binding.preview_hash != preview.hash
    {
        return Err(IntakeError::ReplayConflict);
    }
    if !valid_idempotency_key(&binding.idempotency_key) {
        return Err(IntakeError::InvalidField("idempotencyKey"));
    }
    if preview.context.expires_at <= now {
        return Err(IntakeError::Expired);
    }
    Ok(())
}

pub fn valid_idempotency_key(key: &str) -> bool {
    !key.is_empty()
        && key.len() <= 128
        && key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.:".contains(&b))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReplayDecision {
    New,
    ExactReplay,
}

/// Caller supplies the record found by (project, idempotency key), under a lock.
/// Successful replay returns the original receipt without creating new effects.
pub fn classify_replay(
    existing: Option<&CommitBinding>,
    incoming: &CommitBinding,
) -> Result<ReplayDecision, IntakeError> {
    if incoming.preview_id.trim().is_empty()
        || incoming.preview_id.len() > 128
        || incoming.actor_id.trim().is_empty()
        || incoming.project_id.trim().is_empty()
        || incoming.preview_hash.len() != 64
        || !incoming
            .preview_hash
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        || !valid_idempotency_key(&incoming.idempotency_key)
    {
        return Err(IntakeError::InvalidField("commit"));
    }
    match existing {
        None => Ok(ReplayDecision::New),
        Some(saved) if saved == incoming => Ok(ReplayDecision::ExactReplay),
        Some(_) => Err(IntakeError::ReplayConflict),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ObservationHead {
    pub project_id: String,
    pub observation_id: String,
    pub revision: u32,
    pub withdrawn: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineageOperation {
    Correct,
    Withdraw,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LineageChange {
    pub observation_id: String,
    pub expected_revision: u32,
    pub operation: LineageOperation,
}

/// Both operations increment lineage and invalidate all derived results. Storage
/// must atomically append the revision, mark old evidence unavailable, enqueue
/// recomputation and audit metadata. A withdrawn head cannot be resurrected.
pub fn validate_lineage_change(
    project_id: &str,
    current: &ObservationHead,
    request: &LineageChange,
) -> Result<u32, IntakeError> {
    if project_id.is_empty()
        || project_id != current.project_id
        || request.observation_id != current.observation_id
    {
        return Err(IntakeError::InvalidContext);
    }
    if current.withdrawn || current.revision == 0 || request.expected_revision != current.revision {
        return Err(IntakeError::ReplayConflict);
    }
    current
        .revision
        .checked_add(1)
        .ok_or(IntakeError::ReplayConflict)
}