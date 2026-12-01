//! SQLx transactions against an in-memory SQLite database.

use sqlx::sqlite::SqlitePoolOptions;
use sqlx::{Row, SqlitePool};

pub async fn setup() -> Result<SqlitePool, sqlx::Error> {
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await?;
    sqlx::query("CREATE TABLE notes (id INTEGER PRIMARY KEY, body TEXT NOT NULL)")
        .execute(&pool)
        .await?;
    Ok(pool)
}

pub async fn insert(pool: &SqlitePool, body: &str) -> Result<i64, sqlx::Error> {
    let mut transaction = pool.begin().await?;
    let result = sqlx::query("INSERT INTO notes (body) VALUES (?)")
        .bind(body)
        .execute(&mut *transaction)
        .await?;
    transaction.commit().await?;
    Ok(result.last_insert_rowid())
}

pub async fn insert_then_rollback(pool: &SqlitePool, body: &str) -> Result<(), sqlx::Error> {
    let mut transaction = pool.begin().await?;
    sqlx::query("INSERT INTO notes (body) VALUES (?)")
        .bind(body)
        .execute(&mut *transaction)
        .await?;
    transaction.rollback().await?;
    Ok(())
}

pub async fn count(pool: &SqlitePool) -> Result<i64, sqlx::Error> {
    let row = sqlx::query("SELECT COUNT(*) AS total FROM notes")
        .fetch_one(pool)
        .await?;
    Ok(row.get::<i64, _>("total"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn commit_persists_and_rollback_does_not() {
        let pool = setup().await.unwrap();
        insert(&pool, "kept").await.unwrap();
        insert_then_rollback(&pool, "discarded").await.unwrap();
        assert_eq!(count(&pool).await.unwrap(), 1);
    }
}
