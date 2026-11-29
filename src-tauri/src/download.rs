// Parallel downloader: skips files that already exist with the right SHA1,
// verifies every download, retries, and reports progress to the UI.

use crate::error::{AppError, AppResult};
use futures::{stream, StreamExt};
use reqwest::Client;
use serde::Serialize;
use sha1::{Digest, Sha1};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use tauri::{AppHandle, Emitter};

const PARALLEL: usize = 16;
const RETRIES: usize = 3;

#[derive(Clone)]
pub struct Job {
    pub url: String,
    pub path: PathBuf,
    pub sha1: Option<String>,
    pub size: Option<u64>,
}

#[derive(Serialize, Clone)]
pub struct Progress {
    pub stage: String,
    pub done: u64,
    pub total: u64,
}

pub fn emit(app: &AppHandle, stage: &str, done: u64, total: u64) {
    let _ = app.emit("install-progress", Progress { stage: stage.into(), done, total });
}

pub fn sha1_hex(data: &[u8]) -> String {
    let mut h = Sha1::new();
    h.update(data);
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// True if the file exists and matches the expected size/hash.
fn is_valid(path: &Path, sha1: &Option<String>, size: Option<u64>) -> bool {
    let Ok(meta) = std::fs::metadata(path) else { return false };
    if let Some(sz) = size {
        if meta.len() != sz {
            return false;
        }
    }
    match sha1 {
        Some(expected) => std::fs::read(path).map(|d| &sha1_hex(&d) == expected).unwrap_or(false),
        None => true,
    }
}

async fn fetch_one(http: &Client, job: &Job) -> AppResult<()> {
    let mut last_err = String::new();
    for _ in 0..RETRIES {
        match http.get(&job.url).send().await.and_then(|r| r.error_for_status()) {
            Ok(resp) => match resp.bytes().await {
                Ok(bytes) => {
                    if let Some(expected) = &job.sha1 {
                        let got = sha1_hex(&bytes);
                        if &got != expected {
                            last_err = format!("sha1 mismatch for {}", job.url);
                            continue;
                        }
                    }
                    if let Some(dir) = job.path.parent() {
                        tokio::fs::create_dir_all(dir).await.map_err(|e| AppError::Storage(e.to_string()))?;
                    }
                    let tmp = job.path.with_extension("part");
                    tokio::fs::write(&tmp, &bytes).await.map_err(|e| AppError::Storage(e.to_string()))?;
                    tokio::fs::rename(&tmp, &job.path).await.map_err(|e| AppError::Storage(e.to_string()))?;
                    return Ok(());
                }
                Err(e) => last_err = e.to_string(),
            },
            Err(e) => last_err = e.to_string(),
        }
    }
    Err(AppError::Network(format!("{last_err} ({})", job.url)))
}

/// Downloads all jobs that are missing or corrupt. `stage` is shown in the UI.
pub async fn run(app: &AppHandle, http: &Client, stage: &str, jobs: Vec<Job>) -> AppResult<()> {
    let total = jobs.len() as u64;
    emit(app, stage, 0, total);

    // Check existing files off the async threads (hashing thousands of assets).
    let pending: Vec<Job> = tokio::task::spawn_blocking(move || {
        jobs.into_iter().filter(|j| !is_valid(&j.path, &j.sha1, j.size)).collect()
    })
    .await
    .map_err(|e| AppError::Other(e.to_string()))?;

    let done = Arc::new(AtomicU64::new(total - pending.len() as u64));
    emit(app, stage, done.load(Ordering::Relaxed), total);

    let results: Vec<AppResult<()>> = stream::iter(pending)
        .map(|job| {
            let done = done.clone();
            async move {
                let r = fetch_one(http, &job).await;
                let n = done.fetch_add(1, Ordering::Relaxed) + 1;
                if n % 20 == 0 || n == total {
                    emit(app, stage, n, total);
                }
                r
            }
        })
        .buffer_unordered(PARALLEL)
        .collect()
        .await;

    results.into_iter().collect::<AppResult<Vec<_>>>()?;
    emit(app, stage, total, total);
    Ok(())
}
