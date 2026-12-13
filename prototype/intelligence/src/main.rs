use axum::{
    extract::{DefaultBodyLimit, Multipart, Path, Query, State},
    http::{header, HeaderMap, StatusCode},
    response::{Html, Response},
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::{sqlite::SqlitePoolOptions, Row, SqlitePool};
use std::time::{SystemTime, UNIX_EPOCH};

// ── Data models ──────────────────────────────────────────────────────

#[derive(Deserialize)]
struct Observation {
    source: String,
    external_key: String,
    question: String,
    answer: Option<String>,
}

#[derive(Serialize, sqlx::FromRow)]
struct Count {
    question: String,
    answer: Option<String>,
    count: i64,
}

type ApiError = (StatusCode, &'static str);

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

fn now_iso() -> String {
    now_secs().to_string()
}

const MAX_UPLOAD: usize = 10 * 1024 * 1024;
const OBJECT_ROOT: &str = if cfg!(test) {
    "target/test-objects"
} else {
    "data/objects"
};
// Types a browser cannot execute as script. SVG and HTML are deliberately absent.
const MEDIA_TYPES: [&str; 9] = [
    "image/jpeg",
    "image/png",
    "image/gif",
    "image/webp",
    "video/mp4",
    "video/webm",
    "audio/mpeg",
    "audio/ogg",
    "audio/wav",
];

/// 128 random bits from SQLite's generator: unguessable and unique across restarts.
async fn rand_id(db: &SqlitePool) -> Result<String, ApiError> {
    sqlx::query_scalar("SELECT lower(hex(randomblob(16)))")
        .fetch_one(db)
        .await
        .map_err(db_error)
}

fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn db_error(_: sqlx::Error) -> ApiError {
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        "Database operation failed",
    )
}

async fn init(url: &str) -> Result<SqlitePool, sqlx::Error> {
    let db = SqlitePoolOptions::new()
        .max_connections(1)
        .connect(url)
        .await?;
    sqlx::query(
        "CREATE TABLE IF NOT EXISTS observations (
            source TEXT NOT NULL,
            external_key TEXT NOT NULL,
            question TEXT NOT NULL,
            answer TEXT,
            PRIMARY KEY(source,external_key)
        )",
    )
    .execute(&db)
    .await?;

    sqlx::query(
        "CREATE TABLE IF NOT EXISTS posts (
            id TEXT PRIMARY KEY,
            slug TEXT UNIQUE NOT NULL,
            title TEXT NOT NULL,
            body TEXT NOT NULL,
            state TEXT NOT NULL DEFAULT 'draft',
            author_account_id TEXT NOT NULL,
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL,
            published_at TEXT,
            content_hash TEXT NOT NULL DEFAULT '',
            current_revision INTEGER NOT NULL DEFAULT 1
        )",
    )
    .execute(&db)
    .await?;

    sqlx::query(
        "CREATE TABLE IF NOT EXISTS publications (
            post_id TEXT NOT NULL,
            revision INTEGER NOT NULL,
            content_hash TEXT NOT NULL,
            asset_hashes TEXT NOT NULL,
            published_at TEXT NOT NULL,
            published_by TEXT NOT NULL,
            PRIMARY KEY(post_id, revision),
            FOREIGN KEY(post_id) REFERENCES posts(id)
        )",
    )
    .execute(&db)
    .await?;

    sqlx::query(
        "CREATE TABLE IF NOT EXISTS media_assets (
            id TEXT PRIMARY KEY,
            post_id TEXT NOT NULL,
            object_key TEXT NOT NULL,
            mime TEXT NOT NULL,
            byte_length INTEGER NOT NULL,
            sha256 TEXT NOT NULL,
            alt_text TEXT,
            seq INTEGER NOT NULL DEFAULT 0,
            status TEXT NOT NULL DEFAULT 'pending',
            created_at TEXT NOT NULL,
            FOREIGN KEY(post_id) REFERENCES posts(id)
        )",
    )
    .execute(&db)
    .await?;

    sqlx::query(
        "CREATE TABLE IF NOT EXISTS sessions (
            id TEXT PRIMARY KEY,
            account_id TEXT NOT NULL,
            created_at TEXT NOT NULL,
            expires_at TEXT NOT NULL
        )",
    )
    .execute(&db)
    .await?;

    std::fs::create_dir_all(OBJECT_ROOT).ok();

    Ok(db)
}

