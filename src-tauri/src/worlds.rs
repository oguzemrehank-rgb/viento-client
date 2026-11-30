// World safety helpers: backups before changing a world, and datapack validation.

use crate::error::{AppError, AppResult};
use std::io::Write;
use std::path::{Path, PathBuf};

/// Zips a whole world folder into <profile>/backups/<world>-<unix time>.zip.
/// session.lock is skipped (it is locked while the game runs).
pub fn backup_world(profile_dir: &Path, world: &str) -> AppResult<PathBuf> {
    let src = profile_dir.join("saves").join(world);
    let dir = profile_dir.join("backups");
    std::fs::create_dir_all(&dir).map_err(|e| AppError::Storage(e.to_string()))?;
    let dest = dir.join(format!("{world}-{}.zip", crate::profiles::now()));
    let file = std::fs::File::create(&dest).map_err(|e| AppError::Storage(e.to_string()))?;
    let mut zw = zip::ZipWriter::new(file);
    let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);

    fn walk(base: &Path, dir: &Path, zw: &mut zip::ZipWriter<std::fs::File>, opts: zip::write::SimpleFileOptions) -> AppResult<()> {
        for e in std::fs::read_dir(dir).map_err(|e| AppError::Storage(e.to_string()))?.filter_map(Result::ok) {
            let p = e.path();
            if p.is_dir() {
                walk(base, &p, zw, opts)?;
            } else if e.file_name() != "session.lock" {
                let rel = p.strip_prefix(base).unwrap().to_string_lossy().replace('\\', "/");
                zw.start_file(rel, opts).map_err(|e| AppError::Storage(e.to_string()))?;
                let data = std::fs::read(&p).map_err(|e| AppError::Storage(e.to_string()))?;
                zw.write_all(&data).map_err(|e| AppError::Storage(e.to_string()))?;
            }
        }
        Ok(())
    }
    walk(&src, &src, &mut zw, opts)?;
    zw.finish().map_err(|e| AppError::Storage(e.to_string()))?;
    Ok(dest)
}

/// Backs up every world whose newest backup is older than `max_age` seconds (or missing).
/// Used before risky changes (experimental loader bridges). Returns the worlds backed up.
pub fn backup_stale(profile_dir: &Path, max_age: u64) -> AppResult<Vec<String>> {
    let Ok(rd) = std::fs::read_dir(profile_dir.join("saves")) else { return Ok(vec![]) };
    let now = crate::profiles::now();
    let backups: Vec<String> = std::fs::read_dir(profile_dir.join("backups"))
        .map(|r| r.filter_map(Result::ok).map(|e| e.file_name().to_string_lossy().into_owned()).collect())
        .unwrap_or_default();
    let mut done = vec![];
    for e in rd.filter_map(Result::ok).filter(|e| e.path().is_dir()) {
        let world = e.file_name().to_string_lossy().into_owned();
        let newest = backups
            .iter()
            .filter_map(|b| b.strip_prefix(&format!("{world}-"))?.strip_suffix(".zip")?.parse::<u64>().ok())
            .max()
            .unwrap_or(0);
        if now.saturating_sub(newest) > max_age {
            backup_world(profile_dir, &world)?;
            done.push(world);
        }
    }
    Ok(done)
}

/// A datapack zip must contain pack.mcmeta at its root.
pub fn is_valid_datapack(zip_path: &Path) -> bool {
    std::fs::File::open(zip_path)
        .ok()
        .and_then(|f| zip::ZipArchive::new(f).ok())
        .map(|mut z| z.by_name("pack.mcmeta").is_ok())
        .unwrap_or(false)
}

/// Removes any downloaded files that are not valid datapacks. Returns the rejected names.
pub fn reject_invalid_datapacks(world_dir: &Path, names: &[String]) -> Vec<String> {
    let mut bad = vec![];
    for n in names {
        let p = world_dir.join("datapacks").join(n);
        if p.exists() && !is_valid_datapack(&p) {
            let _ = std::fs::remove_file(&p);
            bad.push(n.clone());
        }
    }
    bad
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backup_and_validate() {
        let root = std::env::temp_dir().join(format!("viento-world-{}", crate::profiles::new_id()));
        let world = root.join("saves").join("W");
        std::fs::create_dir_all(world.join("datapacks")).unwrap();
        std::fs::write(world.join("level.dat"), b"x").unwrap();
        std::fs::write(world.join("session.lock"), b"lock").unwrap();

        let b = backup_world(&root, "W").unwrap();
        let mut z = zip::ZipArchive::new(std::fs::File::open(&b).unwrap()).unwrap();
        assert!(z.by_name("level.dat").is_ok());
        assert!(z.by_name("session.lock").is_err());

        // valid pack
        let good = world.join("datapacks").join("good.zip");
        let mut zw = zip::ZipWriter::new(std::fs::File::create(&good).unwrap());
        zw.start_file("pack.mcmeta", zip::write::SimpleFileOptions::default()).unwrap();
        zw.write_all(b"{}").unwrap();
        zw.finish().unwrap();
        // invalid "pack" (e.g. a mod jar renamed)
        let bad = world.join("datapacks").join("bad.zip");
        let mut zw = zip::ZipWriter::new(std::fs::File::create(&bad).unwrap());
        zw.start_file("fabric.mod.json", zip::write::SimpleFileOptions::default()).unwrap();
        zw.finish().unwrap();

        let rejected = reject_invalid_datapacks(&world, &["good.zip".into(), "bad.zip".into()]);
        assert_eq!(rejected, vec!["bad.zip".to_string()]);
        assert!(good.exists() && !bad.exists());
        let _ = std::fs::remove_dir_all(&root);
    }
}
