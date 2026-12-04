//! Synthetic-only HTTP adapter. Manager wires these handlers and supplies a
//! server-configured identity/store/instrument registry. No Account integration.
//! No client project, actor, approval, expiry or digest is trusted for previews.
use crate::intake::{self, IntakeError, SyntheticInstrument, TrustedContext};
use crate::storage::{ObservationInput, PreviewInput, ProjectStore, StorageError};
use crate::synthetic_auth::{Principal, SyntheticAuth};
use axum::{
    body::to_bytes,
    extract::{Path, Request, State},
    http::{header, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

pub const MAX_COMMIT_BYTES: usize = 1024;
pub const PREVIEW_TTL_SECONDS: i64 = 300;

/// Configured stores must be independently restricted to their declared project.
/// Credentials are owned exclusively by the manager's synthetic_auth module.
pub struct IntakeHttpState {
    auth: Arc<SyntheticAuth>,
    stores: Vec<(String, Arc<ProjectStore>)>,
    instruments: Vec<SyntheticInstrument>,
}

impl IntakeHttpState {
    pub fn new(
        auth: Arc<SyntheticAuth>,
        stores: Vec<(String, Arc<ProjectStore>)>,
        instruments: Vec<SyntheticInstrument>,
    ) -> Result<Self, &'static str> {
        if stores.is_empty()
            || stores.len() > 16
            || instruments.is_empty()
            || instruments.len() > 128
        {
            return Err("invalid synthetic registry size");
        }
        for (i, (project_id, _)) in stores.iter().enumerate() {
            if !canonical_uuid(project_id)
                || stores[..i].iter().any(|(other, _)| other == project_id)
            {
                return Err("invalid synthetic store configuration");
            }
        }
        for (i, instrument) in instruments.iter().enumerate() {
            if !stores
                .iter()
                .any(|(project, _)| project == &instrument.project_id)
                || !canonical_uuid(&instrument.source_id)
                || instruments[..i].iter().any(|other| {
                    other.project_id == instrument.project_id
                        && other.source_id == instrument.source_id
                        && other.question_id == instrument.question_id
                        && other.question_revision == instrument.question_revision
                })
            {
                return Err("ambiguous or unbound synthetic instrument configuration");
            }
        }
        Ok(Self {
            auth,
            stores,
            instruments,
        })
    }

    fn authenticate(&self, request: &Request) -> Result<(Principal, Arc<ProjectStore>), HttpError> {
        let principal = self
            .auth
            .authenticate(request.headers())
            .ok_or(HttpError(StatusCode::UNAUTHORIZED, "unauthorized"))?;
        if !matches!(principal.role.as_str(), "researcher" | "admin") {
            return Err(HttpError(StatusCode::FORBIDDEN, "forbidden"));
        }
        let store = self
            .stores
            .iter()
            .find(|(project, _)| project == &principal.project_id)
            .map(|(_, store)| Arc::clone(store))
            .ok_or(HttpError(StatusCode::FORBIDDEN, "forbidden"))?;
        Ok((principal, store))
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PreviewRequest {
    pub source_id: String,
    pub question_id: String,
    pub question_revision: u32,
    pub consent_scope: String,
    pub consent_version: u32,
    pub rows: Value,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CommitRequest {
    pub preview_id: String,
    pub preview_hash: String,
    pub idempotency_key: String,
}

pub fn parse_preview(raw: &[u8]) -> Result<PreviewRequest, IntakeError> {
    if raw.len() > intake::MAX_INPUT_BYTES {
        return Err(IntakeError::InputTooLarge);
    }
    let request: PreviewRequest =
        serde_json::from_slice(raw).map_err(|_| IntakeError::InvalidJson)?;
    if !canonical_uuid(&request.source_id)
        || request.question_id.trim().is_empty()
        || request.question_id.len() > 128
        || request.question_revision == 0
        || request.question_revision > i32::MAX as u32
        || request.consent_scope.trim().is_empty()
        || request.consent_scope.len() > 128
        || request.consent_version == 0
        || request.consent_version > i32::MAX as u32
    {
        return Err(IntakeError::InvalidContext);
    }
    Ok(request)
}

pub fn parse_commit(raw: &[u8]) -> Result<CommitRequest, IntakeError> {
    if raw.len() > MAX_COMMIT_BYTES {
        return Err(IntakeError::InputTooLarge);
    }
    let request: CommitRequest =
        serde_json::from_slice(raw).map_err(|_| IntakeError::InvalidJson)?;
    if !canonical_uuid(&request.preview_id)
        || request.preview_hash.len() != 64
        || !request
            .preview_hash
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        || !intake::valid_idempotency_key(&request.idempotency_key)
    {
        return Err(IntakeError::InvalidField("commit"));
    }
    Ok(request)
}

fn canonical_uuid(id: &str) -> bool {
    id.len() == 36
        && id.bytes().enumerate().all(|(i, b)| {
            if [8, 13, 18, 23].contains(&i) {
                b == b'-'
            } else {
                b.is_ascii_digit() || (b'a'..=b'f').contains(&b)
            }
        })
}

fn now() -> Result<i64, HttpError> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|d| i64::try_from(d.as_secs()).ok())
        .ok_or(HttpError(
            StatusCode::SERVICE_UNAVAILABLE,
            "clock_unavailable",
        ))
}

async fn bounded_body(request: Request, limit: usize) -> Result<Vec<u8>, HttpError> {
    if request
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(';').next())
        .map(str::trim)
        != Some("application/json")
    {
        return Err(HttpError(
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "application_json_required",
        ));
    }
    to_bytes(request.into_body(), limit)
        .await
        .map(|bytes| bytes.to_vec())
        .map_err(|_| HttpError(StatusCode::PAYLOAD_TOO_LARGE, "body_limit_exceeded"))
}

fn success(status: StatusCode, body: Value) -> Response {
    (status, [(header::CACHE_CONTROL, "no-store")], Json(body)).into_response()
}

pub struct HttpError(pub StatusCode, pub &'static str);
impl std::fmt::Debug for HttpError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("HttpError")
            .field(&self.0)
            .field(&self.1)
            .finish()
    }
}
impl IntoResponse for HttpError {
    fn into_response(self) -> Response {
        (
            self.0,
            [(header::CACHE_CONTROL, "no-store")],
            Json(json!({"error":self.1})),
        )
            .into_response()
    }
}
impl From<IntakeError> for HttpError {
    fn from(error: IntakeError) -> Self {
        match error {
            IntakeError::InputTooLarge => {
                Self(StatusCode::PAYLOAD_TOO_LARGE, "body_limit_exceeded")
            }
            IntakeError::Expired => Self(StatusCode::GONE, "preview_expired"),
            IntakeError::ReplayConflict => Self(StatusCode::CONFLICT, "conflict"),
            _ => Self(StatusCode::UNPROCESSABLE_ENTITY, "invalid_intake"),
        }
    }
}
impl From<StorageError> for HttpError {
    fn from(error: StorageError) -> Self {
        match error {
            StorageError::InvalidInput => Self(StatusCode::UNPROCESSABLE_ENTITY, "invalid_intake"),
            StorageError::Forbidden => Self(StatusCode::FORBIDDEN, "forbidden"),
            StorageError::Conflict | StorageError::Stale => Self(StatusCode::CONFLICT, "conflict"),
            StorageError::Expired => Self(StatusCode::GONE, "preview_expired"),
            StorageError::InvalidTarget | StorageError::Database(_) => {
                Self(StatusCode::SERVICE_UNAVAILABLE, "storage_unavailable")
            }
        }
    }
}