// ── Session helper ───────────────────────────────────────────────────

async fn get_session_account(
    State(db): State<SqlitePool>,
    headers: &HeaderMap,
) -> Result<String, ApiError> {
    let header_str = |name| {
        headers
            .get(name)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
    };
    let token = header_str(header::AUTHORIZATION)
        .strip_prefix("Bearer ")
        .or_else(|| {
            header_str(header::COOKIE)
                .split(';')
                .find_map(|part| part.trim().strip_prefix("starq_session="))
        })
        // Shorter ids are the old sequential, guessable ones: never accept them.
        .filter(|t| t.len() == 32)
        .ok_or((StatusCode::UNAUTHORIZED, "no session"))?
        .to_string();

    let row = sqlx::query("SELECT account_id, expires_at FROM sessions WHERE id = ?")
        .bind(&token)
        .fetch_optional(&db)
        .await
        .map_err(db_error)?
        .ok_or((StatusCode::UNAUTHORIZED, "session not found"))?;

    let expires: String = row
        .try_get("expires_at")
        .map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, "bad session"))?;

    let expires_secs: u64 = expires.parse().unwrap_or(0);
    if expires_secs < now_secs() {
        return Err((StatusCode::UNAUTHORIZED, "session expired"));
    }

    let account_id: String = row
        .try_get("account_id")
        .map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, "bad session"))?;
    Ok(account_id)
}

// ── Existing handlers (preserved) ────────────────────────────────────

async fn ingest(
    State(db): State<SqlitePool>,
    Json(o): Json<Observation>,
) -> Result<(StatusCode, Json<serde_json::Value>), ApiError> {
    if [&o.source, &o.external_key, &o.question]
        .iter()
        .any(|s| s.trim().is_empty() || s.len() > 256)
        || o.answer.as_ref().is_some_and(|s| s.len() > 4096)
    {
        return Err((StatusCode::UNPROCESSABLE_ENTITY, "Invalid observation"));
    }
    let mut tx = db.begin().await.map_err(db_error)?;
    let n = sqlx::query(
        "INSERT INTO observations VALUES (?,?,?,?) ON CONFLICT(source,external_key) DO NOTHING",
    )
    .bind(&o.source)
    .bind(&o.external_key)
    .bind(&o.question)
    .bind(&o.answer)
    .execute(&mut *tx)
    .await
    .map_err(db_error)?
    .rows_affected();
    if n == 0 {
        let old: (String, Option<String>) = sqlx::query_as(
            "SELECT question,answer FROM observations WHERE source=? AND external_key=?",
        )
        .bind(&o.source)
        .bind(&o.external_key)
        .fetch_one(&mut *tx)
        .await
        .map_err(db_error)?;
        if old != (o.question, o.answer) {
            return Err((
                StatusCode::CONFLICT,
                "Source key already has different content",
            ));
        }
    }
    tx.commit().await.map_err(db_error)?;
    Ok((
        if n == 1 {
            StatusCode::CREATED
        } else {
            StatusCode::OK
        },
        Json(serde_json::json!({ "inserted": n == 1 })),
    ))
}

async fn counts(State(db): State<SqlitePool>) -> Result<Json<Vec<Count>>, ApiError> {
    let rows: Vec<Count> = sqlx::query_as("SELECT question,answer,COUNT(*) AS count FROM observations GROUP BY question,answer ORDER BY question,answer LIMIT 1001")
        .fetch_all(&db)
        .await
        .map_err(db_error)?;
    if rows.len() > 1000 {
        return Err((
            StatusCode::UNPROCESSABLE_ENTITY,
            "Counts exceed the prototype limit of 1,000 groups; no partial results returned",
        ));
    }
    Ok(Json(rows))
}

// ── Counts page handler ──────────────────────────────────────────────

#[derive(Deserialize)]
struct PageQuery {
    snapshot: Option<i64>,
    offset: Option<i64>,
    limit: Option<i64>,
    question: Option<String>,
}

#[derive(Serialize)]
struct CountsPage {
    snapshot: i64,
    offset: i64,
    total_groups: i64,
    total_observations: i64,
    next_offset: Option<i64>,
    items: Vec<Count>,
}

