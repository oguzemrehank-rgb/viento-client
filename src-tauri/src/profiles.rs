// Game profiles (instances). Stored in <data_dir>/profiles.json;
// each profile has its own folder <data_dir>/instances/<id> (mods, saves, config...).

use crate::error::{AppError, AppResult};
use rand::{distr::Alphanumeric, Rng};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Serialize, Deserialize, Clone)]
pub struct Profile {
    pub id: String,
    pub name: String,
    pub mc_version: String,
    /// "vanilla" | "fabric" | "quilt" | "neoforge" | "forge"
    pub loader: String,
    pub loader_version: Option<String>,
    /// Per-profile RAM override (MB). None = global setting.
    pub ram_mb: Option<u32>,
    pub color: String,
    pub created_at: u64,
    pub last_played: Option<u64>,
}

/// Input from the UI when creating or editing.
#[derive(Deserialize)]
pub struct ProfileInput {
    pub name: String,
    pub mc_version: String,
    pub loader: String,
    pub loader_version: Option<String>,
    pub ram_mb: Option<u32>,
    pub color: String,
}

#[derive(Serialize)]
pub struct ProfileView {
    #[serde(flatten)]
    pub profile: Profile,
    pub mod_count: usize,
    pub dir: String,
}

pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

pub fn new_id() -> String {
    rand::rng().sample_iter(&Alphanumeric).take(10).map(char::from).collect::<String>().to_lowercase()
}

pub struct ProfileStore {
    pub path: PathBuf,
    pub instances: PathBuf,
    pub list: Vec<Profile>,
}

