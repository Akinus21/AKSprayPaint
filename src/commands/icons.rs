use crate::utils::icons::find_best_base_theme;
use crate::utils::{icons, recolor, slotmap, theme};
use inotify::{EventMask, Inotify, WatchMask};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const DEBOUNCE_MS: u64 = 500;

pub fn recolor(theme_name: Option<&str>, verbose: bool) -> Result<(), String> {
    let theme_name = match theme_name {
        Some(name) => name.to_string(),
        None => icons::get_current_theme_name()?,
    };
    eprintln!("Icon theme: {}", theme_name);

    let hash = icons::recolor_icons(&theme_name, verbose)?;
    if let Err(e) = icons::apply_icon_theme(&theme_name) {
        eprintln!("warning: icon theme apply failed (non-fatal): {}", e);
    }

    eprintln!(
        "Icon theme '{}' applied ({} icons cached)",
        theme_name, hash
    );
    Ok(())
}

/// Returns true if the file name indicates a theme-name or colors change that
/// should trigger an icon recolor.
///
/// We watch two directories:
///   - ~/.config/noctalia/  (noctalia_dir) → colors.json
///   - ~/.local/state/noctalia/ (noctalia_state_dir) → settings.toml
///
/// Both must trigger a recolor because:
///   - colors.json changes on any theme color tweak (but doesn't carry the theme name)
///   - settings.toml changes when the user switches between community themes
///     (e.g. Catppuccin → Dracula) even if the actual color values haven't changed
fn should_recolor_file(name: &str) -> bool {
    name == "colors.json" || name == "settings.toml"
}