async fn counts_page(
    State(db): State<SqlitePool>,
    Query(q): Query<PageQuery>,
) -> Result<Json<CountsPage>, ApiError> {
    let limit = q.limit.unwrap_or(50);
    let offset = q.offset.unwrap_or(0);
    if !(1..=100).contains(&limit)
        || offset < 0
        || q.snapshot.is_some_and(|s| s < 0)
        || (offset > 0 && q.snapshot.is_none())
        || q.question
            .as_ref()
            .is_some_and(|s| s.trim().is_empty() || s.len() > 256)
    {
        return Err((
            StatusCode::UNPROCESSABLE_ENTITY,
            "Invalid counts page parameters",
        ));
    }
    let mut tx = db.begin().await.map_err(db_error)?;
    let high: i64 = sqlx::query_scalar("SELECT COALESCE(MAX(rowid),0) FROM observations")
        .fetch_one(&mut *tx)
        .await
        .map_err(db_error)?;
    let snapshot = q.snapshot.unwrap_or(high);
    if snapshot > high {
        return Err((StatusCode::UNPROCESSABLE_ENTITY, "Snapshot unavailable"));
    }
    let filter = q.question.as_deref();
    let total_observations: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM observations WHERE rowid<=? AND (? IS NULL OR question=?)",
    )
    .bind(snapshot)
    .bind(filter)
    .bind(filter)
    .fetch_one(&mut *tx)
    .await
    .map_err(db_error)?;
    let total_groups: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM (SELECT 1 FROM observations WHERE rowid<=? AND (? IS NULL OR question=?) GROUP BY question,answer)",
    )
    .bind(snapshot)
    .bind(filter)
    .bind(filter)
    .fetch_one(&mut *tx)
    .await
    .map_err(db_error)?;
    if offset > 0 && offset >= total_groups {
        return Err((StatusCode::UNPROCESSABLE_ENTITY, "Page offset unavailable"));
    }
    let items: Vec<Count> = sqlx::query_as(
        "SELECT question,answer,COUNT(*) AS count FROM observations WHERE rowid<=? AND (? IS NULL OR question=?) GROUP BY question,answer ORDER BY question COLLATE BINARY,answer COLLATE BINARY LIMIT ? OFFSET ?",
    )
    .bind(snapshot)
    .bind(filter)
    .bind(filter)
    .bind(limit)
    .bind(offset)
    .fetch_all(&mut *tx)
    .await
    .map_err(db_error)?;
    let end = offset + items.len() as i64;
    let next_offset = (end < total_groups).then_some(end);
    tx.commit().await.map_err(db_error)?;
    Ok(Json(CountsPage {
        snapshot,
        offset,
        total_groups,
        total_observations,
        next_offset,
        items,
    }))
}

// ── Media / feed handlers ────────────────────────────────────────────

#[derive(Serialize)]
struct PostItem {
    id: String,
    slug: String,
    title: String,
    body: String,
    state: String,
    created_at: String,
    published_at: Option<String>,
    asset_count: i64,
    images: Vec<PostImage>,
}

#[derive(Serialize)]
struct PostImage {
    url: String,
    alt: String,
}

/// Published posts only: this is the public timeline, so drafts must never appear.
async fn published_posts(db: &SqlitePool, only: Option<&str>) -> Result<Vec<PostItem>, ApiError> {
    let rows: Vec<(
        String,
        String,
        String,
        String,
        String,
        String,
        Option<String>,
    )> = sqlx::query_as(
        "SELECT id, slug, title, body, state,
                strftime('%Y-%m-%dT%H:%M:%SZ', CAST(created_at AS INTEGER), 'unixepoch'),
                strftime('%Y-%m-%dT%H:%M:%SZ', CAST(published_at AS INTEGER), 'unixepoch')
         FROM posts WHERE state = 'published' AND (? IS NULL OR id = ?)
         ORDER BY CAST(published_at AS INTEGER) DESC, rowid DESC",
    )
    .bind(only)
    .bind(only)
    .fetch_all(db)
    .await
    .map_err(db_error)?;

    let mut posts = Vec::with_capacity(rows.len());
    for (id, slug, title, body, state, created_at, published_at) in rows {
        let assets: Vec<(String, String, Option<String>)> = sqlx::query_as(
            "SELECT id, mime, alt_text FROM media_assets WHERE post_id = ? AND status = 'ready' ORDER BY seq",
        )
        .bind(&id)
        .fetch_all(db)
        .await
        .map_err(db_error)?;
        let asset_count = assets.len() as i64;
        let images = assets
            .into_iter()
            .filter(|(_, mime, _)| {
                mime.starts_with("image/") && MEDIA_TYPES.contains(&mime.as_str())
            })
            .map(|(asset_id, _, alt)| PostImage {
                url: format!("/api/v1/media/assets/{asset_id}/original"),
                alt: alt.unwrap_or_default(),
            })
            .collect();
        posts.push(PostItem {
            id,
            slug,
            title,
            body,
            state,
            created_at,
            published_at,
            asset_count,
            images,
        });
    }
    Ok(posts)
}

