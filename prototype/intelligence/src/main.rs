use axum::{extract::{State,Query},http::StatusCode,response::Html,routing::{get,post},Json,Router};
use serde::{Deserialize,Serialize};
use sqlx::{sqlite::SqlitePoolOptions,SqlitePool};
mod analytics;
mod intake;
mod intake_http;
mod jobs;
mod storage;
mod synthetic_auth;
#[cfg(feature = "postgres-worker")]
mod pipeline;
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
 // Fetch one extra group so the prototype never presents partial research as complete.
 let rows:Vec<Count>=sqlx::query_as("SELECT question,answer,COUNT(*) AS count FROM observations GROUP BY question,answer ORDER BY question,answer LIMIT 1001").fetch_all(&db).await.map_err(db_error)?;
 if rows.len()>1000{return Err((StatusCode::UNPROCESSABLE_ENTITY,"Counts exceed the prototype limit of 1,000 groups; no partial results returned"))}
 Ok(Json(rows))
}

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
// A rowid high-water mark is stable ONLY for this append-only synthetic SQLite prototype.
// Production must use versioned, project-scoped analysis snapshots with deletion invalidation.
async fn counts_page(State(db):State<SqlitePool>,Query(q):Query<PageQuery>)->Result<Json<CountsPage>,ApiError>{
    let limit=q.limit.unwrap_or(50);
    let offset=q.offset.unwrap_or(0);
    if !(1..=100).contains(&limit)||offset<0||q.snapshot.is_some_and(|s|s<0)
        ||(offset>0&&q.snapshot.is_none())
        ||q.question.as_ref().is_some_and(|s|s.trim().is_empty()||s.len()>256){
        return Err((StatusCode::UNPROCESSABLE_ENTITY,"Invalid counts page parameters"))
    }
    let mut tx=db.begin().await.map_err(db_error)?;
    let high:i64=sqlx::query_scalar("SELECT COALESCE(MAX(rowid),0) FROM observations").fetch_one(&mut *tx).await.map_err(db_error)?;
    let snapshot=q.snapshot.unwrap_or(high);
    if snapshot>high{return Err((StatusCode::UNPROCESSABLE_ENTITY,"Snapshot unavailable"))}
    let filter=q.question.as_deref();
    let total_observations:i64=sqlx::query_scalar("SELECT COUNT(*) FROM observations WHERE rowid<=? AND (? IS NULL OR question=?)")
        .bind(snapshot).bind(filter).bind(filter).fetch_one(&mut *tx).await.map_err(db_error)?;
    let total_groups:i64=sqlx::query_scalar("SELECT COUNT(*) FROM (SELECT 1 FROM observations WHERE rowid<=? AND (? IS NULL OR question=?) GROUP BY question,answer)")
        .bind(snapshot).bind(filter).bind(filter).fetch_one(&mut *tx).await.map_err(db_error)?;
    if offset>0&&offset>=total_groups{return Err((StatusCode::UNPROCESSABLE_ENTITY,"Page offset unavailable"))}
    let items:Vec<Count>=sqlx::query_as("SELECT question,answer,COUNT(*) AS count FROM observations WHERE rowid<=? AND (? IS NULL OR question=?) GROUP BY question,answer ORDER BY question COLLATE BINARY,answer COLLATE BINARY LIMIT ? OFFSET ?")
        .bind(snapshot).bind(filter).bind(filter).bind(limit).bind(offset).fetch_all(&mut *tx).await.map_err(db_error)?;
    let end=offset+items.len() as i64;
    let next_offset=(end<total_groups).then_some(end);
    tx.commit().await.map_err(db_error)?;
    Ok(Json(CountsPage{snapshot,offset,total_groups,total_observations,next_offset,items}))
}

