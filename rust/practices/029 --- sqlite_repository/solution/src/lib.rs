//! Async SQLite note repository: migration, CRUD, transactional batch insert
//! and offset pagination.

use std::fmt;

use sqlx::error::DatabaseError;
use sqlx::sqlite::{SqlitePool, SqlitePoolOptions, SqliteRow};
use sqlx::Row;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Note {
    pub id: i64,
    pub title: String,
    pub body: String,
    pub created_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewNote {
    pub title: String,
    pub body: String,
    pub created_at: i64,
}

#[derive(Debug)]
pub enum CreateError {
    InvalidInput(&'static str),
    DuplicateTitle(String),
    Db(sqlx::Error),
}

impl fmt::Display for CreateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CreateError::InvalidInput(message) => write!(f, "invalid input: {message}"),
            CreateError::DuplicateTitle(title) => write!(f, "note title already exists: {title}"),
            CreateError::Db(err) => write!(f, "database error: {err}"),
        }
    }
}

impl std::error::Error for CreateError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            CreateError::Db(err) => Some(err),
            _ => None,
        }
    }
}

impl From<sqlx::Error> for CreateError {
    fn from(err: sqlx::Error) -> Self {
        CreateError::Db(err)
    }
}

fn classify_insert_error(err: sqlx::Error, title: &str) -> CreateError {
    if let sqlx::Error::Database(db_err) = &err {
        if DatabaseError::is_unique_violation(db_err.as_ref()) {
            return CreateError::DuplicateTitle(title.to_string());
        }
    }
    CreateError::Db(err)
}

fn normalize(input: NewNote) -> Result<(String, String, i64), CreateError> {
    let title = input.title.trim().to_string();
    if title.is_empty() {
        return Err(CreateError::InvalidInput("title must not be empty"));
    }
    if title.chars().count() > 200 {
        return Err(CreateError::InvalidInput(
            "title must be at most 200 characters",
        ));
    }
    let body = input.body.trim().to_string();
    Ok((title, body, input.created_at))
}

fn row_to_note(row: &SqliteRow) -> Result<Note, sqlx::Error> {
    Ok(Note {
        id: row.try_get("id")?,
        title: row.try_get("title")?,
        body: row.try_get("body")?,
        created_at: row.try_get("created_at")?,
    })
}

#[derive(Clone)]
pub struct NoteRepository {
    pool: SqlitePool,
}
impl NoteRepository {
    pub async fn connect(url: &str) -> Result<Self, sqlx::Error> {
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect(url)
            .await?;
        Ok(Self { pool })
    }

    pub async fn migrate(&self) -> Result<(), sqlx::Error> {
        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS notes (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                title TEXT NOT NULL UNIQUE,
                body TEXT NOT NULL,
                created_at INTEGER NOT NULL
            )
            "#,
        )
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn create(&self, input: NewNote) -> Result<Note, CreateError> {
        let (title, body, created_at) = normalize(input)?;
        let done = sqlx::query(
            "INSERT INTO notes (title, body, created_at) VALUES (?1, ?2, ?3)",
        )
        .bind(&title)
        .bind(&body)
        .bind(created_at)
        .execute(&self.pool)
        .await
        .map_err(|err| classify_insert_error(err, &title))?;
        Ok(Note {
            id: done.last_insert_rowid(),
            title,
            body,
            created_at,
        })
    }

    pub async fn create_many(&self, inputs: Vec<NewNote>) -> Result<Vec<Note>, CreateError> {
        let mut tx = self.pool.begin().await.map_err(CreateError::Db)?;
        let mut created = Vec::with_capacity(inputs.len());
        for input in inputs {
            let (title, body, created_at) = match normalize(input) {
                Ok(fields) => fields,
                Err(err) => {
                    let _ = tx.rollback().await;
                    return Err(err);
                }
            };
            let result = sqlx::query(
                "INSERT INTO notes (title, body, created_at) VALUES (?1, ?2, ?3)",
            )
            .bind(&title)
            .bind(&body)
            .bind(created_at)
            .execute(&mut *tx)
            .await;
            match result {
                Ok(done) => created.push(Note {
                    id: done.last_insert_rowid(),
                    title,
                    body,
                    created_at,
                }),
                Err(err) => {
                    let _ = tx.rollback().await;
                    return Err(classify_insert_error(err, &title));
                }
            }
        }
        tx.commit().await.map_err(CreateError::Db)?;
        Ok(created)
    }

    pub async fn get(&self, id: i64) -> Result<Option<Note>, sqlx::Error> {
        let row = sqlx::query("SELECT id, title, body, created_at FROM notes WHERE id = ?1")
            .bind(id)
            .fetch_optional(&self.pool)
            .await?;
        row.as_ref().map(row_to_note).transpose()
    }

    pub async fn list_page(&self, limit: u32, offset: u32) -> Result<Vec<Note>, sqlx::Error> {
        let limit = limit.clamp(1, 100) as i64;
        let rows = sqlx::query(
            "SELECT id, title, body, created_at FROM notes ORDER BY id ASC LIMIT ?1 OFFSET ?2",
        )
        .bind(limit)
        .bind(offset as i64)
        .fetch_all(&self.pool)
        .await?;
        rows.iter().map(row_to_note).collect()
    }

