//! Synthetic-only PostgreSQL repository. Explicit operator migrations; no startup DDL.
//! Human authentication/authorization and canonical preview validation precede this API.
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use sqlx::{PgPool, Postgres, Row, Transaction};
use std::str::FromStr;
use std::time::Duration;
use uuid::Uuid;

#[derive(Debug)]
pub enum StorageError {
    InvalidTarget,
    InvalidInput,
    Forbidden,
    Conflict,
    Expired,
    Stale,
    Database(sqlx::Error),
}
impl From<sqlx::Error> for StorageError {
    fn from(error: sqlx::Error) -> Self {
        if let sqlx::Error::Database(ref db) = error {
            if matches!(db.code().as_deref(), Some("23505" | "23503" | "23514")) {
                return Self::Conflict;
            }
            if db.code().as_deref() == Some("42501") {
                return Self::Forbidden;
            }
        }
        Self::Database(error)
    }
}
impl std::fmt::Display for StorageError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Never return credentials, SQL text, evidence payloads or database details.
        f.write_str(match self {
            Self::InvalidTarget => "invalid synthetic database target",
            Self::InvalidInput => "invalid storage input",
            Self::Forbidden => "project access denied",
            Self::Conflict => "storage conflict",
            Self::Expired => "preview expired",
            Self::Stale => "stale input or lease",
            Self::Database(_) => "database unavailable",
        })
    }
}
impl std::error::Error for StorageError {}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ObservationInput {
    pub external_key: String,
    pub answer: Value,
    pub missing_reason: Option<String>,
}
#[derive(Clone, Debug)]
pub struct PreviewInput {
    pub actor_id: String,
    pub source_id: String,
    pub question_id: String,
    pub question_revision: i32,
    pub consent_scope: String,
    pub consent_version: i32,
    pub expires_at: i64,
    pub hash: String,
    pub rows: Vec<ObservationInput>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct CommitResult {
    pub batch_id: String,
    pub job_id: String,
    pub row_count: i32,
    pub replayed: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct JobLease {
    pub job_id: String,
    pub generation: i64,
    pub attempts: i32,
    pub kind: String,
    pub payload: Value,
}
#[derive(Clone, Debug)]
pub struct SnapshotInput {
    pub question_id: String,
    pub question_revision: i32,
    pub input_epoch: i64,
    pub payload: Value,
    pub snapshot_id: String,
}
#[derive(Clone)]
pub struct ProjectStore {
    pool: PgPool,
    project_id: String,
}
fn valid_id(value: &str) -> bool {
    Uuid::parse_str(value).is_ok_and(|u| u.hyphenated().to_string() == value)
}
fn bounded(value: &str) -> bool {
    !value.trim().is_empty() && value.len() <= 256
}
fn valid_hash(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
fn valid_row(row: &ObservationInput) -> bool {
    bounded(&row.external_key)
        && !row.answer.is_array()
        && !row.answer.is_object()
        && match (&row.answer, &row.missing_reason) {
            (Value::Null, Some(reason)) => !reason.trim().is_empty() && reason.len() <= 128,
            (Value::Null, None) => false,
            (_, None) => true,
            _ => false,
        }
}
// Deliberately bounded scalar schema dialect, not a generic JSON Schema engine.
// Unknown keywords/malformed bounds fail closed, including for missing values.
fn conforms(answer: &Value, schema: &Value) -> bool {
    let Some(object) = schema.as_object() else {
        return false;
    };
    if object.keys().any(|k| {
        !matches!(
            k.as_str(),
            "type" | "enum" | "minimum" | "maximum" | "minLength" | "maxLength"
        )
    }) {
        return false;
    }
    let Some(kind) = schema.get("type").and_then(Value::as_str) else {
        return false;
    };
    if !matches!(kind, "integer" | "number" | "string" | "boolean") {
        return false;
    }
    for key in ["minimum", "maximum"] {
        if let Some(bound) = schema.get(key) {
            if !matches!(kind, "integer" | "number") || !bound.as_f64().is_some_and(f64::is_finite)
            {
                return false;
            }
        }
    }
    for key in ["minLength", "maxLength"] {
        if let Some(bound) = schema.get(key) {
            if kind != "string" || bound.as_u64().is_none() {
                return false;
            }
        }
    }
    if let Some(values) = schema.get("enum") {
        if !values
            .as_array()
            .is_some_and(|v| !v.is_empty() && v.iter().all(|x| !x.is_object() && !x.is_array()))
        {
            return false;
        }
    }
    if let (Some(min), Some(max)) = (
        schema.get("minimum").and_then(Value::as_f64),
        schema.get("maximum").and_then(Value::as_f64),
    ) {
        if min > max {
            return false;
        }
    }
    if let (Some(min), Some(max)) = (
        schema.get("minLength").and_then(Value::as_u64),
        schema.get("maxLength").and_then(Value::as_u64),
    ) {
        if min > max {
            return false;
        }
    }
    if answer.is_null() {
        return true;
    } // Missing reason validated separately.
    let typed = match kind {
        "integer" => answer.is_i64() || answer.is_u64(),
        "number" => answer.as_f64().is_some_and(f64::is_finite),
        "string" => answer.is_string(),
        "boolean" => answer.is_boolean(),
        _ => false,
    };
    if !typed {
        return false;
    }
    if let Some(values) = schema.get("enum").and_then(Value::as_array) {
        if !values.contains(answer) {
            return false;
        }
    }
    if let Some(integer) = answer.as_i64() {
        let bound_allows = |bound: &Value, minimum: bool| {
            if let Some(value) = bound.as_i64() { return if minimum { integer >= value } else { integer <= value }; }
            if let Some(value) = bound.as_u64() { return if minimum { integer >= 0 && (integer as u64) >= value } else { integer < 0 || (integer as u64) <= value }; }
            bound.as_f64().is_none_or(|value| if minimum { (integer as f64) >= value } else { (integer as f64) <= value })
        };
        if schema.get("minimum").is_some_and(|v| !bound_allows(v, true))
            || schema.get("maximum").is_some_and(|v| !bound_allows(v, false)) { return false; }
    } else if let Some(integer) = answer.as_u64() {
        let bound_allows = |bound: &Value, minimum: bool| {
            if let Some(value) = bound.as_u64() { return if minimum { integer >= value } else { integer <= value }; }
            if let Some(value) = bound.as_i64() { return if minimum { value <= 0 || integer >= value as u64 } else { value >= 0 && integer <= value as u64 }; }
            bound.as_f64().is_none_or(|value| if minimum { (integer as f64) >= value } else { (integer as f64) <= value })
        };
        if schema.get("minimum").is_some_and(|v| !bound_allows(v, true))
            || schema.get("maximum").is_some_and(|v| !bound_allows(v, false)) { return false; }
    } else if let Some(number) = answer.as_f64() {
        if schema.get("minimum").and_then(Value::as_f64).is_some_and(|v| number < v)
            || schema.get("maximum").and_then(Value::as_f64).is_some_and(|v| number > v) { return false; }
    }
    if let Some(s) = answer.as_str() {
        let count = s.chars().count() as u64;
        if schema
            .get("minLength")
            .and_then(Value::as_u64)
            .is_some_and(|v| count < v)
            || schema
                .get("maxLength")
                .and_then(Value::as_u64)
                .is_some_and(|v| count > v)
        {
            return false;
        }
    }
    true
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn approved_schema_discriminates_missing_zero_empty_and_wrong_type() {
        let schema = json!({"type":"integer","minimum":0,"maximum":5});
        assert!(conforms(&json!(0), &schema));
        assert!(conforms(&Value::Null, &schema));
        assert!(!conforms(&json!(""), &schema));
        assert!(!conforms(&json!(6), &schema));
        assert!(!conforms(&json!(-1), &schema));
        assert!(!conforms(&json!(1.5), &schema));
        assert!(!conforms(&json!(0), &json!({})));
        assert!(conforms(&json!(""), &json!({"type":"string"})));
        assert!(!conforms(
            &json!(""),
            &json!({"type":"string","minLength":1})
        ));
        assert!(!conforms(
            &json!("a"),
            &json!({"type":"string","enum":["b"]})
        ));
        assert!(!conforms(
            &json!(0),
            &json!({"type":"integer","pattern":"x"})
        ));
    }
    #[test]
    fn integer_schema_bounds_do_not_round_adjacent_large_values() {
        let schema = json!({"type":"integer","minimum":0,"maximum":9007199254740992u64});
        assert!(conforms(&json!(9007199254740992u64), &schema));
        assert!(!conforms(&json!(9007199254740993u64), &schema));
        let lower = json!({"type":"integer","minimum":9007199254740993u64,"maximum":u64::MAX});
        assert!(conforms(&json!(9007199254740993u64), &lower));
        assert!(!conforms(&json!(9007199254740992u64), &lower));
        assert!(conforms(&json!(-9007199254740993i64), &json!({"type":"integer","maximum":-9007199254740992i64})));
        assert!(!conforms(&json!(-9007199254740993i64), &json!({"type":"integer","minimum":-9007199254740992i64})));
    }
}
impl ProjectStore {
    pub async fn connect(url: &str, project_id: &str) -> Result<Self, StorageError> {
        if !valid_id(project_id) {
            return Err(StorageError::InvalidInput);
        }
        // Check options BEFORE opening any socket. Literal addresses only: no DNS/host aliases.
        let raw = url
            .strip_prefix("postgres://")
            .or_else(|| url.strip_prefix("postgresql://"))
            .ok_or(StorageError::InvalidTarget)?;
        // Require an explicit literal path and port, not PGDATABASE/PGPORT defaults.
        // No URL option overrides, fragments, Unix sockets or DNS aliases.
        if raw.contains('?') || raw.contains('#') {
            return Err(StorageError::InvalidTarget);
        }
        let (authority, database) = raw.split_once('/').ok_or(StorageError::InvalidTarget)?;
        if database != "starq_intelligence_si04_test" || !authority.ends_with(":55439") {
            return Err(StorageError::InvalidTarget);
        }
        let options = PgConnectOptions::from_str(url).map_err(|_| StorageError::InvalidTarget)?;
        if !matches!(options.get_host(), "127.0.0.1" | "::1" | "[::1]")
            || options.get_socket().is_some()
            || options.get_port() != 55439
            || options.get_database() != Some("starq_intelligence_si04_test")
        {
            return Err(StorageError::InvalidTarget);
        }
        let options = if options.get_host() == "[::1]" {
            options.host("::1")
        } else {
            options
        };
        let expected = project_id.to_owned();
        let pool=PgPoolOptions::new().max_connections(2).acquire_timeout(Duration::from_secs(5))
            .after_connect(move |connection, _| {
                let expected=expected.clone();
                Box::pin(async move {
                    let safe: bool=sqlx::query_scalar("SELECT current_database()='starq_intelligence_si04_test' AND inet_server_port()=55439 AND (inet_server_addr()=inet '127.0.0.1' OR inet_server_addr()=inet '::1') AND current_setting('server_version_num')::integer/10000=17 AND session_user=current_user AND si04.bound_project()=$1::text::uuid AND NOT EXISTS(SELECT 1 FROM pg_roles WHERE rolname=session_user AND (rolsuper OR rolbypassrls OR rolcreatedb OR rolcreaterole OR rolreplication OR rolinherit)) AND NOT EXISTS(SELECT 1 FROM pg_auth_members WHERE member=(SELECT oid FROM pg_roles WHERE rolname=session_user) OR roleid=(SELECT oid FROM pg_roles WHERE rolname=session_user)) AND NOT EXISTS(SELECT 1 FROM pg_namespace WHERE nspname IN ('si04','si04_private') AND (nspowner=(SELECT oid FROM pg_roles WHERE rolname=session_user) OR has_schema_privilege(session_user,oid,'CREATE'))) AND NOT EXISTS(SELECT 1 FROM pg_class WHERE relnamespace IN ('si04'::regnamespace,'si04_private'::regnamespace) AND relowner=(SELECT oid FROM pg_roles WHERE rolname=session_user)) AND NOT has_schema_privilege(session_user,'si04_private','USAGE')")
                        .bind(&expected).fetch_one(connection).await?;
                    if !safe { return Err(sqlx::Error::Protocol("restricted synthetic project login required".into())); }
                    Ok(())
                })
            }).connect_with(options.options([
                ("statement_timeout","5000"),
                ("lock_timeout","3000"),
                ("idle_in_transaction_session_timeout","10000"),
            ])).await?;
        Ok(Self {
            pool,
            project_id: project_id.to_owned(),
        })
    }
    // Every write takes this tenant-local lock. It serializes replay keys, epochs and
    // corrections; jobs use the same lock order before job rows to avoid deadlocks.
    async fn lock_control(&self, tx: &mut Transaction<'_, Postgres>) -> Result<i64, StorageError> {
        sqlx::query("INSERT INTO si04.project_control(project_id) VALUES($1::text::uuid) ON CONFLICT DO NOTHING")
            .bind(&self.project_id).execute(&mut **tx).await?;
        Ok(sqlx::query_scalar(
            "SELECT epoch FROM si04.project_control WHERE project_id=$1::text::uuid FOR UPDATE",
        )
        .bind(&self.project_id)
        .fetch_one(&mut **tx)
        .await?)
    }
    async fn check_binding(
        &self,
        tx: &mut Transaction<'_, Postgres>,
        source: &str,
        question: &str,
        revision: i32,
        scope: &str,
        version: i32,
    ) -> Result<Value, StorageError> {
        // The definer owns trusted tables but remains FORCE-RLS scoped by session_user.
        // Runtime gets EXECUTE, not UPDATE permissions on consent or instrument state.
        let allowed: bool = sqlx::query_scalar("SELECT si04.validate_binding($1,$2,$3,$4,$5)")
            .bind(source)
            .bind(question)
            .bind(revision)
            .bind(scope)
            .bind(version)
            .fetch_one(&mut **tx)
            .await?;
        if !allowed {
            return Err(StorageError::Forbidden);
        }
        Ok(sqlx::query_scalar("SELECT response_schema FROM si04.question_revisions WHERE project_id=$1::text::uuid AND question_id=$2 AND revision=$3")
            .bind(&self.project_id).bind(question).bind(revision).fetch_one(&mut **tx).await?)
    }
    async fn queue(
        &self,
        tx: &mut Transaction<'_, Postgres>,
        question: &str,
        revision: i32,
    ) -> Result<String, StorageError> {
        let id = Uuid::new_v4().to_string();
        sqlx::query("INSERT INTO si04.jobs(project_id,job_id,kind,payload) VALUES($1::text::uuid,$2::text::uuid,'aggregate',$3)")
            .bind(&self.project_id).bind(&id).bind(json!({"question_id":question,"question_revision":revision})).execute(&mut **tx).await?;
        Ok(id)
    }
    async fn advance(&self, tx: &mut Transaction<'_, Postgres>) -> Result<(), StorageError> {
        sqlx::query(
            "UPDATE si04.project_control SET epoch=epoch+1 WHERE project_id=$1::text::uuid",
        )
        .bind(&self.project_id)
        .execute(&mut **tx)
        .await?;
        Ok(())
    }
    pub async fn save_preview(&self, input: &PreviewInput) -> Result<String, StorageError> {
        if !bounded(&input.actor_id)
            || !valid_id(&input.source_id)
            || !bounded(&input.question_id)
            || input.question_revision <= 0
            || !bounded(&input.consent_scope)
            || input.consent_version <= 0
            || !valid_hash(&input.hash)
            || input.expires_at <= 0
            || !(1..=100).contains(&input.rows.len())
            || !input.rows.iter().all(valid_row)
        {
            return Err(StorageError::InvalidInput);
        }
        let keys: std::collections::BTreeSet<_> =
            input.rows.iter().map(|r| &r.external_key).collect();
        if keys.len() != input.rows.len() {
            return Err(StorageError::InvalidInput);
        }
        let rows = serde_json::to_value(&input.rows).map_err(|_| StorageError::InvalidInput)?;
        if rows.to_string().len() > 64 * 1024 {
            return Err(StorageError::InvalidInput);
        }
        let mut tx = self.pool.begin().await?;
        let schema = self
            .check_binding(
                &mut tx,
                &input.source_id,
                &input.question_id,
                input.question_revision,
                &input.consent_scope,
                input.consent_version,
            )
            .await?;
        if !input.rows.iter().all(|row| conforms(&row.answer, &schema)) {
            return Err(StorageError::InvalidInput);
        }
        let future: bool=sqlx::query_scalar("SELECT to_timestamp($1::double precision)>clock_timestamp() AND to_timestamp($1::double precision)<=clock_timestamp()+interval '1 hour'")
            .bind(input.expires_at as f64).fetch_one(&mut *tx).await?;
        if !future {
            return Err(StorageError::Expired);
        }
        let id = Uuid::new_v4().to_string();
        sqlx::query("INSERT INTO si04.previews(project_id,preview_id,actor_id,source_id,question_id,question_revision,consent_scope,consent_version,preview_hash,rows,expires_at) VALUES($1::text::uuid,$2::text::uuid,$3,$4::text::uuid,$5,$6,$7,$8,$9,$10,to_timestamp($11::double precision))")
            .bind(&self.project_id).bind(&id).bind(&input.actor_id).bind(&input.source_id).bind(&input.question_id).bind(input.question_revision)
            .bind(&input.consent_scope).bind(input.consent_version).bind(&input.hash).bind(rows).bind(input.expires_at as f64).execute(&mut *tx).await?;
        tx.commit().await?;
        Ok(id)
    }
    pub async fn commit_preview(
        &self,
        preview_id: &str,
        actor_id: &str,
        hash: &str,
        idempotency_key: &str,
    ) -> Result<CommitResult, StorageError> {
        if !valid_id(preview_id)
            || !bounded(actor_id)
            || !valid_hash(hash)
            || !bounded(idempotency_key)
        {
            return Err(StorageError::InvalidInput);
        }
        let mut tx = self.pool.begin().await?;
        self.lock_control(&mut tx).await?;
        if let Some(replay)=sqlx::query("SELECT preview_id::text,actor_id,preview_hash,batch_id::text,job_id::text,row_count FROM si04.commit_replays WHERE project_id=$1::text::uuid AND idempotency_key=$2")
            .bind(&self.project_id).bind(idempotency_key).fetch_optional(&mut *tx).await? {
            if replay.get::<String,_>("preview_id")!=preview_id || replay.get::<String,_>("actor_id")!=actor_id || replay.get::<String,_>("preview_hash")!=hash { return Err(StorageError::Conflict); }
            let result=CommitResult { batch_id:replay.get("batch_id"), job_id:replay.get("job_id"), row_count:replay.get("row_count"), replayed:true };
            tx.commit().await?;
            return Ok(result);
        }
        let preview=sqlx::query("SELECT actor_id,source_id::text,question_id,question_revision,consent_scope,consent_version,preview_hash,rows,expires_at>clock_timestamp() AS live FROM si04.previews WHERE project_id=$1::text::uuid AND preview_id=$2::text::uuid")
            .bind(&self.project_id).bind(preview_id).fetch_optional(&mut *tx).await?.ok_or(StorageError::Forbidden)?;
        if preview.get::<String, _>("actor_id") != actor_id
            || preview.get::<String, _>("preview_hash") != hash
        {
            return Err(StorageError::Conflict);
        }
        if !preview.get::<bool, _>("live") {
            return Err(StorageError::Expired);
        }
        let source: String = preview.get("source_id");
        let question: String = preview.get("question_id");
        let revision: i32 = preview.get("question_revision");
        let schema = self
            .check_binding(
                &mut tx,
                &source,
                &question,
                revision,
                &preview.get::<String, _>("consent_scope"),
                preview.get("consent_version"),
            )
            .await?;
        let rows: Vec<ObservationInput> =
            serde_json::from_value(preview.get("rows")).map_err(|_| StorageError::InvalidInput)?;
        if !rows
            .iter()
            .all(|row| valid_row(row) && conforms(&row.answer, &schema))
        {
            return Err(StorageError::InvalidInput);
        }
        let batch = Uuid::new_v4().to_string();
        sqlx::query("INSERT INTO si04.import_batches(project_id,batch_id,source_id,question_id,question_revision,preview_hash) VALUES($1::text::uuid,$2::text::uuid,$3::text::uuid,$4,$5,$6)")
            .bind(&self.project_id).bind(&batch).bind(&source).bind(&question).bind(revision).bind(hash).execute(&mut *tx).await?;
        for row in &rows {
            let seen: bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM si04.observations WHERE project_id=$1::text::uuid AND source_id=$2::text::uuid AND external_key=$3)")
                .bind(&self.project_id).bind(&source).bind(&row.external_key).fetch_one(&mut *tx).await?;
            if seen {
                return Err(StorageError::Conflict);
            }
            sqlx::query("INSERT INTO si04.observations(project_id,observation_id,batch_id,source_id,question_id,question_revision,external_key,answer,missing_reason,observed_at,recorded_by) VALUES($1::text::uuid,$2::text::uuid,$3::text::uuid,$4::text::uuid,$5,$6,$7,$8,$9,clock_timestamp(),$10)")
                .bind(&self.project_id).bind(Uuid::new_v4().to_string()).bind(&batch).bind(&source).bind(&question).bind(revision)
                .bind(&row.external_key).bind(&row.answer).bind(&row.missing_reason).bind(actor_id).execute(&mut *tx).await?;
        }
        self.advance(&mut tx).await?;
        let job = self.queue(&mut tx, &question, revision).await?;
        sqlx::query("INSERT INTO si04.commit_replays(project_id,idempotency_key,preview_id,actor_id,preview_hash,batch_id,job_id,row_count) VALUES($1::text::uuid,$2,$3::text::uuid,$4,$5,$6::text::uuid,$7::text::uuid,$8)")
            .bind(&self.project_id).bind(idempotency_key).bind(preview_id).bind(actor_id).bind(hash).bind(&batch).bind(&job).bind(rows.len() as i32).execute(&mut *tx).await?;
        tx.commit().await?;
        Ok(CommitResult {
            batch_id: batch,
            job_id: job,
            row_count: rows.len() as i32,
            replayed: false,
        })
    }
    pub async fn correct_observation(
        &self,
        observation_id: &str,
        actor_id: &str,
        replacement: &ObservationInput,
    ) -> Result<String, StorageError> {
        if !valid_id(observation_id) || !bounded(actor_id) || !valid_row(replacement) {
            return Err(StorageError::InvalidInput);
        }
        let mut tx = self.pool.begin().await?;
        self.lock_control(&mut tx).await?;
        let old=sqlx::query("SELECT batch_id::text,source_id::text,question_id,question_revision,external_key FROM si04.observations WHERE project_id=$1::text::uuid AND observation_id=$2::text::uuid AND superseded_by IS NULL AND withdrawn_at IS NULL FOR UPDATE")
            .bind(&self.project_id).bind(observation_id).fetch_optional(&mut *tx).await?.ok_or(StorageError::Stale)?;
        if old.get::<String, _>("external_key") != replacement.external_key {
            return Err(StorageError::Conflict);
        }
        // Preserve original batch/question/consent lineage and revalidate current approval.
        let batch: String = old.get("batch_id");
        let source: String = old.get("source_id");
        let question: String = old.get("question_id");
        let revision: i32 = old.get("question_revision");
        let consent=sqlx::query("SELECT p.consent_scope,p.consent_version FROM si04.commit_replays r JOIN si04.previews p USING(project_id,preview_id) WHERE r.project_id=$1::text::uuid AND r.batch_id=$2::text::uuid")
            .bind(&self.project_id).bind(&batch).fetch_optional(&mut *tx).await?.ok_or(StorageError::Forbidden)?;
        let schema = self
            .check_binding(
                &mut tx,
                &source,
                &question,
                revision,
                &consent.get::<String, _>("consent_scope"),
                consent.get("consent_version"),
            )
            .await?;
        if !conforms(&replacement.answer, &schema) {
            return Err(StorageError::InvalidInput);
        }
        let id = Uuid::new_v4().to_string();
        // Temporarily tombstone old active key; all changes roll back together on error.
        sqlx::query("UPDATE si04.observations SET withdrawn_at=clock_timestamp() WHERE project_id=$1::text::uuid AND observation_id=$2::text::uuid")
            .bind(&self.project_id).bind(observation_id).execute(&mut *tx).await?;
        sqlx::query("INSERT INTO si04.observations(project_id,observation_id,batch_id,source_id,question_id,question_revision,external_key,answer,missing_reason,observed_at,recorded_by) VALUES($1::text::uuid,$2::text::uuid,$3::text::uuid,$4::text::uuid,$5,$6,$7,$8,$9,clock_timestamp(),$10)")
            .bind(&self.project_id).bind(&id).bind(batch).bind(source).bind(&question).bind(revision).bind(&replacement.external_key).bind(&replacement.answer).bind(&replacement.missing_reason).bind(actor_id).execute(&mut *tx).await?;
        sqlx::query("UPDATE si04.observations SET withdrawn_at=NULL,superseded_by=$3::text::uuid WHERE project_id=$1::text::uuid AND observation_id=$2::text::uuid")
            .bind(&self.project_id).bind(observation_id).bind(&id).execute(&mut *tx).await?;
        sqlx::query("INSERT INTO si04.observation_events(project_id,event_id,observation_id,replacement_id,actor_id,kind) VALUES($1::text::uuid,$2::text::uuid,$3::text::uuid,$4::text::uuid,$5,'correction')")
            .bind(&self.project_id).bind(Uuid::new_v4().to_string()).bind(observation_id).bind(&id).bind(actor_id).execute(&mut *tx).await?;
        self.advance(&mut tx).await?;
        self.queue(&mut tx, &question, revision).await?;
        tx.commit().await?;
        Ok(id)
    }
    pub async fn withdraw_observation(
        &self,
        observation_id: &str,
        actor_id: &str,
    ) -> Result<bool, StorageError> {
        if !valid_id(observation_id) || !bounded(actor_id) {
            return Err(StorageError::InvalidInput);
        }
        let mut tx = self.pool.begin().await?;
        self.lock_control(&mut tx).await?;
        let old=sqlx::query("UPDATE si04.observations SET withdrawn_at=clock_timestamp() WHERE project_id=$1::text::uuid AND observation_id=$2::text::uuid AND superseded_by IS NULL AND withdrawn_at IS NULL RETURNING question_id,question_revision")
            .bind(&self.project_id).bind(observation_id).fetch_optional(&mut *tx).await?;
        let Some(old) = old else {
            tx.commit().await?;
            return Ok(false);
        };
        sqlx::query("INSERT INTO si04.observation_events(project_id,event_id,observation_id,actor_id,kind) VALUES($1::text::uuid,$2::text::uuid,$3::text::uuid,$4,'withdrawal')")
            .bind(&self.project_id).bind(Uuid::new_v4().to_string()).bind(observation_id).bind(actor_id).execute(&mut *tx).await?;
        self.advance(&mut tx).await?;
        self.queue(
            &mut tx,
            &old.get::<String, _>("question_id"),
            old.get("question_revision"),
        )
        .await?;
        tx.commit().await?;
        Ok(true)
    }
    pub async fn claim_job(
        &self,
        worker_id: &str,
        lease_seconds: i64,
    ) -> Result<Option<JobLease>, StorageError> {
        if !bounded(worker_id) || !(1..=3600).contains(&lease_seconds) {
            return Err(StorageError::InvalidInput);
        }
        let mut tx = self.pool.begin().await?;
        self.lock_control(&mut tx).await?;
        let paused: bool = sqlx::query_scalar(
            "SELECT paused FROM si04.project_control WHERE project_id=$1::text::uuid",
        )
        .bind(&self.project_id)
        .fetch_one(&mut *tx)
        .await?;
        if paused {
            tx.commit().await?;
            return Ok(None);
        }
        sqlx::query("UPDATE si04.jobs SET state='quarantined',worker_id=NULL,lease_until=NULL WHERE project_id=$1::text::uuid AND attempts>=max_attempts AND (state='queued' OR (state='running' AND lease_until<=clock_timestamp()))")
            .bind(&self.project_id).execute(&mut *tx).await?;
        let row=sqlx::query("WITH candidate AS (SELECT project_id,job_id FROM si04.jobs WHERE project_id=$1::text::uuid AND attempts<max_attempts AND ((state='queued' AND available_at<=clock_timestamp()) OR (state='running' AND lease_until<=clock_timestamp())) ORDER BY created_at,job_id FOR UPDATE SKIP LOCKED LIMIT 1) UPDATE si04.jobs j SET state='running',worker_id=$2,lease_until=clock_timestamp()+($3::bigint*interval '1 second'),generation=j.generation+1,attempts=j.attempts+1 FROM candidate c WHERE j.project_id=c.project_id AND j.job_id=c.job_id RETURNING j.job_id::text,j.generation,j.attempts,j.kind,j.payload")
            .bind(&self.project_id).bind(worker_id).bind(lease_seconds).fetch_optional(&mut *tx).await?;
        let lease = row.map(|r| JobLease {
            job_id: r.get("job_id"),
            generation: r.get("generation"),
            attempts: r.get("attempts"),
            kind: r.get("kind"),
            payload: r.get("payload"),
        });
        tx.commit().await?;
        Ok(lease)
    }
    pub async fn renew_job(
        &self,
        lease: &JobLease,
        worker_id: &str,
        lease_seconds: i64,
    ) -> Result<bool, StorageError> {
        if !valid_id(&lease.job_id) || !bounded(worker_id) || !(1..=3600).contains(&lease_seconds) {
            return Err(StorageError::InvalidInput);
        }
        Ok(sqlx::query("UPDATE si04.jobs SET lease_until=clock_timestamp()+($5::bigint*interval '1 second') WHERE project_id=$1::text::uuid AND job_id=$2::text::uuid AND generation=$3 AND worker_id=$4 AND state='running' AND lease_until>clock_timestamp()")
            .bind(&self.project_id).bind(&lease.job_id).bind(lease.generation).bind(worker_id).bind(lease_seconds).execute(&self.pool).await?.rows_affected()==1)
    }
    pub async fn fail_job(
        &self,
        lease: &JobLease,
        worker_id: &str,
        retry_seconds: i64,
    ) -> Result<bool, StorageError> {
        if !valid_id(&lease.job_id) || !bounded(worker_id) || !(0..=86400).contains(&retry_seconds)
        {
            return Err(StorageError::InvalidInput);
        }
        Ok(sqlx::query("UPDATE si04.jobs SET state=CASE WHEN attempts>=max_attempts THEN 'quarantined' ELSE 'queued' END,worker_id=NULL,lease_until=NULL,available_at=clock_timestamp()+($5::bigint*interval '1 second') WHERE project_id=$1::text::uuid AND job_id=$2::text::uuid AND generation=$3 AND worker_id=$4 AND state='running' AND lease_until>clock_timestamp()")
            .bind(&self.project_id).bind(&lease.job_id).bind(lease.generation).bind(worker_id).bind(retry_seconds).execute(&self.pool).await?.rows_affected()==1)
    }
    pub async fn complete_job(
        &self,
        lease: &JobLease,
        worker_id: &str,
        effect_key: &str,
        snapshot: Option<&SnapshotInput>,
    ) -> Result<bool, StorageError> {
        if !valid_id(&lease.job_id) || !bounded(worker_id) || !bounded(effect_key) {
            return Err(StorageError::InvalidInput);
        }
        let mut tx = self.pool.begin().await?;
        let epoch = self.lock_control(&mut tx).await?;
        let job=sqlx::query("SELECT payload FROM si04.jobs WHERE project_id=$1::text::uuid AND job_id=$2::text::uuid AND generation=$3 AND worker_id=$4 AND state='running' AND lease_until>clock_timestamp() FOR UPDATE")
            .bind(&self.project_id).bind(&lease.job_id).bind(lease.generation).bind(worker_id).fetch_optional(&mut *tx).await?;
        let Some(job) = job else {
            tx.commit().await?;
            return Ok(false);
        };
        if let Some(snapshot) = snapshot {
            let payload: Value = job.get("payload");
            if snapshot.input_epoch != epoch {
                return Err(StorageError::Stale);
            }
            if !snapshot.payload.is_object()
                || !valid_id(&snapshot.snapshot_id)
                || snapshot.payload.get("snapshot").and_then(Value::as_str)
                    != Some(snapshot.snapshot_id.as_str())
                || payload.get("question_id").and_then(Value::as_str)
                    != Some(snapshot.question_id.as_str())
                || payload.get("question_revision").and_then(Value::as_i64)
                    != Some(i64::from(snapshot.question_revision))
            {
                return Err(StorageError::InvalidInput);
            }
        }
        let inserted=sqlx::query("INSERT INTO si04.job_effects(project_id,job_id,effect_key,generation) VALUES($1::text::uuid,$2::text::uuid,$3,$4) ON CONFLICT DO NOTHING")
            .bind(&self.project_id).bind(&lease.job_id).bind(effect_key).bind(lease.generation).execute(&mut *tx).await?.rows_affected();
        if inserted == 0 {
            tx.commit().await?;
            return Ok(false);
        }
        if let Some(snapshot) = snapshot {
            sqlx::query("INSERT INTO si04.snapshots(project_id,snapshot_id,job_id,question_id,question_revision,input_epoch,payload,input_manifest) SELECT $1::text::uuid,$2::text::uuid,$3::text::uuid,$4,$5,$6,$7,COALESCE(jsonb_agg(observation_id::text ORDER BY observation_id),'[]'::jsonb) FROM si04.observations WHERE project_id=$1::text::uuid AND question_id=$4 AND question_revision=$5 AND superseded_by IS NULL AND withdrawn_at IS NULL")
                .bind(&self.project_id).bind(&snapshot.snapshot_id).bind(&lease.job_id).bind(&snapshot.question_id).bind(snapshot.question_revision).bind(snapshot.input_epoch).bind(&snapshot.payload).execute(&mut *tx).await?;
        }
        // Recheck wall-clock expiry at effect commit, not just transaction start.
        let changed=sqlx::query("UPDATE si04.jobs SET state='succeeded',worker_id=NULL,lease_until=NULL WHERE project_id=$1::text::uuid AND job_id=$2::text::uuid AND generation=$3 AND worker_id=$4 AND state='running' AND lease_until>clock_timestamp()")
            .bind(&self.project_id).bind(&lease.job_id).bind(lease.generation).bind(worker_id).execute(&mut *tx).await?.rows_affected();
        if changed != 1 {
            return Err(StorageError::Stale);
        }
        tx.commit().await?;
        Ok(true)
    }
    pub async fn set_paused(&self, paused: bool) -> Result<(), StorageError> {
        let mut tx = self.pool.begin().await?;
        self.lock_control(&mut tx).await?;
        sqlx::query("UPDATE si04.project_control SET paused=$2 WHERE project_id=$1::text::uuid")
            .bind(&self.project_id)
            .bind(paused)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(())
    }
    pub async fn aggregate_input(
        &self,
        question_id: &str,
        revision: i32,
    ) -> Result<Value, StorageError> {
        if !bounded(question_id) || revision <= 0 {
            return Err(StorageError::InvalidInput);
        }
        let mut tx = self.pool.begin().await?;
        sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY")
            .execute(&mut *tx)
            .await?;
        let epoch: i64=sqlx::query_scalar("SELECT COALESCE((SELECT epoch FROM si04.project_control WHERE project_id=$1::text::uuid),0)")
            .bind(&self.project_id).fetch_one(&mut *tx).await?;
        let exists: bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM si04.question_revisions WHERE project_id=$1::text::uuid AND question_id=$2 AND revision=$3)")
            .bind(&self.project_id).bind(question_id).bind(revision).fetch_one(&mut *tx).await?;
        if !exists {
            return Err(StorageError::Forbidden);
        }
        let rows: Value=sqlx::query_scalar("SELECT COALESCE(jsonb_agg(jsonb_build_object('observation_id',observation_id::text,'source_id',source_id::text,'external_key',external_key,'question_id',question_id,'question_revision',question_revision,'answer',answer,'missing_reason',missing_reason,'observed_at',extract(epoch from observed_at)::bigint) ORDER BY observation_id),'[]'::jsonb) FROM si04.observations WHERE project_id=$1::text::uuid AND question_id=$2 AND question_revision=$3 AND superseded_by IS NULL AND withdrawn_at IS NULL")
            .bind(&self.project_id).bind(question_id).bind(revision).fetch_one(&mut *tx).await?;
        tx.commit().await?;
        Ok(
            json!({"project_id":self.project_id,"question_id":question_id,"question_revision":revision,"epoch":epoch,"rows":rows}),
        )
    }
    pub async fn latest_snapshot(
        &self,
        question_id: &str,
        revision: i32,
    ) -> Result<Option<Value>, StorageError> {
        if !bounded(question_id) || revision <= 0 {
            return Err(StorageError::InvalidInput);
        }
        Ok(sqlx::query_scalar("SELECT jsonb_build_object('snapshot_id',s.snapshot_id::text,'project_id',s.project_id::text,'job_id',s.job_id::text,'question_id',s.question_id,'question_revision',s.question_revision,'input_epoch',s.input_epoch,'input_manifest',s.input_manifest,'payload',s.payload,'created_at',extract(epoch from s.created_at)::bigint,'stale',s.input_epoch<>c.epoch) FROM si04.snapshots s JOIN si04.project_control c USING(project_id) WHERE s.project_id=$1::text::uuid AND s.question_id=$2 AND s.question_revision=$3 ORDER BY s.created_at DESC,s.snapshot_id DESC LIMIT 1")
            .bind(&self.project_id).bind(question_id).bind(revision).fetch_optional(&self.pool).await?)
    }
}