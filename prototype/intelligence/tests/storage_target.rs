//! No connection is attempted for rejected targets. RED execution deferred by manager build embargo.
#[path = "../src/storage.rs"]
mod storage;
use storage::{ProjectStore, StorageError};

#[tokio::test]
async fn target_rejects_shared_remote_and_implicit_database_before_connecting() {
    for url in [
        "postgres://fixture@127.0.0.1:5432/starq_intelligence_si04_test",
        "postgres://fixture@localhost:55439/starq_intelligence_si04_test",
        "postgres://fixture@192.0.2.1:55439/starq_intelligence_si04_test",
        "postgres://fixture@127.0.0.1:55439/postgres",
        "postgres://fixture@127.0.0.1:55439/",
        "postgres://fixture@127.0.0.1:55439/starq_intelligence_si04_test?host=/synthetic-socket",
        "postgres://fixture@127.0.0.1:55439/starq_intelligence_si04_test?dbname=postgres",
        "http://fixture@127.0.0.1:55439/starq_intelligence_si04_test",
        "postgres://fixture@127.0.0.1/starq_intelligence_si04_test",
    ] {
        assert!(matches!(
            ProjectStore::connect(url, "00000000-0000-0000-0000-000000000001").await,
            Err(StorageError::InvalidTarget)
        ));
    }
}

#[tokio::test]
async fn malformed_project_is_rejected_before_any_network_access() {
    assert!(matches!(
        ProjectStore::connect(
            "postgres://fixture@127.0.0.1:55439/starq_intelligence_si04_test",
            "not-a-uuid"
        )
        .await,
        Err(StorageError::InvalidInput)
    ));
}