pub fn watch() -> Result<(), String> {
    crate::utils::daemon::write_pid()?;

    let noctalia_dir =
        theme::noctalia_dir().ok_or_else(|| "noctalia config directory not found".to_string())?;

    // Also watch ~/.local/state/noctalia/ for settings.toml changes.
    // This is where Noctalia writes the active theme name (source + theme key)
    // on community theme switches — colors.json may not change at all when
    // switching between themes that share the same palette colors.
    let noctalia_state_dir = theme::noctalia_state_dir();

    let base_theme = find_best_base_theme();

    eprintln!("Icon theme watch started");
    eprintln!("Base theme: {}", base_theme);
    eprintln!("Watching: {}", noctalia_dir.display());
    if let Some(ref state_dir) = noctalia_state_dir {
        eprintln!("Watching state: {}", state_dir.display());
    }

    let mut inotify = Inotify::init().map_err(|e| format!("failed to init inotify: {}", e))?;

    inotify
        .watches()
        .add(
            &noctalia_dir,
            WatchMask::CLOSE_WRITE | WatchMask::MOVED_TO | WatchMask::DELETE,
        )
        .map_err(|e| format!("failed to watch directory: {}", e))?;

    // Watch the state directory for settings.toml changes (community theme switches)
    if let Some(ref state_dir) = noctalia_state_dir {
        inotify
            .watches()
            .add(
                state_dir,
                WatchMask::CLOSE_WRITE | WatchMask::MOVED_TO | WatchMask::DELETE,
            )
            .map_err(|e| format!("failed to watch state directory: {}", e))?;
    }

    let mut buffer = [0u8; 4096];
    let mut last_event = Instant::now().checked_sub(Duration::from_secs(60)).unwrap();

    loop {
        let events = inotify
            .read_events_blocking(&mut buffer)
            .map_err(|e| format!("inotify read error: {}", e))?;

        let mut recolor_triggered = false;
        for event in events {
            if event.mask.contains(EventMask::ISDIR) {
                continue;
            }
            if let Some(name) = event.name {
                let name_str = name.to_string_lossy();
                if should_recolor_file(&name_str) {
                    recolor_triggered = true;
                }
            }
        }

        if recolor_triggered {
            let now = Instant::now();
            if now.duration_since(last_event).as_millis() < DEBOUNCE_MS as u128 {
                continue;
            }
            last_event = now;

            std::thread::sleep(Duration::from_millis(DEBOUNCE_MS));
            eprintln!("Theme or config change detected, recoloring icons...");

            match icons::get_current_theme_name() {
                Ok(theme_name) => match icons::recolor_icons(&theme_name, false) {
                    Ok(hash) => {
                        if let Err(e) = icons::apply_icon_theme(&theme_name) {
                            eprintln!("warning: icon theme apply failed: {}", e);
                        } else {
                            eprintln!("Icon theme '{}' applied ({})", theme_name, hash);
                        }
                    }
                    Err(e) => eprintln!("Error recoloring icons: {}", e),
                },
                Err(e) => eprintln!("Error getting theme name: {}", e),
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Standalone raster icons
// ---------------------------------------------------------------------------
//
// Some icons are plain raster files living directly in the hicolor
// theme: no icon pack contains them and no web app entry owns them.
// The flux tray icon is the one that exists — installed once in its
// Purple Haze rendering, it never followed the theme again because
// no part of the pipeline knew it was there.
//
// `icons recolor-raster <file>...` brings such files under the same
// regime as the wallpaper. The pristine original is captured once
// and kept untouched under
// ~/.local/share/akspraypaint/raster-icons/<name>-<width>/, every
// run recolors FROM the original with the slot-mediated engine
// (with its own slot-map state, keyed by the original's hash),
// themed renders are kept per theme next to the original, and the
// active theme's render replaces the installed file. A file that
// changes underneath us — the owning app reinstalled or updated
// its icon — is adopted as the new original: what is on disk wins,
// unless it is the render we installed ourselves (tracked by hash).

pub fn recolor_raster(paths: &[String], verbose: bool) -> Result<(), String> {
    if paths.is_empty() {
        return Err("no icon files given".to_string());
    }
    let theme_name = icons::get_current_theme_name()?;
    let (theme_data, theme_content) = theme::read_theme()?;
    let hash = theme::theme_hash(&theme_content);

    let mut changed = 0usize;
    let mut current = 0usize;
    for p in paths {
        if recolor_raster_one(Path::new(p), &theme_name, &theme_data, &hash, verbose)? {
            changed += 1;
        } else {
            current += 1;
        }
    }
    if changed > 0 {
        refresh_hicolor_cache();
    }
    println!(
        "raster icons: {} recolored to {}, {} already current",
        changed, theme_name, current
    );
    Ok(())
}

/// Recolor one standalone raster icon file to the active theme.
/// Returns true when the installed file was replaced.
fn recolor_raster_one(
    path: &Path,
    theme_name: &str,
    theme_data: &akspraypaint::NoctaliaTheme,
    theme_hash: &str,
    verbose: bool,
) -> Result<bool, String> {
    use sha2::{Digest, Sha256};

    let bytes =
        std::fs::read(path).map_err(|e| format!("failed to read {}: {}", path.display(), e))?;
    let cur_hash = hex::encode(Sha256::digest(&bytes));
    let img = image::load_from_memory(&bytes)
        .map_err(|e| format!("failed to decode {}: {}", path.display(), e))?
        .to_rgb8();
    let (width, _) = img.dimensions();

    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "icon".to_string());
    let ext = path
        .extension()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "png".to_string());
    let dir = raster_store_dir(&format!("{}-{}", stem, width))?;
    let original_path = dir.join(format!("original.{}", ext));
    let installed_path = dir.join("installed.sha");
    let installed_hash = std::fs::read_to_string(&installed_path)
        .map(|s| s.trim().to_string())
        .unwrap_or_default();

    // Capture the original on first sight; adopt the file as the
    // new original when it changed since our last install (the
    // owning app updated its icon). Renders of a superseded
    // original are meaningless, so they go with it.
    if !original_path.exists() || (!installed_hash.is_empty() && cur_hash != installed_hash) {
        std::fs::write(&original_path, &bytes)
            .map_err(|e| format!("failed to store original icon: {}", e))?;
        let renders = dir.join("recolored");
        if renders.exists() {
            let _ = std::fs::remove_dir_all(&renders);
        }
        std::fs::write(&installed_path, &cur_hash)
            .map_err(|e| format!("failed to store icon state: {}", e))?;
        eprintln!(
            "raster icon {}: captured original ({}px)",
            path.display(),
            width
        );
    }

    // Recolor from the stored original, never from the installed
    // file: repeated theme switches must not compound.
    let orig_img = image::open(&original_path)
        .map_err(|e| format!("failed to load stored original: {}", e))?
        .to_rgb8();
    let icon_hash = slotmap::hash_file(&original_path).unwrap_or_default();
    let clusters = recolor::extract_source_palette(&orig_img);
    let resolution = slotmap::resolve(&icon_hash, &clusters, theme_data, verbose);
    let recolored = recolor::recolor_with_assignments(
        &orig_img,
        &clusters,
        &resolution.assignments,
        theme_data,
        verbose,
    );
    slotmap::record_applied(&icon_hash, theme_data, theme_hash);

    let mut buf = std::io::Cursor::new(Vec::new());
    recolored
        .write_to(&mut buf, image::ImageFormat::Png)
        .map_err(|e| format!("failed to encode recolored icon: {}", e))?;
    let render = buf.into_inner();
    let render_hash = hex::encode(Sha256::digest(&render));

    let renders_dir = dir.join("recolored");
    std::fs::create_dir_all(&renders_dir)
        .map_err(|e| format!("failed to create renders dir: {}", e))?;
    let render_path = renders_dir.join(format!("{}.png", theme_file_stem(theme_name)));
    if slotmap::hash_file(&render_path).as_deref() != Some(render_hash.as_str()) {
        std::fs::write(&render_path, &render)
            .map_err(|e| format!("failed to store recolored icon: {}", e))?;
    }

    if render_hash == cur_hash {
        eprintln!(
            "raster icon {}: already current for {}",
            path.display(),
            theme_name
        );
        return Ok(false);
    }
    std::fs::write(path, &render)
        .map_err(|e| format!("failed to install recolored icon: {}", e))?;
    std::fs::write(&installed_path, &render_hash)
        .map_err(|e| format!("failed to store icon state: {}", e))?;
    eprintln!(
        "raster icon {}: recolored to {}",
        path.display(),
        theme_name
    );
    Ok(true)
}

fn raster_store_dir(key: &str) -> Result<PathBuf, String> {
    let dir = dirs::data_dir()
        .ok_or_else(|| "could not find data directory".to_string())?
        .join("akspraypaint")
        .join("raster-icons")
        .join(key);
    std::fs::create_dir_all(&dir)
        .map_err(|e| format!("failed to create {}: {}", dir.display(), e))?;
    Ok(dir)
}

/// Theme names are display strings ("Purple Haze"); make one safe
/// to use as a file stem.
fn theme_file_stem(theme_name: &str) -> String {
    theme_name
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' || c == '.' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

/// Best-effort: keep the hicolor icon cache in step with a swapped
/// file, for consumers that read the cache instead of the file.
fn refresh_hicolor_cache() {
    if let Some(mut dir) = dirs::data_dir() {
        dir.push("icons");
        dir.push("hicolor");
        if dir.exists() {
            let _ = std::process::Command::new("gtk-update-icon-cache")
                .args(["-f", "-t"])
                .arg(&dir)
                .output();
        }
    }
}
