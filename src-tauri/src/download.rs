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
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};

const PARALLEL: usize = 16;
const PARALLEL_LIMITED: usize = 3;
const RETRIES: usize = 3;

// ------------------------------------------------------------ speed limit
//
// Global token bucket shared by all downloads, so the launcher can stay below a
// user-chosen speed (e.g. while gaming, to keep ping low). 0 = unlimited.

static LIMIT_BPS: AtomicU64 = AtomicU64::new(0);

struct Bucket {
    last: Instant,
    tokens: f64,
}

static BUCKET: std::sync::LazyLock<tokio::sync::Mutex<Bucket>> =
    std::sync::LazyLock::new(|| tokio::sync::Mutex::new(Bucket { last: Instant::now(), tokens: 0.0 }));

/// Sets the global download limit in KB/s (0 = unlimited).
pub fn set_limit_kbps(kbps: u32) {
    LIMIT_BPS.store(kbps as u64 * 1024, Ordering::Relaxed);
}

fn limited() -> bool {
    LIMIT_BPS.load(Ordering::Relaxed) > 0
}

/// Waits until `n` bytes may be consumed under the current limit.
async fn throttle(n: usize) {
    let rate = LIMIT_BPS.load(Ordering::Relaxed) as f64;
    if rate <= 0.0 {
        return;
    }
    let wait = {
        let mut b = BUCKET.lock().await;
        let now = Instant::now();
        let elapsed = now.duration_since(b.last).as_secs_f64();
        b.last = now;
        // Allow at most a quarter second of burst.
        b.tokens = (b.tokens + elapsed * rate).min(rate * 0.25);
        b.tokens -= n as f64;
        if b.tokens < 0.0 { -b.tokens / rate } else { 0.0 }
    };
    if wait > 0.0 {
        tokio::time::sleep(Duration::from_secs_f64(wait)).await;
    }
}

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

/// Reads the body chunk by chunk so the speed limit applies while downloading.
async fn read_body(mut resp: reqwest::Response) -> Result<Vec<u8>, reqwest::Error> {
    let mut out = Vec::with_capacity(resp.content_length().unwrap_or(0) as usize);
    while let Some(chunk) = resp.chunk().await? {
        throttle(chunk.len()).await;
        out.extend_from_slice(&chunk);
    }
    Ok(out)
}

async fn fetch_one(http: &Client, job: &Job) -> AppResult<()> {
    let mut last_err = String::new();
    for _ in 0..RETRIES {
        match http.get(&job.url).send().await.and_then(|r| r.error_for_status()) {
            Ok(resp) => match read_body(resp).await {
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
        .buffer_unordered(if limited() { PARALLEL_LIMITED } else { PARALLEL })
        .collect()
        .await;

    results.into_iter().collect::<AppResult<Vec<_>>>()?;
    emit(app, stage, total, total);
    Ok(())
}
