use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

pub fn cache_root() -> PathBuf {
    dirs::cache_dir()
        .unwrap_or_else(|| PathBuf::from("/tmp"))
        .join("akspraypaint")
}

pub fn cache_dir_for_hash(theme_hash: &str) -> PathBuf {
    cache_root().join(theme_hash)
}

/// Identity of the source image itself: a short SHA-256 of its
/// bytes. The render cache used to key on the theme hash plus
/// the source's file name only, so replacing a wallpaper file
/// in place (same theme, same name — e.g. a new master dropped
/// over the old one) silently served the OLD image's render,
/// and two different images sharing a basename collided the
/// same way. Folding the content fingerprint into the cached
/// file name makes the key name the image, not just its path.
fn source_fingerprint(wallpaper_path: &Path) -> Option<String> {
    let data = std::fs::read(wallpaper_path).ok()?;
    let mut hasher = Sha256::new();
    hasher.update(&data);
    Some(hex::encode(&hasher.finalize()[..4]))
}

pub fn cached_path(theme_hash: &str, wallpaper_path: &Path) -> PathBuf {
    let name = wallpaper_path
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy();
    let ext = wallpaper_path
        .extension()
        .unwrap_or_default()
        .to_string_lossy();
    let name = match source_fingerprint(wallpaper_path) {
        Some(fp) => format!("{}-{}", name, fp),
        None => name.into_owned(),
    };
    cache_dir_for_hash(theme_hash).join(format!("{}.{}", name, ext))
}

pub fn find_cached(theme_hash: &str, wallpaper_path: &Path) -> Option<PathBuf> {
    let path = cached_path(theme_hash, wallpaper_path);
    if path.exists() {
        Some(path)
    } else {
        None
    }
}

pub fn save_to_cache(
    data: &[u8],
    theme_hash: &str,
    wallpaper_path: &Path,
) -> Result<PathBuf, String> {
    let dir = cache_dir_for_hash(theme_hash);
    std::fs::create_dir_all(&dir).map_err(|e| format!("failed to create cache dir: {}", e))?;
    let dest = cached_path(theme_hash, wallpaper_path);
    std::fs::write(&dest, data).map_err(|e| format!("failed to write cache: {}", e))?;
    Ok(dest)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_source(tag: &str, bytes: &[u8]) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("aksp-cache-test-{}-{}", std::process::id(), tag));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("wallpaper.png");
        std::fs::write(&path, bytes).unwrap();
        path
    }

    #[test]
    fn replaced_in_place_source_gets_a_new_cache_path() {
        // The defect: same path, same theme, new image bytes —
        // the cache must not serve the previous image's render.
        let path = temp_source("swap", b"old image bytes");
        let before = cached_path("themehash", &path);
        std::fs::write(&path, b"new image bytes, different content").unwrap();
        let after = cached_path("themehash", &path);
        assert_ne!(before, after);
    }

    #[test]
    fn unchanged_source_keeps_its_cache_path() {
        let path = temp_source("stable", b"same bytes");
        assert_eq!(
            cached_path("themehash", &path),
            cached_path("themehash", &path)
        );
    }

    #[test]
    fn same_basename_different_content_does_not_collide() {
        let a = temp_source("a", b"image A");
        let b = temp_source("b", b"image B");
        assert_ne!(cached_path("themehash", &a), cached_path("themehash", &b));
    }

    #[test]
    fn entry_written_under_old_rules_is_not_served_after_a_rules_change() {
        // Regression test for the 0.0.151 stale-render defect: a
        // render cached under the previous rules identity must be
        // invisible once the rules identity moves on — the lookup
        // for the new identity must miss and force a fresh render,
        // with no manual cache clearing involved.
        let path = temp_source("rules", b"a wallpaper");
        let old_rules = "oldrules";
        let new_rules = "newrules";
        let saved = save_to_cache(b"stale render bytes", old_rules, &path).unwrap();
        assert!(saved.exists());
        assert_eq!(find_cached(old_rules, &path), Some(saved));
        assert_eq!(find_cached(new_rules, &path), None);
        let _ = std::fs::remove_dir_all(cache_dir_for_hash(old_rules));
    }

    #[test]
    fn missing_source_falls_back_to_the_plain_name() {
        let path = Path::new("/nonexistent/definitely-not-here.png");
        let cached = cached_path("themehash", path);
        assert_eq!(cached.file_name().unwrap(), "definitely-not-here.png");
    }
}

pub fn clean_cache() -> Result<usize, String> {
    let root = cache_root();
    if !root.exists() {
        return Ok(0);
    }
    let mut count = 0;
    let entries =
        std::fs::read_dir(&root).map_err(|e| format!("failed to read cache dir: {}", e))?;
    for entry in entries.flatten() {
        if entry.path().is_dir() && std::fs::remove_dir_all(entry.path()).is_ok() {
            count += 1;
        }
    }
    Ok(count)
}
