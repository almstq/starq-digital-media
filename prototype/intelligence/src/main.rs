use axum::{extract::State,http::StatusCode,response::Html,routing::{get,post},Json,Router};
use serde::{Deserialize,Serialize};
use sqlx::{sqlite::SqlitePoolOptions,SqlitePool};
#[derive(Deserialize)]
struct Observation { source:String, external_key:String, question:String, answer:Option<String> }
#[derive(Serialize,sqlx::FromRow)]
struct Count { question:String, answer:Option<String>, count:i64 }
type ApiError=(StatusCode,&'static str);
fn db_error(_:sqlx::Error)->ApiError {(StatusCode::INTERNAL_SERVER_ERROR,"Database operation failed")}
async fn init(url:&str)->Result<SqlitePool,sqlx::Error>{
 let db=SqlitePoolOptions::new().max_connections(1).connect(url).await?;
 sqlx::query("CREATE TABLE IF NOT EXISTS observations (source TEXT NOT NULL, external_key TEXT NOT NULL, question TEXT NOT NULL, answer TEXT, PRIMARY KEY(source,external_key))").execute(&db).await?;
 Ok(db)
}
async fn ingest(State(db):State<SqlitePool>,Json(o):Json<Observation>)->Result<(StatusCode,Json<serde_json::Value>),ApiError>{
 if [&o.source,&o.external_key,&o.question].iter().any(|s|s.trim().is_empty()||s.len()>256)||o.answer.as_ref().is_some_and(|s|s.len()>4096){return Err((StatusCode::UNPROCESSABLE_ENTITY,"Invalid observation"))}
 let mut tx=db.begin().await.map_err(db_error)?;
 let n=sqlx::query("INSERT INTO observations VALUES (?,?,?,?) ON CONFLICT(source,external_key) DO NOTHING").bind(&o.source).bind(&o.external_key).bind(&o.question).bind(&o.answer).execute(&mut *tx).await.map_err(db_error)?.rows_affected();
 if n==0 {
 let old:(String,Option<String>)=sqlx::query_as("SELECT question,answer FROM observations WHERE source=? AND external_key=?").bind(&o.source).bind(&o.external_key).fetch_one(&mut *tx).await.map_err(db_error)?;
 if old!=(o.question,o.answer){return Err((StatusCode::CONFLICT,"Source key already has different content"))}
 }
 tx.commit().await.map_err(db_error)?;
 Ok((if n==1{StatusCode::CREATED}else{StatusCode::OK},Json(serde_json::json!({"inserted":n==1}))))
}
async fn counts(State(db):State<SqlitePool>)->Result<Json<Vec<Count>>,ApiError>{
 Ok(Json(sqlx::query_as("SELECT question,answer,COUNT(*) AS count FROM observations GROUP BY question,answer ORDER BY question,answer LIMIT 1000").fetch_all(&db).await.map_err(db_error)?))
}
fn app(db:SqlitePool)->Router{Router::new().route("/",get(||async{Html(include_str!("../ui/index.html"))})).route("/social-accounts",get(||async{Html(include_str!("../ui/social-accounts.html"))})).route("/health",get(||async{"ok"})).route("/observations",post(ingest)).route("/counts",get(counts)).with_state(db)}
#[tokio::main]
async fn main()->Result<(),Box<dyn std::error::Error>>{
 let db=init("sqlite://intelligence.db?mode=rwc").await?;
 let listener=tokio::net::TcpListener::bind("127.0.0.1:8787").await?;
 axum::serve(listener,app(db)).await?;Ok(())
}
#[cfg(test)]
mod tests{
 use super::*;
 #[tokio::test]
 async fn duplicate_and_missing(){
 let db=init("sqlite::memory:").await.unwrap();
 let make=||Observation{source:"fixture".into(),external_key:"1".into(),question:"AI adoption".into(),answer:None};
 assert_eq!(ingest(State(db.clone()),Json(make())).await.unwrap().0,StatusCode::CREATED);
 assert_eq!(ingest(State(db.clone()),Json(make())).await.unwrap().0,StatusCode::OK);
 let mut changed=make();changed.answer=Some("yes".into());
 assert_eq!(ingest(State(db.clone()),Json(changed)).await.unwrap_err().0,StatusCode::CONFLICT);
 let rows=counts(State(db)).await.unwrap().0;
 assert_eq!(rows[0].count,1);assert!(rows[0].answer.is_none());
 }
}