/// POST /api/synthetic/intake/preview
pub async fn preview(
    State(state): State<Arc<IntakeHttpState>>,
    request: Request,
) -> Result<Response, HttpError> {
    let (identity, store) = state.authenticate(&request)?;
    let raw = bounded_body(request, intake::MAX_INPUT_BYTES).await?;
    let request = parse_preview(&raw)?;
    let instrument = state
        .instruments
        .iter()
        .find(|spec| {
            spec.project_id == identity.project_id
                && spec.source_id == request.source_id
                && spec.question_id == request.question_id
                && spec.question_revision == request.question_revision
        })
        .ok_or(HttpError(
            StatusCode::UNPROCESSABLE_ENTITY,
            "unapproved_instrument",
        ))?;
    let context = TrustedContext {
        actor_id: identity.actor_id.clone(),
        project_id: identity.project_id.clone(),
        source_id: request.source_id,
        question_id: request.question_id,
        question_revision: request.question_revision,
        consent_scope: request.consent_scope,
        consent_version: request.consent_version,
        expires_at: now()?.checked_add(PREVIEW_TTL_SECONDS).ok_or(HttpError(
            StatusCode::SERVICE_UNAVAILABLE,
            "clock_unavailable",
        ))?,
    };
    let validated = intake::validate_preview(
        &serde_json::to_vec(&json!({"rows": request.rows}))
            .map_err(|_| IntakeError::InvalidJson)?,
        context,
        now()?,
    )?;
    intake::validate_instrument(&validated, instrument)?;
    let c = &validated.context;
    let input = PreviewInput {
        actor_id: c.actor_id.clone(),
        source_id: c.source_id.clone(),
        question_id: c.question_id.clone(),
        question_revision: c.question_revision as i32,
        consent_scope: c.consent_scope.clone(),
        consent_version: c.consent_version as i32,
        expires_at: c.expires_at,
        hash: validated.hash.clone(),
        rows: validated
            .rows
            .iter()
            .map(|r| ObservationInput {
                external_key: r.external_key.clone(),
                answer: r.answer.clone(),
                missing_reason: r.missing_reason.clone(),
            })
            .collect(),
    };
    let preview_id = store.save_preview(&input).await?;
    Ok(success(
        StatusCode::CREATED,
        json!({"previewId":preview_id,"previewHash":validated.hash,
        "expiresAt":c.expires_at,"rowCount":validated.rows.len(),"canonicalizationVersion":intake::CANONICALIZATION_VERSION,"synthetic":true}),
    ))
}

