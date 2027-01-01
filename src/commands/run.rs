use crate::utils::{cache, recolor, slotmap, theme, wallpaper};
use std::path::{Path, PathBuf};

/// Where a recolored copy lands when an output directory is requested:
/// `<dir>/<stem>-spraypaint.<ext>` — a distinct name so the original
/// wallpaper in the same directory is never overwritten.
pub fn output_file_path(dir: &Path, wp_path: &Path) -> PathBuf {
    let stem = wp_path.file_stem().unwrap_or_default().to_string_lossy();
    let ext = wp_path.extension().unwrap_or_default().to_string_lossy();
    if ext.is_empty() {
        dir.join(format!("{}-spraypaint", stem))
    } else {
        dir.join(format!("{}-spraypaint.{}", stem, ext))
    }
}

fn write_output_copy(cached: &Path, dir: &Path, wp_path: &Path) -> Result<PathBuf, String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("failed to create output dir: {}", e))?;
    let out = output_file_path(dir, wp_path);
    std::fs::copy(cached, &out)
        .map_err(|e| format!("failed to write recolored wallpaper: {}", e))?;
    eprintln!("Wrote recolored wallpaper: {}", out.display());
    println!("{}", out.display());
    Ok(out)
}

pub fn run(
    wp_override: Option<&str>,
    verbose: bool,
    no_cache: bool,
    output_dir: Option<&str>,
    no_apply: bool,
    regrade: recolor::Regrade,
) -> Result<(), String> {
    let wp_path = if let Some(path) = wp_override {
        Path::new(path).to_path_buf()
    } else {
        wallpaper::detect_wallpaper()
            .ok_or_else(|| "could not detect current wallpaper".to_string())?
    };
    eprintln!("Wallpaper: {}", wp_path.display());

    let (_, theme_content) = theme::read_theme()?;
    let hash = theme::theme_hash(&theme_content);
    let out_dir = output_dir.map(Path::new);

    if !no_cache {
        if let Some(cached_path) = cache::find_cached(&hash, &wp_path) {
            eprintln!(
                "Using cached recolored wallpaper: {}",
                cached_path.display()
            );
            // A cached render under this palette means a recolor
            // into it already completed; keep the slot-map state's
            // last-palette snapshot in step so the next switch still
            // anchors on the right outgoing theme.
            if let (Some(wp_hash), Some(theme_data)) = (
                slotmap::hash_file(&wp_path),
                akspraypaint::parse_theme(&theme_content),
            ) {
                slotmap::record_applied(&wp_hash, &theme_data, &hash);
            }
            if let Some(dir) = out_dir {
                let out = write_output_copy(&cached_path, dir, &wp_path)?;
                if no_apply {
                    return Ok(());
                }
                return wallpaper::set_wallpaper(&out);
            }
            if no_apply {
                println!("{}", cached_path.display());
                return Ok(());
            }
            return wallpaper::set_wallpaper(&cached_path);
        }
    }

    eprintln!("Recoloring wallpaper to match theme ({})...", hash);
    recolor_into(&wp_path, &hash, verbose, out_dir, no_apply, regrade).map(|_| ())
}

pub fn apply_recolor(wp_path: &std::path::Path, hash: &str, verbose: bool) -> Result<(), String> {
    recolor_into(wp_path, hash, verbose, None, false, recolor::Regrade::Auto).map(|_| ())
}