async fn list_posts(State(db): State<SqlitePool>) -> Result<Json<Vec<PostItem>>, ApiError> {
    Ok(Json(published_posts(&db, None).await?))
}

async fn get_post(
    State(db): State<SqlitePool>,
    Path(post_id): Path<String>,
) -> Result<Json<PostItem>, ApiError> {
    published_posts(&db, Some(&post_id))
        .await?
        .pop()
        .map(Json)
        .ok_or((StatusCode::NOT_FOUND, "post not found"))
}

#[derive(Deserialize)]
struct CreateDraft {
    slug: Option<String>,
    title: String,
    body: String,
}

async fn create_draft(
    State(db): State<SqlitePool>,
    headers: HeaderMap,
    Json(body): Json<CreateDraft>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let _account_id = get_session_account(State(db.clone()), &headers).await?;
    if body.title.trim().is_empty() || body.title.len() > 256 || body.body.len() > 20_000 {
        return Err((StatusCode::UNPROCESSABLE_ENTITY, "invalid title or body"));
    }
    let id = rand_id(&db).await?;
    let slug = body.slug.clone().unwrap_or_else(|| format!("post-{id}"));
    if slug.is_empty()
        || slug.len() > 128
        || !slug
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return Err((StatusCode::UNPROCESSABLE_ENTITY, "invalid slug"));
    }
    let ts = now_iso();
    let content_hash = sha256_hex(
        serde_json::json!([body.title, body.body])
            .to_string()
            .as_bytes(),
    );
    sqlx::query("INSERT INTO posts (id, slug, title, body, state, author_account_id, created_at, updated_at, content_hash) VALUES (?,?,?,?,'draft',?,?,?,?)")
        .bind(&id)
        .bind(&slug)
        .bind(&body.title)
        .bind(&body.body)
        .bind(&_account_id)
        .bind(&ts)
        .bind(&ts)
        .bind(&content_hash)
        .execute(&db)
        .await
        .map_err(|e| match e.as_database_error() {
            Some(d) if d.is_unique_violation() => (StatusCode::CONFLICT, "slug already used"),
            _ => db_error(e),
        })?;
    Ok(Json(
        serde_json::json!({ "id": id, "slug": slug, "state": "draft", "revision": 1, "contentHash": content_hash }),
    ))
}

async fn publish_post(
    State(db): State<SqlitePool>,
    headers: HeaderMap,
    Path(post_id): Path<String>,
    Json(body): Json<serde_json::Value>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let _account_id = get_session_account(State(db.clone()), &headers).await?;

    let revision: i64 = body.get("revision").and_then(|v| v.as_i64()).unwrap_or(1);
    let approved_content_hash: String = body
        .get("approvedContentHash")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let approved_asset_hashes: Vec<String> = body
        .get("approvedAssetHashes")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();

    let mut tx = db.begin().await.map_err(db_error)?;

    let post: Option<(String, String, i64, String)> =
        sqlx::query_as("SELECT id, state, current_revision, content_hash FROM posts WHERE id = ?")
            .bind(&post_id)
            .fetch_optional(&mut *tx)
            .await
            .map_err(db_error)?;

    let (_, state, current_revision, content_hash) =
        post.ok_or((StatusCode::NOT_FOUND, "post not found"))?;

    if state != "draft" {
        return Err((StatusCode::CONFLICT, "post not in draft state"));
    }
    if revision != current_revision {
        return Err((StatusCode::CONFLICT, "revision conflict"));
    }
    if approved_content_hash != content_hash {
        return Err((StatusCode::CONFLICT, "approval mismatch"));
    }

    let assets: Vec<(String,)> = sqlx::query_as(
        "SELECT sha256 FROM media_assets WHERE post_id = ? AND status = 'ready' ORDER BY seq",
    )
    .bind(&post_id)
    .fetch_all(&mut *tx)
    .await
    .map_err(db_error)?;
    let assets: Vec<String> = assets.into_iter().map(|(a,)| a).collect();

    if approved_asset_hashes != assets {
        return Err((StatusCode::CONFLICT, "asset hash mismatch"));
    }

    let published_at = now_iso();
    sqlx::query("INSERT INTO publications (post_id, revision, content_hash, asset_hashes, published_at, published_by) VALUES (?,?,?,?,?,?)")
        .bind(&post_id)
        .bind(revision)
        .bind(&approved_content_hash)
        .bind(serde_json::to_string(&assets).unwrap())
        .bind(&published_at)
        .bind(&_account_id)
        .execute(&mut *tx)
        .await
        .map_err(db_error)?;

    sqlx::query(
        "UPDATE posts SET state = 'published', published_at = ?, updated_at = ? WHERE id = ?",
    )
    .bind(&published_at)
    .bind(&published_at)
    .bind(&post_id)
    .execute(&mut *tx)
    .await
    .map_err(db_error)?;

    tx.commit().await.map_err(db_error)?;

    Ok(Json(
        serde_json::json!({ "id": post_id, "state": "published" }),
    ))
}

