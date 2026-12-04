//! Manager-owned, opt-in synthetic composition. Never migrates or falls back.
use crate::{analytics, intake, intake_http, jobs, storage, synthetic_auth};
use axum::{
    extract::{Query, Request, State},
    http::{header, StatusCode},
    response::{Html, IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{sync::Arc, time::{Duration, SystemTime, UNIX_EPOCH}};

pub const PROJECTS: [&str; 2] = [
    "00000000-0000-0000-0000-000000000001",
    "00000000-0000-0000-0000-000000000002",
];
const SOURCES: [&str; 2] = [
    "10000000-0000-0000-0000-000000000001",
    "10000000-0000-0000-0000-000000000002",
];

pub async fn serve() -> Result<(), Box<dyn std::error::Error>> {
    let state = Pipeline::from_environment().await?;
    let app = state.router()?;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:8789").await?;
    let (shutdown, receiver) = tokio::sync::watch::channel(false);
    let worker = tokio::spawn(Arc::clone(&state).worker(receiver));
    let result = axum::serve(listener, app).with_graceful_shutdown(async move {
        let _ = tokio::signal::ctrl_c().await;
        let _ = shutdown.send(true);
    }).await;
    worker.abort();
    result?;
    Ok(())
}

pub struct Pipeline {
    auth: Arc<synthetic_auth::SyntheticAuth>,
    stores: Vec<(String, Arc<storage::ProjectStore>)>,
}

impl Pipeline {
    /// Explicit private environment only. Refusal never enters the legacy SQLite app.
    pub async fn from_environment() -> Result<Arc<Self>, &'static str> {
        if std::env::var("STARQ_SYNTHETIC_ONLY").as_deref() != Ok("1") {
            return Err("Explicit synthetic-only operation required");
        }
        let raw = std::env::var("STARQ_SYNTHETIC_AUTH_JSON")
            .map_err(|_| "Explicit synthetic identity configuration required")?;
        let auth = Arc::new(synthetic_auth::SyntheticAuth::from_json(&raw)?);
        let mut stores = Vec::new();
        for (project, key) in PROJECTS.iter().zip(["SI04_TEST_URL_A", "SI04_TEST_URL_B"]) {
            let url = std::env::var(key).map_err(|_| "Explicit restricted connection required")?;
            let store = storage::ProjectStore::connect(&url, project)
                .await.map_err(|_| "Synthetic storage identity unavailable")?;
            stores.push((project.to_string(), Arc::new(store)));
        }
        Ok(Arc::new(Self { auth, stores }))
    }

    pub fn router(self: &Arc<Self>) -> Result<Router, &'static str> {
        let instruments = PROJECTS.iter().zip(SOURCES).map(|(project, source)| {
            intake::SyntheticInstrument {
                project_id: project.to_string(), source_id: source.into(),
                question_id: "AI-001".into(), question_revision: 1,
                consent_scope: "research".into(), consent_version: 1,
                answer_type: intake::AnswerType::Integer { min: 0, max: 5 },
                missing_reasons: vec!["not_observed".into(), "declined".into()], active: true,
            }
        }).collect();
        let intake_state = Arc::new(intake_http::IntakeHttpState::new(
            Arc::clone(&self.auth), self.stores.clone(), instruments,
        )?);
        let intake_router = Router::new()
            .route("/api/synthetic/intake/preview", post(intake_http::preview))
            .route("/api/synthetic/intake/commit", post(intake_http::commit))
            .route("/api/synthetic/intake/observations/{observation_id}/withdraw", post(intake_http::withdraw))
            .with_state(intake_state);
        Ok(Router::new()
            .route("/", get(view))
            .route("/pipeline", get(view))
            .route("/health", get(|| async { "synthetic" }))
            .route("/pipeline/analytics", get(analytics_page))
            .with_state(Arc::clone(self))
            .merge(intake_router))
    }

    /// One serialized worker across the two restricted project pools, bounded each tick.
    /// Shutdown cancels unfinished work: its durable lease is reclaimed after expiry.
    pub async fn worker(self: Arc<Self>, mut shutdown: tokio::sync::watch::Receiver<bool>) {
        let Ok(options) = jobs::postgres::WorkerOptions::new("mission-worker", 30, 1, 30) else { return };
        let mut tick = tokio::time::interval(Duration::from_millis(500));
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            tokio::select! {
                biased;
                changed = shutdown.changed() => {
                    if changed.is_err() || *shutdown.borrow() { return; }
                }
                _ = tick.tick() => {
                    for (_, store) in &self.stores {
                        let mut processor = jobs::postgres::AggregateProcessor;
                        let mut clock = now;
                        // Do not print database errors: they may include sensitive context.
                        if jobs::postgres::run_until_idle(store, &options, &mut processor, &mut clock, 4).await.is_err() {
                            eprintln!("Synthetic worker temporarily unavailable; durable work retained");
                        }
                    }
                }
            }
        }
    }
}

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).ok()
        .and_then(|d| i64::try_from(d.as_secs()).ok()).unwrap_or(-1)
}