/// POST /api/synthetic/intake/commit; successful replay may outlive preview TTL.
/// Storage, not an HTTP cache, is the authority for expiry and exact replay.
pub async fn commit(
    State(state): State<Arc<IntakeHttpState>>,
    request: Request,
) -> Result<Response, HttpError> {
    let (identity, store) = state.authenticate(&request)?;
    let request = parse_commit(&bounded_body(request, MAX_COMMIT_BYTES).await?)?;
    let result = store
        .commit_preview(
            &request.preview_id,
            &identity.actor_id,
            &request.preview_hash,
            &request.idempotency_key,
        )
        .await?;
    Ok(success(
        if result.replayed {
            StatusCode::OK
        } else {
            StatusCode::CREATED
        },
        json!({"batchId":result.batch_id,"jobId":result.job_id,"rowCount":result.row_count,"replayed":result.replayed,"synthetic":true}),
    ))
}

/// POST /api/synthetic/intake/observations/{observation_id}/withdraw
pub async fn withdraw(
    State(state): State<Arc<IntakeHttpState>>,
    Path(observation_id): Path<String>,
    request: Request,
) -> Result<Response, HttpError> {
    let (identity, store) = state.authenticate(&request)?;
    if !canonical_uuid(&observation_id) {
        return Err(HttpError(
            StatusCode::UNPROCESSABLE_ENTITY,
            "invalid_observation",
        ));
    }
    let raw = bounded_body(request, MAX_COMMIT_BYTES).await?;
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Empty {}
    let _: Empty = serde_json::from_slice(&raw).map_err(|_| IntakeError::InvalidJson)?;
    let changed = store
        .withdraw_observation(&observation_id, &identity.actor_id)
        .await?;
    Ok(withdrawal_response(changed))
}

