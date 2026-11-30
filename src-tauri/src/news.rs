// Launcher news, read from the repository (no server needed). Newest first, max 10.

use crate::error::AppResult;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

const NEWS_URL: &str = "https://raw.githubusercontent.com/oguzemrehank-rgb/viento-client/main/news/news.json";

#[derive(Serialize, Deserialize, Clone)]
pub struct NewsItem {
    pub id: String,
    pub date: String,
    pub title: HashMap<String, String>,
    pub body: HashMap<String, String>,
    #[serde(default)]
    pub url: Option<String>,
}

pub async fn fetch(http: &Client) -> AppResult<Vec<NewsItem>> {
    let mut items: Vec<NewsItem> = http.get(NEWS_URL).send().await?.error_for_status()?.json().await?;
    items.sort_by(|a, b| b.date.cmp(&a.date));
    items.truncate(10);
    // Only https links are opened from the launcher.
    for i in &mut items {
        if i.url.as_deref().map(|u| !u.starts_with("https://")).unwrap_or(false) {
            i.url = None;
        }
    }
    Ok(items)
}
