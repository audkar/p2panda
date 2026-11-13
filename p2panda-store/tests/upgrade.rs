// SPDX-License-Identifier: MIT OR Apache-2.0

use p2panda_store::sqlite::SqliteStoreBuilder;
use sqlx::migrate::Migrator;

static LEGACY: Migrator = sqlx::migrate!("tests/fixtures/v0_7_1");

#[tokio::test]
async fn upgrade_preserves_history_and_cursors_and_rebuilds_only_ordering()
-> Result<(), Box<dyn std::error::Error>> {
    let store = SqliteStoreBuilder::memory()
        .run_default_migrations(false)
        .build()
        .await?;
    let pool = store.pool();
    LEGACY.run(pool).await?;
    sqlx::query("INSERT INTO cursors_v1 VALUES ('test', X'0102')")
        .execute(pool)
        .await?;
    sqlx::query("INSERT INTO orderer_ready_v1 VALUES ('cached', 1, TRUE)")
        .execute(pool)
        .await?;
    let applied: Vec<(i64, Vec<u8>)> =
        sqlx::query_as("SELECT version, checksum FROM _sqlx_migrations ORDER BY version")
            .fetch_all(pool)
            .await?;
    p2panda_store::sqlite::run_pending_migrations(pool).await?;
    let cursor: Vec<u8> = sqlx::query_scalar("SELECT cursor FROM cursors_v1 WHERE name = 'test'")
        .fetch_one(pool)
        .await?;
    assert_eq!(cursor, vec![1, 2]);
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM orderer_ready_v1")
        .fetch_one(pool)
        .await?;
    assert_eq!(count, 0);
    sqlx::query("INSERT INTO orderer_ready_v1 VALUES ('topic', 'new', 1, TRUE)")
        .execute(pool)
        .await?;
    for (version, checksum) in applied {
        let actual: Vec<u8> =
            sqlx::query_scalar("SELECT checksum FROM _sqlx_migrations WHERE version = ?")
                .bind(version)
                .fetch_one(pool)
                .await?;
        assert_eq!(actual, checksum, "migration {version}");
    }
    // Reopening must neither reject legacy history nor clear the rebuilt cache again.
    p2panda_store::sqlite::run_pending_migrations(pool).await?;
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM orderer_ready_v1")
        .fetch_one(pool)
        .await?;
    assert_eq!(count, 1);
    Ok(())
}

#[tokio::test]
async fn upgrade_rejects_unknown_checksums_without_rewriting_history()
-> Result<(), Box<dyn std::error::Error>> {
    let store = SqliteStoreBuilder::memory()
        .run_default_migrations(false)
        .build()
        .await?;
    let pool = store.pool();
    LEGACY.run(pool).await?;
    sqlx::query("UPDATE _sqlx_migrations SET checksum = X'1234' WHERE version = 20250928132846")
        .execute(pool)
        .await?;
    let error = p2panda_store::sqlite::run_pending_migrations(pool)
        .await
        .expect_err("unknown schema must fail closed");
    assert!(matches!(
        error,
        p2panda_store::sqlite::SqliteError::Migrate(sqlx::migrate::MigrateError::VersionMismatch(
            20250928132846
        ))
    ));
    let checksum: Vec<u8> =
        sqlx::query_scalar("SELECT checksum FROM _sqlx_migrations WHERE version = 20250928132846")
            .fetch_one(pool)
            .await?;
    assert_eq!(checksum, vec![0x12, 0x34]);
    Ok(())
}