impl ProfileStore {
    pub fn open(data_dir: &Path) -> ProfileStore {
        let path = data_dir.join("profiles.json");
        let list = std::fs::read_to_string(&path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        ProfileStore { path, instances: data_dir.join("instances"), list }
    }

    pub fn save(&self) -> AppResult<()> {
        if let Some(d) = self.path.parent() {
            std::fs::create_dir_all(d).map_err(|e| AppError::Storage(e.to_string()))?;
        }
        let tmp = self.path.with_extension("json.tmp");
        let data = serde_json::to_string_pretty(&self.list).map_err(|e| AppError::Storage(e.to_string()))?;
        std::fs::write(&tmp, data).map_err(|e| AppError::Storage(e.to_string()))?;
        std::fs::rename(&tmp, &self.path).map_err(|e| AppError::Storage(e.to_string()))
    }

    pub fn dir(&self, id: &str) -> PathBuf {
        self.instances.join(id)
    }

    pub fn get(&self, id: &str) -> AppResult<&Profile> {
        self.list.iter().find(|p| p.id == id).ok_or_else(|| AppError::Other(format!("profile {id} not found")))
    }

    pub fn views(&self) -> Vec<ProfileView> {
        let mut v: Vec<ProfileView> = self
            .list
            .iter()
            .map(|p| {
                let dir = self.dir(&p.id);
                let mod_count = std::fs::read_dir(dir.join("mods"))
                    .map(|rd| {
                        rd.filter_map(Result::ok)
                            .filter(|e| e.file_name().to_string_lossy().to_lowercase().ends_with(".jar"))
                            .count()
                    })
                    .unwrap_or(0);
                ProfileView { profile: p.clone(), mod_count, dir: dir.to_string_lossy().into_owned() }
            })
            .collect();
        // Most recently played first, then newest.
        v.sort_by(|a, b| {
            b.profile
                .last_played
                .unwrap_or(0)
                .cmp(&a.profile.last_played.unwrap_or(0))
                .then(b.profile.created_at.cmp(&a.profile.created_at))
        });
        v
    }

    pub fn create(&mut self, input: ProfileInput) -> AppResult<Profile> {
        validate(&input)?;
        let p = Profile {
            id: new_id(),
            name: input.name.trim().to_string(),
            mc_version: input.mc_version,
            loader: input.loader,
            loader_version: input.loader_version,
            ram_mb: input.ram_mb,
            color: input.color,
            created_at: now(),
            last_played: None,
        };
        std::fs::create_dir_all(self.dir(&p.id).join("mods")).map_err(|e| AppError::Storage(e.to_string()))?;
        self.list.push(p.clone());
        self.save()?;
        Ok(p)
    }

    pub fn update(&mut self, id: &str, input: ProfileInput) -> AppResult<Profile> {
        validate(&input)?;
        let p = self.list.iter_mut().find(|p| p.id == id).ok_or_else(|| AppError::Other("profile not found".into()))?;
        p.name = input.name.trim().to_string();
        p.mc_version = input.mc_version;
        p.loader = input.loader;
        p.loader_version = input.loader_version;
        p.ram_mb = input.ram_mb;
        p.color = input.color;
        let out = p.clone();
        self.save()?;
        Ok(out)
    }

    pub fn delete(&mut self, id: &str, delete_files: bool) -> AppResult<()> {
        self.list.retain(|p| p.id != id);
        self.save()?;
        if delete_files {
            let dir = self.dir(id);
            if dir.exists() {
                std::fs::remove_dir_all(&dir).map_err(|e| AppError::Storage(e.to_string()))?;
            }
        }
        Ok(())
    }

    /// Copies the profile entry and its whole folder (mods, configs, saves...).
    pub fn duplicate(&mut self, id: &str, new_name: &str) -> AppResult<Profile> {
        let src = self.get(id)?.clone();
        let mut p = src.clone();
        p.id = new_id();
        p.name = new_name.to_string();
        p.created_at = now();
        p.last_played = None;
        copy_dir(&self.dir(&src.id), &self.dir(&p.id))?;
        self.list.push(p.clone());
        self.save()?;
        Ok(p)
    }

    pub fn set_loader_version(&mut self, id: &str, v: &str) -> AppResult<()> {
        if let Some(p) = self.list.iter_mut().find(|p| p.id == id) {
            p.loader_version = Some(v.to_string());
        }
        self.save()
    }

    pub fn touch_played(&mut self, id: &str) -> AppResult<()> {
        if let Some(p) = self.list.iter_mut().find(|p| p.id == id) {
            p.last_played = Some(now());
        }
        self.save()
    }
}

fn validate(i: &ProfileInput) -> AppResult<()> {
    if i.name.trim().is_empty() || i.name.len() > 64 {
        return Err(AppError::Other("invalid profile name".into()));
    }
    if !["vanilla", "fabric", "quilt", "neoforge", "forge"].contains(&i.loader.as_str()) {
        return Err(AppError::Other("invalid loader".into()));
    }
    if i.mc_version.trim().is_empty() {
        return Err(AppError::Other("missing game version".into()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(name: &str) -> ProfileInput {
        ProfileInput {
            name: name.into(),
            mc_version: "1.21.4".into(),
            loader: "vanilla".into(),
            loader_version: None,
            ram_mb: None,
            color: "#3ec5e8".into(),
        }
    }

    #[test]
    fn create_duplicate_delete_roundtrip() {
        let root = std::env::temp_dir().join(format!("viento-test-{}", new_id()));
        let mut s = ProfileStore::open(&root);
        let a = s.create(input("Test A")).unwrap();
        std::fs::write(s.dir(&a.id).join("mods").join("x.jar"), b"jar").unwrap();

        let b = s.duplicate(&a.id, "Test B").unwrap();
        assert!(s.dir(&b.id).join("mods").join("x.jar").exists(), "duplicate copies files");

        let reopened = ProfileStore::open(&root);
        assert_eq!(reopened.list.len(), 2, "saved to disk");
        let views = reopened.views();
        assert_eq!(views.iter().find(|v| v.profile.id == a.id).unwrap().mod_count, 1);

        s.delete(&a.id, true).unwrap();
        assert!(!s.dir(&a.id).exists(), "folder removed");
        assert_eq!(ProfileStore::open(&root).list.len(), 1);

        assert!(s.create(input("  ")).is_err(), "empty name rejected");
        let _ = std::fs::remove_dir_all(&root);
    }
}

fn copy_dir(from: &Path, to: &Path) -> AppResult<()> {
    std::fs::create_dir_all(to).map_err(|e| AppError::Storage(e.to_string()))?;
    if !from.exists() {
        return Ok(());
    }
    for entry in std::fs::read_dir(from).map_err(|e| AppError::Storage(e.to_string()))? {
        let entry = entry.map_err(|e| AppError::Storage(e.to_string()))?;
        let target = to.join(entry.file_name());
        if entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
            copy_dir(&entry.path(), &target)?;
        } else {
            std::fs::copy(entry.path(), &target).map_err(|e| AppError::Storage(e.to_string()))?;
        }
    }
    Ok(())
}
