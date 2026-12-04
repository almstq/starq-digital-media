//! SI-07 limited synthetic scalar aggregation. No IO or authorization in this module.
//! The repository supplies canonical current evidence and consistent project generation.
//! HTTP callers MUST authorize before loading evidence or resolving snapshot handles.
use serde::Serialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

pub const MAX_RECORDS: usize = 100_000;
pub const MAX_GROUPS: usize = 10_000;
#[derive(Clone, Debug, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JobStatus {
    Unavailable,
    Queued,
    Running,
    RetryScheduled,
    Succeeded,
    Quarantined,
    Cancelled,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, serde::Deserialize)]
pub struct JobInfo {
    pub id: Option<String>,
    pub status: JobStatus,
}
#[derive(Clone, Debug, PartialEq, Serialize, serde::Deserialize)]
pub struct SnapshotContext {
    pub snapshot: String,
    pub data_revision: String,
    pub project_id: String,
    pub question_id: String,
    pub question_revision: u32,
    /// UTC Unix seconds, matching the storage boundary. No synthetic fallback clock.
    pub computed_at: i64,
    pub source_updated_at: Option<i64>,
    pub job: JobInfo,
    /// Approved instrument categories; null is represented only by missing reasons.
    #[serde(skip)]
    pub categories: Vec<Value>,
}
#[derive(Clone, Debug)]
pub struct Observation {
    pub project_id: String,
    pub observation_id: String,
    pub source_id: String,
    pub question_id: String,
    pub question_revision: u32,
    pub answer: Value,
    pub missing_reason: Option<String>,
    /// False for withdrawn/superseded evidence. Correction replaces canonical row.
    pub active: bool,
}
#[derive(Clone, Debug, PartialEq, Serialize, serde::Deserialize)]
pub struct Bucket {
    pub answer: Value,
    pub missing_reason: Option<String>,
    pub count: u64,
}
#[derive(Clone, Debug, PartialEq, Serialize, serde::Deserialize)]
pub struct Snapshot {
    #[serde(flatten)]
    pub context: SnapshotContext,
    /// Includes missing answers; units are observations, never distinct people.
    pub denominator: u64,
    pub answered: u64,
    pub missing: u64,
    pub sources: Vec<String>,
    pub items: Vec<Bucket>,
}
#[derive(Clone, Debug, PartialEq, Serialize, serde::Deserialize)]
pub struct Page {
    #[serde(flatten)]
    pub context: SnapshotContext,
    pub denominator: u64,
    pub answered: u64,
    pub missing: u64,
    pub sources: Vec<String>,
    pub total_groups: usize,
    pub offset: usize,
    pub next_offset: Option<usize>,
    pub items: Vec<Bucket>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AnalyticsError {
    InvalidContext,
    InvalidEvidence,
    DuplicateEvidence,
    LimitExceeded,
    InvalidPage,
    SnapshotUnavailable,
}
fn token(s: &str) -> bool {
    !s.trim().is_empty() && s.len() <= 256
}
// Type prefix prevents JSON number 0, string "0", false and missing from colliding.
// Order is deterministic UTF-8 lexical order within scalar type and missing reason.
fn key(value: &Value, reason: Option<&str>) -> Result<String, AnalyticsError> {
    match value {
        Value::Null => reason
            .filter(|r| token(r))
            .map(|r| format!("0:{r}"))
            .ok_or(AnalyticsError::InvalidEvidence),
        Value::Bool(_) | Value::Number(_) | Value::String(_) if reason.is_none() => {
            if value.as_str().is_some_and(|s| s.len() > 4096) {
                return Err(AnalyticsError::InvalidEvidence);
            }
            let prefix = match value {
                Value::Bool(_) => "1:",
                Value::Number(_) => "2:",
                _ => "3:",
            };
            Ok(format!("{prefix}{value}"))
        }
        _ => Err(AnalyticsError::InvalidEvidence),
    }
}
pub fn aggregate(
    context: SnapshotContext,
    rows: &[Observation],
) -> Result<Snapshot, AnalyticsError> {
    if ![
        &context.snapshot,
        &context.data_revision,
        &context.project_id,
        &context.question_id,
    ]
    .iter()
    .all(|v| token(v))
        || context.question_revision == 0
        || context.computed_at < 0
        || context
            .source_updated_at
            .is_some_and(|v| v < 0 || v > context.computed_at)
        || (context.job.status == JobStatus::Unavailable) != context.job.id.is_none()
        || context.job.id.as_ref().is_some_and(|v| !token(v))
    {
        return Err(AnalyticsError::InvalidContext);
    }
    if rows.len() > MAX_RECORDS || context.categories.len() > MAX_GROUPS {
        return Err(AnalyticsError::LimitExceeded);
    }
    let mut buckets = BTreeMap::new();
    for value in &context.categories {
        let k = key(value, None)?;
        if buckets
            .insert(
                k,
                Bucket {
                    answer: value.clone(),
                    missing_reason: None,
                    count: 0,
                },
            )
            .is_some()
        {
            return Err(AnalyticsError::InvalidContext);
        }
    }
    let mut seen = BTreeSet::new();
    let mut sources = BTreeSet::new();
    let mut denominator = 0;
    let mut missing = 0;
    for row in rows.iter().filter(|r| {
        r.project_id == context.project_id
            && r.question_id == context.question_id
            && r.question_revision == context.question_revision
            && r.active
    }) {
        if !token(&row.observation_id) || !token(&row.source_id) {
            return Err(AnalyticsError::InvalidEvidence);
        }
        if !seen.insert(&row.observation_id) {
            return Err(AnalyticsError::DuplicateEvidence);
        }
        let k = key(&row.answer, row.missing_reason.as_deref())?;
        let bucket = buckets.entry(k).or_insert_with(|| Bucket {
            answer: row.answer.clone(),
            missing_reason: row.missing_reason.clone(),
            count: 0,
        });
        bucket.count += 1;
        denominator += 1;
        missing += u64::from(row.answer.is_null());
        sources.insert(row.source_id.clone());
        if buckets.len() > MAX_GROUPS {
            return Err(AnalyticsError::LimitExceeded);
        }
    }
    Ok(Snapshot {
        context,
        denominator,
        answered: denominator - missing,
        missing,
        sources: sources.into_iter().collect(),
        items: buckets.into_values().collect(),
    })
}
impl Snapshot {
    /// Caller reads current project generation and checks authorization on EVERY page.
    /// Any generation change (including correction/withdrawal) refuses old snapshots.
    pub fn page(
        &self,
        project_id: &str,
        snapshot: &str,
        current_revision: &str,
        offset: usize,
        limit: usize,
    ) -> Result<Page, AnalyticsError> {
        if self.context.project_id != project_id
            || self.context.snapshot != snapshot
            || self.context.data_revision != current_revision
        {
            return Err(AnalyticsError::SnapshotUnavailable);
        }
        if !(1..=100).contains(&limit) || (offset > 0 && offset >= self.items.len()) {
            return Err(AnalyticsError::InvalidPage);
        }
        let end = offset.saturating_add(limit).min(self.items.len());
        Ok(Page {
            context: self.context.clone(),
            denominator: self.denominator,
            answered: self.answered,
            missing: self.missing,
            sources: self.sources.clone(),
            total_groups: self.items.len(),
            offset,
            next_offset: (end < self.items.len()).then_some(end),
            items: self.items[offset..end].to_vec(),
        })
    }
}