fn app(db:SqlitePool)->Router{Router::new().route("/",get(||async{Html(include_str!("../ui/index.html"))})).route("/social-accounts",get(||async{Html(include_str!("../ui/social-accounts.html"))})).route("/health",get(||async{"ok"})).route("/observations",post(ingest)).route("/counts",get(counts)).route("/counts/page",get(counts_page)).with_state(db)}
#[tokio::main]
async fn main()->Result<(),Box<dyn std::error::Error>>{
 match std::env::var("STARQ_INTELLIGENCE_MODE") {
  Ok(mode) if mode == "synthetic" => {
   #[cfg(feature = "postgres-worker")]
   return pipeline::serve().await;
   #[cfg(not(feature = "postgres-worker"))]
   return Err("Synthetic mode requires the postgres-worker build feature".into());
  }
  Ok(_) | Err(std::env::VarError::NotUnicode(_)) => return Err("Invalid application mode; refusing fallback".into()),
  Err(std::env::VarError::NotPresent) => {}
 }
 let db=init("sqlite://intelligence.db?mode=rwc").await?;
 let listener=tokio::net::TcpListener::bind("127.0.0.1:8787").await?;
 axum::serve(listener,app(db)).await?;Ok(())
}
#[cfg(test)]
mod tests{
 use super::*;
 use axum::{body::{Body,to_bytes},http::Request};
 use tower::ServiceExt;
 #[tokio::test]
 async fn http_contract(){
 let router=app(init("sqlite::memory:").await.unwrap());
 for (path,expected) in [("/","Evidence intake"),("/social-accounts","Manual shortcuts only"),("/health","ok")]{
 let response=router.clone().oneshot(Request::builder().uri(path).body(Body::empty()).unwrap()).await.unwrap();
 assert_eq!(response.status(),StatusCode::OK);
 let body=to_bytes(response.into_body(),16384).await.unwrap();
 assert!(std::str::from_utf8(&body).unwrap().contains(expected));
 }
 for (body,status) in [
 (r#"{"source":"fixture","external_key":"1","question":"Q","answer":null}"#,StatusCode::CREATED),
 (r#"{"source":"fixture","external_key":"1","question":"Q","answer":null}"#,StatusCode::OK),
 (r#"{"source":"fixture","external_key":"1","question":"Q","answer":"changed"}"#,StatusCode::CONFLICT),
 (r#"{"source":" ","external_key":"2","question":"Q","answer":null}"#,StatusCode::UNPROCESSABLE_ENTITY),
 ("{",StatusCode::BAD_REQUEST)]{
 let response=router.clone().oneshot(Request::builder().method("POST").uri("/observations").header("Content-Type","application/json").body(Body::from(body)).unwrap()).await.unwrap();
 assert_eq!(response.status(),status);
 }
 let response=router.oneshot(Request::builder().uri("/counts").body(Body::empty()).unwrap()).await.unwrap();
 assert_eq!(response.status(),StatusCode::OK);
 let body=to_bytes(response.into_body(),16384).await.unwrap();
 assert_eq!(serde_json::from_slice::<serde_json::Value>(&body).unwrap(),serde_json::json!([{"question":"Q","answer":null,"count":1}]));
 }
 #[tokio::test]
 async fn counts_refuse_incomplete_results(){
 let db=init("sqlite::memory:").await.unwrap();
 sqlx::query("WITH RECURSIVE n(x) AS (SELECT 1 UNION ALL SELECT x+1 FROM n WHERE x<1000) INSERT INTO observations SELECT 'fixture', CAST(x AS TEXT), CAST(x AS TEXT), NULL FROM n").execute(&db).await.unwrap();
 assert_eq!(counts(State(db.clone())).await.unwrap().0.len(),1000);
 sqlx::query("INSERT INTO observations VALUES ('fixture','extra','extra',NULL)").execute(&db).await.unwrap();
 let result=counts(State(db)).await;
 assert!(matches!(result,Err((StatusCode::UNPROCESSABLE_ENTITY,_))),"Partial research counts must not be returned as success");
 }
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

 #[tokio::test]
 async fn paginated_snapshot_preserves_complete_groups(){
    let db=init("sqlite::memory:").await.unwrap();
    sqlx::query("WITH RECURSIVE n(x) AS (SELECT 1 UNION ALL SELECT x+1 FROM n WHERE x<1001) INSERT INTO observations SELECT 'fixture', CAST(x AS TEXT), 'Q', printf('%04d',x) FROM n").execute(&db).await.unwrap();
    let first=counts_page(State(db.clone()),Query(PageQuery{snapshot:None,offset:None,limit:Some(100),question:Some("Q".into())})).await.unwrap().0;
    assert_eq!(first.total_groups,1001);assert_eq!(first.total_observations,1001);assert_eq!(first.items.len(),100);
    let snapshot=first.snapshot;
    sqlx::query("INSERT INTO observations VALUES ('fixture','late','Q','0000'),('fixture','late2','Q','0001'),('fixture','other','R',NULL)").execute(&db).await.unwrap();
    let mut all:Vec<String>=first.items.into_iter().map(|c|c.answer.unwrap()).collect();
    let mut next=first.next_offset;
    while let Some(offset)=next {
       let page=counts_page(State(db.clone()),Query(PageQuery{snapshot:Some(snapshot),offset:Some(offset),limit:Some(100),question:Some("Q".into())})).await.unwrap().0;
       assert_eq!(page.total_groups,1001);assert_eq!(page.total_observations,1001);assert!(page.items.iter().all(|c|c.count==1));
       all.extend(page.items.into_iter().map(|c|c.answer.unwrap()));next=page.next_offset;
    }
    assert_eq!(all.len(),1001);assert_eq!(all.first().unwrap(),"0001");assert_eq!(all.last().unwrap(),"1001");
    assert!(all.windows(2).all(|p|p[0]<p[1]));
    let fresh=counts_page(State(db),Query(PageQuery{snapshot:None,offset:None,limit:Some(100),question:Some("Q".into())})).await.unwrap().0;
    assert_eq!(fresh.total_groups,1002);assert_eq!(fresh.total_observations,1003);
 }
 #[tokio::test]
 async fn paginated_http_validation_and_missing(){
    let db=init("sqlite::memory:").await.unwrap();
    sqlx::query("INSERT INTO observations VALUES ('fixture','1','Q',NULL),('fixture','2','Q',''),('fixture','3','R',NULL)").execute(&db).await.unwrap();
    let router=app(db);
    for uri in ["/counts/page?limit=0","/counts/page?limit=101","/counts/page?offset=1","/counts/page?snapshot=999","/counts/page?question=%20","/counts/page?snapshot=3&offset=9"]{
       let response=router.clone().oneshot(Request::builder().uri(uri).body(Body::empty()).unwrap()).await.unwrap();
       assert_eq!(response.status(),StatusCode::UNPROCESSABLE_ENTITY, "{uri}");
    }
    let response=router.oneshot(Request::builder().uri("/counts/page?question=Q&limit=2").body(Body::empty()).unwrap()).await.unwrap();
    assert_eq!(response.status(),StatusCode::OK);
    let body=to_bytes(response.into_body(),16384).await.unwrap();
    let value:serde_json::Value=serde_json::from_slice(&body).unwrap();
    assert_eq!(value["total_groups"],2);assert_eq!(value["total_observations"],2);
    assert!(value["items"][0]["answer"].is_null());assert_eq!(value["items"][1]["answer"],"");
    assert!(value["next_offset"].is_null());
 }

}