fn withdrawal_response(changed: bool) -> Response {
    success(
        StatusCode::OK,
        json!({"changed":changed,"derivedResultsInvalidated":changed,"synthetic":true}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::Request as HttpRequest;
    use axum::{routing::post, Router};
    use tower::ServiceExt;

    fn state(role: &str) -> Arc<IntakeHttpState> {
        let config = json!({"synthetic":true,"identities":[{
            "token":"x".repeat(40),
            "actor_id":"00000000-0000-0000-0000-000000000001",
            "project_id":"00000000-0000-0000-0000-000000000002",
            "role":role
        }]});
        Arc::new(IntakeHttpState {
            auth: Arc::new(SyntheticAuth::from_json(&config.to_string()).unwrap()),
            stores: vec![],
            instruments: vec![],
        })
    }

    #[tokio::test]
    async fn no_auth_is_rejected_before_body_parsing_or_storage() {
        let app = Router::new()
            .route("/preview", post(preview))
            .with_state(state("researcher"));
        let response = app
            .oneshot(
                HttpRequest::post("/preview")
                    .body(Body::from(vec![b'x'; intake::MAX_INPUT_BYTES + 1]))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
        assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
    }

    #[tokio::test]
    async fn authenticated_analyst_cannot_write_and_unbound_project_has_no_fallback() {
        for role in ["analyst", "researcher", "admin"] {
            let app = Router::new()
                .route("/commit", post(commit))
                .with_state(state(role));
            let response = app
                .oneshot(
                    HttpRequest::post("/commit")
                        .header(header::AUTHORIZATION, format!("Bearer {}", "x".repeat(40)))
                        .header("x-project-id", "00000000-0000-0000-0000-000000000003")
                        .body(Body::from("{}"))
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(response.status(), StatusCode::FORBIDDEN, "{role}");
        }
    }

    #[tokio::test]
    async fn bounded_reader_accepts_exact_limit_rejects_overflow_and_media_type() {
        let exact = HttpRequest::post("/")
            .header(header::CONTENT_TYPE, "application/json; charset=utf-8")
            .body(Body::from(vec![b' '; MAX_COMMIT_BYTES]))
            .unwrap();
        assert_eq!(
            bounded_body(exact, MAX_COMMIT_BYTES).await.unwrap().len(),
            MAX_COMMIT_BYTES
        );
        let oversized = HttpRequest::post("/")
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(vec![b' '; MAX_COMMIT_BYTES + 1]))
            .unwrap();
        assert_eq!(
            bounded_body(oversized, MAX_COMMIT_BYTES)
                .await
                .unwrap_err()
                .0,
            StatusCode::PAYLOAD_TOO_LARGE
        );
        let wrong = HttpRequest::post("/").body(Body::from("{}")).unwrap();
        assert_eq!(
            bounded_body(wrong, MAX_COMMIT_BYTES).await.unwrap_err().0,
            StatusCode::UNSUPPORTED_MEDIA_TYPE
        );
    }

    #[tokio::test]
    async fn storage_error_never_exposes_sql_or_credentials() {
        let response = HttpError::from(StorageError::Database(sqlx::Error::Protocol(
            "private SQL and credentials".into(),
        )))
        .into_response();
        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
        let body = to_bytes(response.into_body(), 1024).await.unwrap();
        assert_eq!(
            serde_json::from_slice::<Value>(&body).unwrap(),
            json!({"error":"storage_unavailable"})
        );
    }

    #[tokio::test]
    async fn no_op_withdrawal_does_not_claim_target_was_withdrawn() {
        let body = to_bytes(withdrawal_response(false).into_body(), 1024)
            .await
            .unwrap();
        let value: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(value["changed"], false);
        assert_eq!(value["derivedResultsInvalidated"], false);
        assert!(value.get("withdrawn").is_none());
        let body = to_bytes(withdrawal_response(true).into_body(), 1024)
            .await
            .unwrap();
        let value: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(value["changed"], true);
        assert_eq!(value["derivedResultsInvalidated"], true);
    }
}