    pub async fn update_body(&self, id: i64, body: &str) -> Result<bool, sqlx::Error> {
        let result = sqlx::query("UPDATE notes SET body = ?1 WHERE id = ?2")
            .bind(body.trim())
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(result.rows_affected() == 1)
    }

    pub async fn delete(&self, id: i64) -> Result<bool, sqlx::Error> {
        let result = sqlx::query("DELETE FROM notes WHERE id = ?1")
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(result.rows_affected() == 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn repo() -> NoteRepository {
        let repo = NoteRepository::connect("sqlite::memory:").await.unwrap();
        repo.migrate().await.unwrap();
        repo
    }

    fn note(title: &str, created_at: i64) -> NewNote {
        NewNote {
            title: title.to_string(),
            body: format!("body of {title}"),
            created_at,
        }
    }

    #[tokio::test]
    async fn create_get_and_list_trim_and_order() {
        let repo = repo().await;
        let created = repo
            .create(NewNote {
                title: "  first  ".into(),
                body: "  text  ".into(),
                created_at: 10,
            })
            .await
            .unwrap();
        assert!(created.id > 0);
        assert_eq!(created.title, "first");
        assert_eq!(created.body, "text");
        assert_eq!(repo.get(created.id).await.unwrap(), Some(created.clone()));

        repo.create(note("second", 20)).await.unwrap();
        let listed = repo.list_page(10, 0).await.unwrap();
        let titles: Vec<&str> = listed.iter().map(|n| n.title.as_str()).collect();
        assert_eq!(titles, vec!["first", "second"]);
        assert_eq!(repo.get(999).await.unwrap(), None);
    }

    #[tokio::test]
    async fn duplicate_title_maps_to_conflict() {
        let repo = repo().await;
        repo.create(note("same", 1)).await.unwrap();
        let err = repo.create(note("same", 2)).await.unwrap_err();
        assert!(matches!(err, CreateError::DuplicateTitle(ref t) if t == "same"));
        assert_eq!(repo.list_page(100, 0).await.unwrap().len(), 1);
    }

    #[tokio::test]
    async fn batch_insert_is_atomic() {
        let repo = repo().await;
        repo.create(note("existing", 1)).await.unwrap();

        let err = repo
            .create_many(vec![note("new-one", 2), note("existing", 3)])
            .await
            .unwrap_err();
        assert!(matches!(err, CreateError::DuplicateTitle(ref t) if t == "existing"));
        assert_eq!(repo.list_page(100, 0).await.unwrap().len(), 1);

        let err = repo
            .create_many(vec![
                note("ok", 4),
                NewNote {
                    title: "   ".into(),
                    body: "ignored".into(),
                    created_at: 5,
                },
            ])
            .await
            .unwrap_err();
        assert!(matches!(err, CreateError::InvalidInput(_)));
        assert_eq!(repo.list_page(100, 0).await.unwrap().len(), 1);

        let created = repo
            .create_many(vec![note("b", 6), note("c", 7)])
            .await
            .unwrap();
        assert_eq!(created.len(), 2);
        assert_eq!(repo.list_page(100, 0).await.unwrap().len(), 3);
    }

    #[tokio::test]
    async fn pagination_orders_and_clamps_limit() {
        let repo = repo().await;
        for i in 1..=5 {
            repo.create(note(&format!("n{i}"), i)).await.unwrap();
        }
        let page = repo.list_page(2, 1).await.unwrap();
        let titles: Vec<&str> = page.iter().map(|n| n.title.as_str()).collect();
        assert_eq!(titles, vec!["n2", "n3"]);
        assert_eq!(repo.list_page(0, 0).await.unwrap().len(), 1);
        assert_eq!(repo.list_page(1000, 0).await.unwrap().len(), 5);
        assert_eq!(repo.list_page(2, 5).await.unwrap().len(), 0);
    }

    #[tokio::test]
    async fn update_and_delete_report_affected_rows() {
        let repo = repo().await;
        let created = repo.create(note("draft", 1)).await.unwrap();
        assert!(!repo.update_body(999, "none").await.unwrap());
        assert!(repo.update_body(created.id, "  updated  ").await.unwrap());
        assert_eq!(repo.get(created.id).await.unwrap().unwrap().body, "updated");
        assert!(repo.delete(created.id).await.unwrap());
        assert!(!repo.delete(created.id).await.unwrap());
        assert_eq!(repo.get(created.id).await.unwrap(), None);
    }

    #[tokio::test]
    async fn rejects_invalid_titles() {
        let repo = repo().await;
        let blank = repo
            .create(NewNote {
                title: "   ".into(),
                body: String::new(),
                created_at: 1,
            })
            .await
            .unwrap_err();
        assert!(matches!(blank, CreateError::InvalidInput(_)));
        let long = repo
            .create(NewNote {
                title: "x".repeat(201),
                body: String::new(),
                created_at: 1,
            })
            .await
            .unwrap_err();
        assert!(matches!(long, CreateError::InvalidInput(_)));
    }
}