async fn upload_asset(
    State(db): State<SqlitePool>,
    headers: HeaderMap,
    Path(post_id): Path<String>,
    mut multipart: Multipart,
) -> Result<Json<serde_json::Value>, ApiError> {
    let _account_id = get_session_account(State(db.clone()), &headers).await?;

    let post_state: Option<(String,)> = sqlx::query_as("SELECT state FROM posts WHERE id = ?")
        .bind(&post_id)
        .fetch_optional(&db)
        .await
        .map_err(db_error)?;

    let (state,) = post_state.ok_or((StatusCode::NOT_FOUND, "post not found"))?;
    if state != "draft" {
        return Err((StatusCode::CONFLICT, "post not in draft state"));
    }

    let mut mime = "application/octet-stream".to_string();
    let mut alt_text: Option<String> = None;
    let mut bytes: Vec<u8> = Vec::new();

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| (e.status(), "bad multipart"))?
    {
        let name = field.name().unwrap_or("").to_string();
        if name == "file" {
            mime = field
                .content_type()
                .map(|ct| ct.to_string())
                .unwrap_or_else(|| "application/octet-stream".to_string());
            bytes = field
                .bytes()
                .await
                .map_err(|e| (e.status(), "upload too large or unreadable"))?
                .to_vec();
        } else if name == "altText" {
            alt_text = Some(
                field
                    .text()
                    .await
                    .map_err(|_| (StatusCode::BAD_REQUEST, "read error"))?,
            );
        }
    }

    if bytes.is_empty() {
        return Err((StatusCode::BAD_REQUEST, "empty upload"));
    }

    let mime = mime.to_ascii_lowercase();
    if !MEDIA_TYPES.contains(&mime.as_str()) {
        return Err((StatusCode::UNSUPPORTED_MEDIA_TYPE, "unsupported media type"));
    }

    let asset_id = rand_id(&db).await?;
    let object_key = format!("{}/{}/{}", &asset_id[0..2], &asset_id[2..4], asset_id);
    let full_path = std::path::PathBuf::from(format!("{OBJECT_ROOT}/{object_key}"));
    if let Some(parent) = full_path.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, "write failed"))?;
    }
    tokio::fs::write(&full_path, &bytes)
        .await
        .map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, "write failed"))?;

    let ts = now_iso();
    let asset_hash = sha256_hex(&bytes);
    // Re-check the draft state in the insert itself: a publish may have happened while reading.
    let inserted = sqlx::query("INSERT INTO media_assets (id, post_id, object_key, mime, byte_length, sha256, alt_text, seq, status, created_at) SELECT ?1,?2,?3,?4,?5,?6,?7,(SELECT COALESCE(MAX(seq),-1)+1 FROM media_assets WHERE post_id=?2),'ready',?8 WHERE EXISTS (SELECT 1 FROM posts WHERE id=?2 AND state='draft')")
        .bind(&asset_id)
        .bind(&post_id)
        .bind(&object_key)
        .bind(&mime)
        .bind(bytes.len() as i64)
        .bind(&asset_hash)
        .bind(&alt_text)
        .bind(&ts)
        .execute(&db)
        .await
        .map_err(db_error);
    if !matches!(&inserted, Ok(r) if r.rows_affected() == 1) {
        let _ = tokio::fs::remove_file(&full_path).await;
        inserted?;
        return Err((StatusCode::CONFLICT, "post not in draft state"));
    }

    Ok(Json(serde_json::json!({
        "id": asset_id,
        "postId": post_id,
        "mime": mime,
        "byteLength": bytes.len(),
        "sha256": asset_hash,
        "url": format!("/api/v1/media/assets/{}/original", asset_id)
    })))
}