/// Recolor the wallpaper, cache it, optionally drop a copy into
/// `output_dir`, and set it as the wallpaper unless `no_apply`.
/// Returns the path of the copy in `output_dir` when one was requested,
/// otherwise the cached path.
pub fn recolor_into(
    wp_path: &std::path::Path,
    hash: &str,
    verbose: bool,
    output_dir: Option<&Path>,
    no_apply: bool,
    regrade: recolor::Regrade,
) -> Result<PathBuf, String> {
    let img = image::open(wp_path).map_err(|e| format!("failed to load image: {}", e))?;
    let rgb_img = img.to_rgb8();

    let (theme_data, _) = theme::read_theme()?;
    // Slot-mediated recolor: assign the picture's colors to slots
    // against the anchor palette (the outgoing theme on a switch,
    // the active theme on a cold start), then paint with the active
    // theme's colors for those slots.
    let wp_hash = slotmap::hash_file(wp_path).unwrap_or_default();
    let clusters = recolor::extract_source_palette(&rgb_img);
    let resolution = slotmap::resolve(&wp_hash, &clusters, &theme_data, verbose);
    eprintln!(
        "slotmap: anchor {} ({}), slot map {}",
        slotmap::palette_hash(&resolution.anchor),
        if resolution.outgoing {
            "outgoing theme"
        } else {
            "active theme"
        },
        if resolution.reused {
            "reused"
        } else {
            "derived"
        }
    );
    let recolored = recolor::recolor_with_assignments_graded(
        &rgb_img,
        &clusters,
        &resolution.assignments,
        &theme_data,
        regrade,
        verbose,
    );

    let mut buf = std::io::Cursor::new(Vec::new());
    let ext = wp_path.extension().unwrap_or_default().to_string_lossy();
    match ext.as_ref() {
        "png" => recolored
            .write_to(&mut buf, image::ImageFormat::Png)
            .map_err(|e| format!("failed to encode png: {}", e))?,
        "jpg" | "jpeg" => recolored
            .write_to(&mut buf, image::ImageFormat::Jpeg)
            .map_err(|e| format!("failed to encode jpeg: {}", e))?,
        "webp" => recolored
            .write_to(&mut buf, image::ImageFormat::WebP)
            .map_err(|e| format!("failed to encode webp: {}", e))?,
        _ => recolored
            .write_to(&mut buf, image::ImageFormat::Png)
            .map_err(|e| format!("failed to encode image: {}", e))?,
    }

    let dest = cache::save_to_cache(buf.get_ref(), hash, wp_path)?;
    eprintln!("Saved recolored wallpaper: {}", dest.display());
    slotmap::record_applied(&wp_hash, &theme_data, hash);
    if let Some(dir) = output_dir {
        let out = write_output_copy(&dest, dir, wp_path)?;
        if no_apply {
            return Ok(out);
        }
        wallpaper::set_wallpaper(&out)?;
        return Ok(out);
    }
    if no_apply {
        println!("{}", dest.display());
        return Ok(dest);
    }
    wallpaper::set_wallpaper(&dest)?;
    Ok(dest)
}

/// Recolor the wallpaper and cache it, returning the cached path.
/// Does NOT set the wallpaper — caller decides when to set it.
pub fn recolor_wallpaper_only(verbose: bool) -> Result<std::path::PathBuf, String> {
    let wp_path = wallpaper::detect_wallpaper()
        .ok_or_else(|| "could not detect current wallpaper".to_string())?;
    eprintln!("Wallpaper: {}", wp_path.display());

    let (_, theme_content) = theme::read_theme()?;
    let hash = theme::theme_hash(&theme_content);

    // Check cache first
    if let Some(cached_path) = cache::find_cached(&hash, &wp_path) {
        eprintln!(
            "Using cached recolored wallpaper: {}",
            cached_path.display()
        );
        return Ok(cached_path);
    }

    eprintln!("Recoloring wallpaper to match theme ({})...", hash);
    apply_recolor(&wp_path, &hash, verbose)?;
    // apply_recolor already sets the wallpaper, but we want the path
    cache::find_cached(&hash, &wp_path)
        .ok_or_else(|| "cached wallpaper not found after recolor".to_string())
}

/// Set a specific cached wallpaper path as the current wallpaper.
#[allow(dead_code)]
pub fn set_cached_wallpaper(path: &std::path::Path) -> Result<(), String> {
    wallpaper::set_wallpaper(path)
}