async fn view() -> impl IntoResponse {
    ([(header::CACHE_CONTROL, "no-store"), (header::REFERRER_POLICY, "no-referrer")],
     Html(include_str!("../ui/pipeline.html")))
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct AnalyticsQuery {
    project_id: String,
    question_id: String,
    question_revision: i32,
    snapshot: Option<String>,
    offset: Option<usize>,
    limit: Option<usize>,
}

fn error(status: StatusCode, code: &'static str) -> Response {
    (status, [(header::CACHE_CONTROL, "no-store")], Json(json!({"error":code}))).into_response()
}

fn page(snapshot: Value, q: &AnalyticsQuery) -> Result<analytics::Page, StatusCode> {
    let offset = q.offset.unwrap_or(0);
    if q.question_revision <= 0 || q.question_id.trim().is_empty() || q.question_id.len() > 256
        || (offset > 0 && q.snapshot.is_none()) {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }
    if snapshot["stale"].as_bool() != Some(false) {
        return Err(StatusCode::CONFLICT);
    }
    let snapshot: analytics::Snapshot = serde_json::from_value(snapshot["payload"].clone())
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    if snapshot.context.snapshot != snapshot_id {
        return Err(StatusCode::SERVICE_UNAVAILABLE);
    }
    if snapshot.context.project_id != q.project_id || snapshot.context.question_id != q.question_id
        || snapshot.context.question_revision != q.question_revision as u32 {
        return Err(StatusCode::SERVICE_UNAVAILABLE);
    }
    let handle = q.snapshot.as_deref().unwrap_or(&snapshot.context.snapshot);
    snapshot.page(&q.project_id, handle, &snapshot.context.data_revision, offset, q.limit.unwrap_or(50))
        .map_err(|e| match e {
            analytics::AnalyticsError::SnapshotUnavailable => StatusCode::CONFLICT,
            _ => StatusCode::UNPROCESSABLE_ENTITY,
        })
}

async fn analytics_page(State(state): State<Arc<Pipeline>>, Query(q): Query<AnalyticsQuery>, request: Request) -> Response {
    let Some(principal) = state.auth.authenticate(request.headers()) else {
        return error(StatusCode::UNAUTHORIZED, "unauthorized");
    };
    if principal.project_id != q.project_id {
        return error(StatusCode::FORBIDDEN, "forbidden");
    }
    let Some((_, store)) = state.stores.iter().find(|(project, _)| project == &principal.project_id) else {
        return error(StatusCode::FORBIDDEN, "forbidden");
    };
    if q.question_revision <= 0 || q.question_id.trim().is_empty() || q.question_id.len() > 256 {
        return error(StatusCode::UNPROCESSABLE_ENTITY, "invalid_scope");
    }
    match store.latest_snapshot(&q.question_id, q.question_revision).await {
        Ok(Some(snapshot)) => match page(snapshot, &q) {
            Ok(page) => ([(header::CACHE_CONTROL, "no-store")], Json(page)).into_response(),
            Err(status) => error(status, "snapshot_unavailable"),
        },
        Ok(None) => error(StatusCode::SERVICE_UNAVAILABLE, "snapshot_not_computed"),
        Err(_) => error(StatusCode::SERVICE_UNAVAILABLE, "storage_unavailable"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{body::Body, http::Request as HttpRequest};
    use tower::ServiceExt;

    fn query() -> AnalyticsQuery {
        AnalyticsQuery { project_id: PROJECTS[0].into(), question_id: "AI-001".into(),
            question_revision: 1, snapshot: None, offset: None, limit: None }
    }
    fn snapshot() -> Value {
        json!({"stale":false,"payload":{
            "snapshot":"job:1","data_revision":"1","project_id":PROJECTS[0],
            "question_id":"AI-001","question_revision":1,"computed_at":100,
            "source_updated_at":null,"job":{"id":"job","status":"succeeded"},
            "sources":[],"denominator":0,"answered":0,"missing":0,"items":[]
        }})
    }
    #[test]
    fn durable_page_rejects_stale_handle_scope_and_unpinned_pages() {
        let mut q = query();
        assert_eq!(page(snapshot(), &q).unwrap().denominator, 0);
        let mut stale = snapshot(); stale["stale"] = json!(true);
        assert_eq!(page(stale, &q).unwrap_err(), StatusCode::CONFLICT);
        q.snapshot = Some("old-job:0".into());
        assert_eq!(page(snapshot(), &q).unwrap_err(), StatusCode::CONFLICT);
        q = query(); q.question_revision = 2;
        assert_eq!(page(snapshot(), &q).unwrap_err(), StatusCode::SERVICE_UNAVAILABLE);
        q = query(); q.offset = Some(1);
        assert_eq!(page(snapshot(), &q).unwrap_err(), StatusCode::UNPROCESSABLE_ENTITY);
    }
    #[tokio::test]
    async fn analytics_authorizes_before_any_store_access() {
        let auth = synthetic_auth::SyntheticAuth::from_json(&json!({"synthetic":true,"identities":[{
            "token":"x".repeat(40),"actor_id":"synthetic-test","project_id":PROJECTS[0],"role":"analyst"
        }]}).to_string()).unwrap();
        let state = Arc::new(Pipeline { auth:Arc::new(auth), stores:vec![] });
        let router = Router::new().route("/pipeline/analytics",get(analytics_page)).with_state(state);
        let path = format!("/pipeline/analytics?project_id={}&question_id=AI-001&question_revision=1",PROJECTS[1]);
        for (token, status) in [(None,StatusCode::UNAUTHORIZED),(Some("x".repeat(40)),StatusCode::FORBIDDEN)] {
            let mut req = HttpRequest::get(&path);
            if let Some(token) = token { req = req.header(header::AUTHORIZATION,format!("Bearer {token}")); }
            let response = router.clone().oneshot(req.body(Body::empty()).unwrap()).await.unwrap();
            assert_eq!(response.status(),status);
            assert_eq!(response.headers()[header::CACHE_CONTROL],"no-store");
        }
    }
}
