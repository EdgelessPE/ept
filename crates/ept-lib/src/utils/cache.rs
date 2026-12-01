use anyhow::{anyhow, Result};
use humantime::parse_duration;
use std::{
    fs::{copy, create_dir_all, read_dir},
    time::SystemTime,
};

use crate::types::context::RuntimeContext;
use crate::{
    p2s,
    types::context::CacheCtx,
    utils::{fs::try_recycle, get_path_cache},
};

pub fn spawn_cache(cx: CacheCtx) -> Result<()> {
    log!("Debug:Spawning cache with cx: {cx:?}");
    let CacheCtx(enabled_cache, at, cached) = cx;
    if enabled_cache {
        if let Some((cache_path, cache_key)) = cached {
            if !cache_path.exists() {
                create_dir_all(&cache_path).map_err(|e| {
                    anyhow!(
                        "Error:Failed to create cache directory at '{}' : {e}",
                        p2s!(cache_path)
                    )
                })?;
            }
            let target = cache_path.join(cache_key);
            copy(&at, &target).map_err(|e| {
                anyhow!(
                    "Error:Failed to store cache file from '{}' to '{}' : {e}",
                    p2s!(at),
                    p2s!(target)
                )
            })?;
            log!("Info:Cache stored at '{}'", p2s!(target))
        }
    } else {
        log!("Debug:Cache disabled, skip spawning cache");
    }
    Ok(())
}

pub fn restore_cache(cx: CacheCtx, source: &str) -> Result<bool> {
    log!("Debug:Restoring cache with cx: {cx:?}");
    let CacheCtx(enabled_cache, to, cached) = cx;
    if enabled_cache {
        if let Some((cache_path, cache_key)) = cached.clone() {
            let cache_file_path = cache_path.join(&cache_key);
            if cache_file_path.exists() {
                copy(&cache_file_path, &to).map_err(|e: std::io::Error| {
                    anyhow!(
                        "Error:Failed to restore cache from '{}' to '{}' : {e}",
                        p2s!(cache_file_path),
                        p2s!(to)
                    )
                })?;
                log!(
                    "Info:Restored cache form '{}' to '{}'",
                    p2s!(cache_file_path),
                    p2s!(to)
                );
                return Ok(true);
            } else {
                log!(
                    "Debug:Cache not found for '{source}' at '{}'",
                    p2s!(cache_file_path)
                );
            }
        }
    } else {
        log!("Debug:Cache disabled, skip restoring cache");
    }

    Ok(false)
}

pub fn clean_cache(ctx: &RuntimeContext) -> Result<()> {
    let duration_cfg = parse_duration(&ctx.cfg.local.cache_valid_duration).map_err(|e| anyhow!("Error:Failed to parse config field 'local.cache_valid_duration' as valid time span : '{e}', e.g. '5d' '14m54s'"))?;
    let now = SystemTime::now();
    log!(
        "Debug:Cache valid duration : '{i}'",
        i = &ctx.cfg.local.cache_valid_duration
    );

    let cache_dir = get_path_cache(ctx)?;
    let mut cache_files = Vec::new();
    for entry in read_dir(cache_dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_file() {
            let metadata = entry.metadata()?;
            let modified = metadata.modified()?;
            if now.duration_since(modified).unwrap() > duration_cfg {
                cache_files.push(path);
            }
        }
    }

    log!(
        "Debug:Found {} cache files to clean : {cache_files:?}",
        cache_files.len()
    );

    for file in cache_files {
        if let Err(e) = try_recycle(file.clone()) {
            log!(
                "Warning:Failed to clean cache file '{}' : {}",
                p2s!(file),
                e
            );
        }
    }

    Ok(())
}

#[test]
fn test_spawn_cache_disabled() {
    let cx = CacheCtx(false, std::path::PathBuf::from("source"), None);
    let result = spawn_cache(cx);
    assert!(result.is_ok());
}

#[test]
fn test_restore_cache_disabled() {
    let cx = CacheCtx(false, std::path::PathBuf::from("to"), None);
    let result = restore_cache(cx, "source");
    assert!(result.is_ok());
    assert!(!result.unwrap());
}

#[test]
fn test_restore_cache_not_found() {
    let temp_dir = std::env::temp_dir();
    let cache_path = temp_dir.join("test_cache_nonexistent");
    let cx = CacheCtx(
        true,
        std::path::PathBuf::from("to"),
        Some((cache_path, "nonexistent_key".to_string())),
    );
    let result = restore_cache(cx, "nonexistent");
    assert!(result.is_ok());
    assert!(!result.unwrap());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::utils::{random::random_short_string, test::_default_test_cfg};
    use std::{
        fs::{self, File, FileTimes},
        path::PathBuf,
        time::Duration,
    };

    struct TestDir(PathBuf);

    impl TestDir {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!("ept-cache-{}", random_short_string()));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn test_cache_round_trip_and_copy_errors() {
        let root = TestDir::new();
        let cache_dir = root.0.join("cache");
        let key = "package.nep".to_string();
        let cache_entry = Some((cache_dir.clone(), key.clone()));
        let source = root.0.join("source.nep");
        let restored = root.0.join("restored.nep");
        let bytes = b"cached package contents";

        let err = spawn_cache(CacheCtx(true, source.clone(), cache_entry.clone())).unwrap_err();
        assert!(err.to_string().contains("Failed to store cache file"));
        assert!(!cache_dir.join(&key).exists());

        fs::write(&source, bytes).unwrap();
        spawn_cache(CacheCtx(true, source.clone(), cache_entry.clone())).unwrap();
        assert_eq!(fs::read(cache_dir.join(&key)).unwrap(), bytes);
        fs::remove_file(&source).unwrap();

        let missing_parent = root.0.join("missing").join("restored.nep");
        let err =
            restore_cache(CacheCtx(true, missing_parent, cache_entry.clone()), &key).unwrap_err();
        assert!(err.to_string().contains("Failed to restore cache"));

        assert!(restore_cache(CacheCtx(true, restored.clone(), cache_entry), &key).unwrap());
        assert_eq!(fs::read(&restored).unwrap(), bytes);
    }

    #[test]
    fn test_clean_cache_keeps_recent_files_and_directories() {
        let root = TestDir::new();
        let mut ctx = _default_test_cfg();
        ctx.cfg.local.base = p2s!(&root.0);
        ctx.cfg.local.cache_valid_duration = "1d".to_string();

        let cache = get_path_cache(&ctx).unwrap();
        let expired = cache.join("expired.nep");
        let recent = cache.join("recent.nep");
        let nested = cache.join("nested");
        let old_time = SystemTime::now() - Duration::from_secs(2 * 24 * 60 * 60);
        File::create(&expired)
            .unwrap()
            .set_times(FileTimes::new().set_modified(old_time))
            .unwrap();
        fs::write(&recent, b"still valid").unwrap();
        fs::create_dir(&nested).unwrap();
        fs::write(nested.join("keep"), b"not a cache entry").unwrap();

        clean_cache(&ctx).unwrap();
        assert!(!expired.exists());
        assert_eq!(fs::read(recent).unwrap(), b"still valid");
        assert_eq!(fs::read(nested.join("keep")).unwrap(), b"not a cache entry");

        ctx.cfg.local.cache_valid_duration = "not a duration".to_string();
        let err = clean_cache(&ctx).unwrap_err();
        assert!(err.to_string().contains("local.cache_valid_duration"));
    }
}
