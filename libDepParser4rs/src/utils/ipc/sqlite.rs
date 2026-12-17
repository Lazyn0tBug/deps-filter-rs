use serde::Serialize;
use serde_json::json;
use sqlx::{sqlite::SqlitePoolOptions, Pool, Sqlite};
use std::collections::HashMap;

#[derive(Debug, Serialize)]
struct DepsData {
    confirmed: i32,
    unconfirmed: i32,
    rejected: i32,
}

#[derive(Debug)]
struct Data {
    filenum: i32,
    deps_data: DepsData,
    project_name: String,
}

async fn create_table(pool: &Pool<Sqlite>) -> Result<(), sqlx::Error> {
    sqlx::query(
        "CREATE TABLE IF NOT EXISTS data (
            id INTEGER PRIMARY KEY,
            filenum INTEGER,
            confirmed INTEGER,
            unconfirmed INTEGER,
            rejected INTEGER,
            project_name TEXT,
            stored_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP
        )",
    )
    .execute(pool)
    .await?;
    Ok(())
}
