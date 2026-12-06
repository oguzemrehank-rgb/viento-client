// Viento account: an optional local profile (email required, phone optional) for Viento's own
// features. It is NOT a game login: playing still needs a Microsoft account that owns the game.
// Stored only on this PC (<app data>/viento-account.json); nothing is sent anywhere yet.

use crate::error::{AppError, AppResult};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Serialize, Deserialize, Clone)]
pub struct VientoAccount {
    pub name: String,
    pub email: String,
    pub phone: Option<String>,
    pub created: u64,
}

fn file(app_data: &Path) -> std::path::PathBuf {
    app_data.join("viento-account.json")
}

pub fn load(app_data: &Path) -> Option<VientoAccount> {
    std::fs::read_to_string(file(app_data)).ok().and_then(|s| serde_json::from_str(&s).ok())
}

/// "+90 555 123 45 67" -> "+905551234567"; 7..15 digits.
fn clean_phone(p: &str) -> AppResult<Option<String>> {
    let t: String = p.chars().filter(|c| !matches!(c, ' ' | '-' | '(' | ')' | '.')).collect();
    if t.is_empty() {
        return Ok(None);
    }
    let digits = t.strip_prefix('+').unwrap_or(&t);
    if !digits.chars().all(|c| c.is_ascii_digit()) || !(7..=15).contains(&digits.len()) {
        return Err(AppError::Other("bad_phone".into()));
    }
    Ok(Some(t))
}

pub fn save(app_data: &Path, name: &str, email: &str, phone: &str) -> AppResult<VientoAccount> {
    let email = email.trim().to_lowercase();
    let re = Regex::new(r"^[^@\s]+@[^@\s]+\.[a-z]{2,}$").unwrap();
    if !re.is_match(&email) {
        return Err(AppError::Other("bad_email".into()));
    }
    let name = name.trim();
    if name.chars().count() < 2 || name.chars().count() > 24 {
        return Err(AppError::Other("bad_name".into()));
    }
    let created = load(app_data).map(|a| a.created).unwrap_or_else(|| {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0)
    });
    let a = VientoAccount { name: name.to_string(), email, phone: clean_phone(phone)?, created };
    std::fs::create_dir_all(app_data).map_err(|e| AppError::Storage(e.to_string()))?;
    let s = serde_json::to_string_pretty(&a).map_err(|e| AppError::Other(e.to_string()))?;
    std::fs::write(file(app_data), s).map_err(|e| AppError::Storage(e.to_string()))?;
    Ok(a)
}

pub fn delete(app_data: &Path) {
    let _ = std::fs::remove_file(file(app_data));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_and_saves() {
        let dir = std::env::temp_dir().join(format!("viento-vacc-{}", std::process::id()));
        assert!(save(&dir, "Ali", "not-an-email", "").is_err());
        assert!(save(&dir, "Ali", "a@b.com", "12ab").is_err());
        let a = save(&dir, " Ali ", "Ali@Mail.COM", "+90 555 123 45 67").unwrap();
        assert_eq!(a.email, "ali@mail.com");
        assert_eq!(a.phone.as_deref(), Some("+905551234567"));
        assert_eq!(load(&dir).unwrap().name, "Ali");
        let b = save(&dir, "Ali", "ali@mail.com", "").unwrap();
        assert!(b.phone.is_none());
        delete(&dir);
        assert!(load(&dir).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