async fn serve_asset(
    State(db): State<SqlitePool>,
    Path(asset_id): Path<String>,
) -> Result<Response, ApiError> {
    let row: Option<(String, String)> = sqlx::query_as::<_, (String, String)>(
        "SELECT a.object_key, a.mime FROM media_assets a JOIN posts p ON p.id = a.post_id WHERE a.id = ? AND a.status = 'ready' AND p.state = 'published'",
    )
    .bind(&asset_id)
    .fetch_optional(&db)
    .await
    .map_err(db_error)?
    .map(|r| (r.0, r.1));

    let (object_key, mime) = row.ok_or((StatusCode::NOT_FOUND, "asset not found"))?;
    if !MEDIA_TYPES.contains(&mime.as_str()) {
        return Err((StatusCode::NOT_FOUND, "asset not found"));
    }
    let full_path = format!("{OBJECT_ROOT}/{object_key}");

    let bytes = tokio::fs::read(&full_path)
        .await
        .map_err(|_| (StatusCode::NOT_FOUND, "object missing"))?;

    Ok(Response::builder()
        .header(header::CONTENT_TYPE, mime)
        .header(header::CACHE_CONTROL, "public, max-age=3600")
        .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
        .body(axum::body::Body::from(bytes))
        .unwrap())
}

// ── Dev auth (local only) ────────────────────────────────────────────

#[derive(Deserialize)]
struct DevLogin {
    account_id: String,
}

async fn dev_login(
    State(db): State<SqlitePool>,
    Json(body): Json<DevLogin>,
) -> Result<Json<serde_json::Value>, ApiError> {
    if body.account_id.trim().is_empty() || body.account_id.len() > 128 {
        return Err((StatusCode::UNPROCESSABLE_ENTITY, "invalid account_id"));
    }
    let token = rand_id(&db).await?;
    let created = now_secs().to_string();
    let expires = (now_secs() + 86400).to_string();

    sqlx::query("INSERT INTO sessions (id, account_id, created_at, expires_at) VALUES (?,?,?,?)")
        .bind(&token)
        .bind(&body.account_id)
        .bind(&created)
        .bind(&expires)
        .execute(&db)
        .await
        .map_err(db_error)?;

    Ok(Json(serde_json::json!({
        "token": token,
        "account_id": body.account_id,
    })))
}

