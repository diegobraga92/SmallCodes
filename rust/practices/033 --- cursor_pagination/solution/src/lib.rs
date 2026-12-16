//! Deterministic keyset/cursor pagination over an in-memory collection.

use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub id: u64,
    pub score: i64,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PageParams {
    pub limit: usize,
    pub cursor: Option<String>,
    pub min_score: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page<T> {
    pub items: Vec<T>,
    pub next_cursor: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PageError {
    InvalidLimit(usize),
    InvalidCursor(String),
}

impl fmt::Display for PageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PageError::InvalidLimit(limit) => {
                write!(f, "limit must be between 1 and 100, got {limit}")
            }
            PageError::InvalidCursor(cursor) => write!(f, "invalid cursor: {cursor}"),
        }
    }
}

impl std::error::Error for PageError {}

pub fn encode_cursor(score: i64, id: u64) -> String {
    format!("{score}:{id}")
}

pub fn decode_cursor(cursor: &str) -> Result<(i64, u64), PageError> {
    let invalid = || PageError::InvalidCursor(cursor.to_string());
    let (score, id) = cursor.split_once(':').ok_or_else(invalid)?;
    let score = score.parse::<i64>().map_err(|_| invalid())?;
    let id = id.parse::<u64>().map_err(|_| invalid())?;
    Ok((score, id))
}

pub fn paginate(items: &[Item], params: &PageParams) -> Result<Page<Item>, PageError> {
    if params.limit == 0 || params.limit > 100 {
        return Err(PageError::InvalidLimit(params.limit));
    }
    let cursor = match &params.cursor {
        Some(raw) => Some(decode_cursor(raw)?),
        None => None,
    };
    let mut matching: Vec<&Item> = items
        .iter()
        .filter(|item| {
            if let Some(min_score) = params.min_score {
                if item.score < min_score {
                    return false;
                }
            }
            match cursor {
                Some((score, id)) => {
                    item.score < score || (item.score == score && item.id > id)
                }
                None => true,
            }
        })
        .collect();
    matching.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.id.cmp(&b.id)));
    let has_more = matching.len() > params.limit;
    let page_items: Vec<Item> = matching
        .into_iter()
        .take(params.limit)
        .cloned()
        .collect();
    let next_cursor = if has_more {
        page_items
            .last()
            .map(|last| encode_cursor(last.score, last.id))
    } else {
        None
    };
    Ok(Page {
        items: page_items,
        next_cursor,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: u64, score: i64) -> Item {
        Item {
            id,
            score,
            name: format!("item-{id}"),
        }
    }

    fn sample() -> Vec<Item> {
        vec![
            item(1, 30),
            item(2, 10),
            item(3, 30),
            item(4, 20),
            item(5, 10),
            item(6, 30),
            item(7, 20),
        ]
    }

    fn ids(page: &Page<Item>) -> Vec<u64> {
        page.items.iter().map(|item| item.id).collect()
    }

    #[test]
    fn sorts_by_score_desc_then_id_asc() {
        let page = paginate(
            &sample(),
            &PageParams {
                limit: 10,
                cursor: None,
                min_score: None,
            },
        )
        .unwrap();
        assert_eq!(ids(&page), vec![1, 3, 6, 4, 7, 2, 5]);
        assert_eq!(page.next_cursor, None);
    }

    #[test]
    fn paginates_without_gaps_or_duplicates() {
        let items = sample();
        let mut cursor = None;
        let mut seen = Vec::new();
        let mut page_sizes = Vec::new();
        loop {
            let page = paginate(
                &items,
                &PageParams {
                    limit: 3,
                    cursor: cursor.clone(),
                    min_score: None,
                },
            )
            .unwrap();
            page_sizes.push(page.items.len());
            seen.extend(page.items.iter().map(|item| item.id));
            cursor = page.next_cursor;
            if cursor.is_none() {
                break;
            }
        }
        assert_eq!(page_sizes, vec![3, 3, 1]);
        assert_eq!(seen, vec![1, 3, 6, 4, 7, 2, 5]);
    }

    #[test]
    fn cursor_uses_keyset_comparison_even_if_item_removed() {
        let items: Vec<Item> = sample().into_iter().filter(|item| item.id != 3).collect();
        let page = paginate(
            &items,
            &PageParams {
                limit: 10,
                cursor: Some(encode_cursor(30, 3)),
                min_score: None,
            },
        )
        .unwrap();
        assert_eq!(ids(&page), vec![6, 4, 7, 2, 5]);
    }

    #[test]
    fn filters_by_min_score_before_paging() {
        let items = sample();
        let page = paginate(
            &items,
            &PageParams {
                limit: 2,
                cursor: None,
                min_score: Some(20),
            },
        )
        .unwrap();
        assert_eq!(ids(&page), vec![1, 3]);
        assert_eq!(page.next_cursor.as_deref(), Some("30:3"));

        let next = paginate(
            &items,
            &PageParams {
                limit: 2,
                cursor: page.next_cursor,
                min_score: Some(20),
            },
        )
        .unwrap();
        assert_eq!(ids(&next), vec![6, 4]);

        let all = paginate(
            &items,
            &PageParams {
                limit: 10,
                cursor: None,
                min_score: Some(20),
            },
        )
        .unwrap();
        assert_eq!(ids(&all), vec![1, 3, 6, 4, 7]);
    }

    #[test]
    fn validates_limit_and_cursors() {
        let params = |limit, cursor| PageParams {
            limit,
            cursor,
            min_score: None,
        };
        assert_eq!(
            paginate(&sample(), &params(0, None)),
            Err(PageError::InvalidLimit(0))
        );
        assert_eq!(
            paginate(&sample(), &params(101, None)),
            Err(PageError::InvalidLimit(101))
        );
        assert_eq!(
            paginate(&sample(), &params(10, Some("bad".into()))),
            Err(PageError::InvalidCursor("bad".into()))
        );
        assert_eq!(
            paginate(&sample(), &params(10, Some("1:2:3".into()))),
            Err(PageError::InvalidCursor("1:2:3".into()))
        );
        assert_eq!(decode_cursor(&encode_cursor(-5, 9)).unwrap(), (-5, 9));
    }

    #[test]
    fn empty_input_returns_empty_page() {
        let page = paginate(
            &[],
            &PageParams {
                limit: 10,
                cursor: None,
                min_score: None,
            },
        )
        .unwrap();
        assert!(page.items.is_empty());
        assert_eq!(page.next_cursor, None);
    }
}