async fn dev_me(
    State(db): State<SqlitePool>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, ApiError> {
    let account_id = get_session_account(State(db), &headers).await?;
    Ok(Json(serde_json::json!({ "account_id": account_id })))
}

// ── HTML UI ──────────────────────────────────────────────────────────

// ── Router ───────────────────────────────────────────────────────────

fn app(db: SqlitePool) -> Router {
    Router::new()
        .route(
            "/",
            get(|| async { Html(include_str!("../ui/index.html").to_string()) }),
        )
        .route(
            "/social-accounts",
            get(|| async { Html(include_str!("../ui/social-accounts.html").to_string()) }),
        )
        .route("/health", get(|| async { "ok" }))
        .route("/observations", post(ingest))
        .route("/counts", get(counts))
        .route("/counts/page", get(counts_page))
        // Media / feed
        .route(
            "/feed",
            get(|| async { Html(include_str!("../ui/feed.html")) }),
        )
        .route(
            "/admin",
            get(|| async { Html(include_str!("../ui/admin.html")) }),
        )
        // The pages link to each other by file name.
        .route(
            "/index.html",
            get(|| async { Html(include_str!("../ui/index.html")) }),
        )
        .route(
            "/feed.html",
            get(|| async { Html(include_str!("../ui/feed.html")) }),
        )
        .route(
            "/admin.html",
            get(|| async { Html(include_str!("../ui/admin.html")) }),
        )
        .route(
            "/post.html",
            get(|| async { Html(include_str!("../ui/post.html")) }),
        )
        .route("/api/v1/media/posts", get(list_posts))
        .route("/api/v1/media/posts/{id}", get(get_post))
        .route("/api/v1/media/admin/posts", post(create_draft))
        .route("/api/v1/media/admin/posts/{id}/publish", post(publish_post))
        .route(
            "/api/v1/media/admin/posts/{id}/assets",
            post(upload_asset).layer(DefaultBodyLimit::max(MAX_UPLOAD)),
        )
        .route("/api/v1/media/assets/{id}/original", get(serve_asset))
        // Dev auth
        .route("/api/dev/login", post(dev_login))
        .route("/api/dev/me", get(dev_me))
        .with_state(db)
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let db = init("sqlite://intelligence.db?mode=rwc").await?;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:8787").await?;
    println!("Starq feed server: http://127.0.0.1:8787");
    axum::serve(listener, app(db)).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{body::Body, http::Request};
    use tower::ServiceExt;

    #[tokio::test]
    async fn http_contract() {
        let router = app(init("sqlite::memory:").await.unwrap());
        for (path, expected) in [
            ("/", "Evidence intake"),
            ("/social-accounts", "Manual shortcuts only"),
            ("/health", "ok"),
        ] {
            let response = router
                .clone()
                .oneshot(Request::builder().uri(path).body(Body::empty()).unwrap())
                .await
                .unwrap();
            assert_eq!(response.status(), StatusCode::OK);
            let body = axum::body::to_bytes(response.into_body(), 16384)
                .await
                .unwrap();
            assert!(std::str::from_utf8(&body).unwrap().contains(expected));
        }
        for (body, status) in [
            (
                r#"{"source":"fixture","external_key":"1","question":"Q","answer":null}"#,
                StatusCode::CREATED,
            ),
            (
                r#"{"source":"fixture","external_key":"1","question":"Q","answer":null}"#,
                StatusCode::OK,
            ),
            (
                r#"{"source":"fixture","external_key":"1","question":"Q","answer":"changed"}"#,
                StatusCode::CONFLICT,
            ),
            (
                r#"{"source":" ","external_key":"2","question":"Q","answer":null}"#,
                StatusCode::UNPROCESSABLE_ENTITY,
            ),
            ("{", StatusCode::BAD_REQUEST),
        ] {
            let response = router
                .clone()
                .oneshot(
                    Request::builder()
                        .method("POST")
                        .uri("/observations")
                        .header("Content-Type", "application/json")
                        .body(Body::from(body))
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(response.status(), status);
        }
        let response = router
            .oneshot(
                Request::builder()
                    .uri("/counts")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = axum::body::to_bytes(response.into_body(), 16384)
            .await
            .unwrap();
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&body).unwrap(),
            serde_json::json!([{
                "question": "Q",
                "answer": null,
                "count": 1
            }])
        );
    }

    async fn send(
        router: &Router,
        method: &str,
        path: &str,
        token: &str,
        content_type: &str,
        body: Vec<u8>,
    ) -> (StatusCode, Vec<u8>) {
        let request = Request::builder()
            .method(method)
            .uri(path)
            .header("Authorization", format!("Bearer {token}"))
            .header("Content-Type", content_type)
            .body(Body::from(body))
            .unwrap();
        let response = router.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let bytes = axum::body::to_bytes(response.into_body(), 4 * MAX_UPLOAD)
            .await
            .unwrap();
        (status, bytes.to_vec())
    }

    fn value(bytes: &[u8]) -> serde_json::Value {
        serde_json::from_slice(bytes).unwrap()
    }

    fn multipart(mime: &str, data: &[u8]) -> Vec<u8> {
        let mut body = format!("--XX\r\nContent-Disposition: form-data; name=\"file\"; filename=\"f\"\r\nContent-Type: {mime}\r\n\r\n").into_bytes();
        body.extend_from_slice(data);
        body.extend_from_slice(b"\r\n--XX--\r\n");
        body
    }

    #[tokio::test]
    async fn media_flow() {
        const JSON: &str = "application/json";
        const FORM: &str = "multipart/form-data; boundary=XX";
        const DRAFTS: &str = "/api/v1/media/admin/posts";
        let router = app(init("sqlite::memory:").await.unwrap());

        let (status, body) = send(
            &router,
            "POST",
            "/api/dev/login",
            "",
            JSON,
            br#"{"account_id":"a"}"#.to_vec(),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        let token = value(&body)["token"].as_str().unwrap().to_string();
        assert_eq!(token.len(), 32);
        assert_eq!(
            send(&router, "GET", "/api/dev/me", &token, JSON, vec![])
                .await
                .0,
            StatusCode::OK
        );
        assert_eq!(
            send(&router, "GET", "/api/dev/me", "000000000000", JSON, vec![])
                .await
                .0,
            StatusCode::UNAUTHORIZED
        );

        let draft = br#"{"title":"T","body":"B","slug":"s"}"#.to_vec();
        assert_eq!(
            send(&router, "POST", DRAFTS, "", JSON, draft.clone())
                .await
                .0,
            StatusCode::UNAUTHORIZED
        );
        let (status, body) = send(&router, "POST", DRAFTS, &token, JSON, draft.clone()).await;
        assert_eq!(status, StatusCode::OK);
        let created = value(&body);
        let post_id = created["id"].as_str().unwrap().to_string();
        assert_eq!(
            send(&router, "POST", DRAFTS, &token, JSON, draft).await.0,
            StatusCode::CONFLICT
        );

        let assets = format!("{DRAFTS}/{post_id}/assets");
        assert_eq!(
            send(
                &router,
                "POST",
                &assets,
                &token,
                FORM,
                multipart("text/html", b"<script>")
            )
            .await
            .0,
            StatusCode::UNSUPPORTED_MEDIA_TYPE
        );
        assert_eq!(
            send(
                &router,
                "POST",
                &assets,
                &token,
                FORM,
                multipart("image/png", &vec![0; MAX_UPLOAD + 1])
            )
            .await
            .0,
            StatusCode::PAYLOAD_TOO_LARGE
        );
        let data = vec![7u8; 3 * 1024 * 1024];
        let (status, body) = send(
            &router,
            "POST",
            &assets,
            &token,
            FORM,
            multipart("image/png", &data),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        let asset = value(&body);
        assert_eq!(asset["sha256"].as_str().unwrap(), sha256_hex(&data));
        let url = asset["url"].as_str().unwrap().to_string();

        // Nothing about a draft is public.
        assert_eq!(
            value(
                &send(&router, "GET", "/api/v1/media/posts", "", JSON, vec![])
                    .await
                    .1
            ),
            serde_json::json!([])
        );
        assert_eq!(
            send(
                &router,
                "GET",
                &format!("/api/v1/media/posts/{post_id}"),
                "",
                JSON,
                vec![]
            )
            .await
            .0,
            StatusCode::NOT_FOUND
        );
        assert_eq!(
            send(&router, "GET", &url, "", JSON, vec![]).await.0,
            StatusCode::NOT_FOUND
        );

        let publish = format!("{DRAFTS}/{post_id}/publish");
        let unapproved = serde_json::json!({"revision": 1, "approvedContentHash": created["contentHash"], "approvedAssetHashes": []});
        assert_eq!(
            send(
                &router,
                "POST",
                &publish,
                &token,
                JSON,
                unapproved.to_string().into_bytes()
            )
            .await
            .0,
            StatusCode::CONFLICT
        );
        let approved = serde_json::json!({"revision": 1, "approvedContentHash": created["contentHash"], "approvedAssetHashes": [asset["sha256"]]});
        assert_eq!(
            send(
                &router,
                "POST",
                &publish,
                &token,
                JSON,
                approved.to_string().into_bytes()
            )
            .await
            .0,
            StatusCode::OK
        );

        let list = value(
            &send(&router, "GET", "/api/v1/media/posts", "", JSON, vec![])
                .await
                .1,
        );
        assert_eq!(list[0]["id"].as_str().unwrap(), post_id);
        assert_eq!(list[0]["images"][0]["url"].as_str().unwrap(), url);
        assert!(list[0]["published_at"].as_str().unwrap().ends_with('Z'));
        assert_eq!(
            send(
                &router,
                "GET",
                &format!("/api/v1/media/posts/{post_id}"),
                "",
                JSON,
                vec![]
            )
            .await
            .0,
            StatusCode::OK
        );
        assert_eq!(
            send(&router, "GET", &url, "", JSON, vec![]).await,
            (StatusCode::OK, data)
        );
        assert_eq!(
            send(
                &router,
                "POST",
                &assets,
                &token,
                FORM,
                multipart("image/png", b"late")
            )
            .await
            .0,
            StatusCode::CONFLICT
        );
    }
}
