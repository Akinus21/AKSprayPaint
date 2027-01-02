use sha2::{Digest, Sha256};
use std::path::PathBuf;

use akspraypaint::{parse_theme, NoctaliaTheme};

/// The single source of truth for the active theme's colors, for every
/// source (custom, community, builtin, wallpaper) alike.
///
/// A user template (registered via [theme.templates.user.akspraypaint]
/// in Noctalia's config) renders ~/.config/noctalia/colors.json on every
/// theme change, regardless of source — this replaced an earlier
/// per-source lookup (reading custom/community palette files directly,
/// shelling out to `noctalia msg color-scheme-get`) that had no working
/// answer for "builtin" or "wallpaper" sources, since neither has a
/// static palette file of its own. Letting Noctalia's own template
/// engine resolve the active theme — the same mechanism it already uses
/// to theme every other app — means AKSprayPaint only has to read one
/// fixed file, for any source, with no special-casing.
///
/// This is also the same path v4 always used, so nothing here breaks
/// compatibility with a v4-only setup that never registers the template.
pub fn theme_config_path() -> Option<PathBuf> {
    let config = dirs::config_dir()?;
    let path = config.join("noctalia").join("colors.json");
    if path.exists() {
        Some(path)
    } else {
        None
    }
}

/// Wait for colors.json to be freshly written (content differs from baseline).
/// This solves the Noctalia write-ordering problem: settings.toml may be updated
/// before colors.json, so a naive read can get a stale palette.  We wait up to
/// 2 seconds for the file content to actually change before proceeding.
pub fn ensure_fresh_colors_json(baseline: &str) -> Result<String, String> {
    let path = theme_config_path().ok_or("colors.json not found")?;
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
    loop {
        let content = std::fs::read_to_string(&path)
            .map_err(|e| format!("failed to read colors.json: {}", e))?;
        if content != baseline {
            return Ok(content);
        }
        if std::time::Instant::now() >= deadline {
            // No fresh content after 2s — Noctalia may not update colors.json for
            // this source; proceed with what we have (better than infinite wait)
            eprintln!(
                "[theme] colors.json unchanged after 2s wait — proceeding with current content"
            );
            return Ok(content);
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

/// Read the theme from colors.json, waiting for it to be freshly written if
/// necessary so we never read a palette that predates the current theme name.
pub fn read_theme_fresh() -> Result<(NoctaliaTheme, String), String> {
    let path = theme_config_path().ok_or_else(|| {
        "colors.json not found at ~/.config/noctalia/colors.json — make sure the akspraypaint \
         user template is registered (see README: 'Setup') so Noctalia writes it on every theme \
         change."
            .to_string()
    })?;
    let baseline =
        std::fs::read_to_string(&path).map_err(|e| format!("failed to read theme: {}", e))?;
    let content = ensure_fresh_colors_json(&baseline)?;
    let theme = parse_theme(&content).ok_or_else(|| "failed to parse theme".to_string())?;
    Ok((theme, content))
}

pub fn read_theme() -> Result<(NoctaliaTheme, String), String> {
    let path = theme_config_path().ok_or_else(|| {
        "colors.json not found at ~/.config/noctalia/colors.json — make sure the akspraypaint \
         user template is registered (see README: 'Setup') so Noctalia writes it on every theme \
         change."
            .to_string()
    })?;
    let content =
        std::fs::read_to_string(&path).map_err(|e| format!("failed to read theme: {}", e))?;
    let theme = parse_theme(&content).ok_or_else(|| "failed to parse theme".to_string())?;
    Ok((theme, content))
}

/// Render-rules identity, folded into the theme hash. The hash keys
/// the render cache, so it must change when the transfer rules
/// change what a given theme content renders — otherwise the cache
/// would serve a previous ruleset's render as current (a legacy
/// no-regrade render under a light theme is exactly the dark
/// wallpaper the re-grade exists to fix).
///
/// The identity has two axes, because each covers the other's
/// blind spot:
///
/// * The epoch below is the developer-declared axis: bump it when
///   the rules change. Epoch 1: mode-aware re-grading. Epoch 2:
///   accent anchoring for graphics, and field-role anchors taking
///   the one canonical ground on a re-grade. Epoch 3: the
///   light-path mode branch (ground-first placement on a flip).
///   Epoch 4: the secondary/tertiary slots are incorporated when
///   the theme carries them (a purple family gains its slot
///   instead of a structural relight), and within-mode identity
///   anchors hold their color where they govern a pixel instead
///   of being blended back toward the structural register.
/// * The binary version (CARGO_PKG_VERSION, folded in by
///   theme_hash) is the structural axis: every released binary
///   carries a distinct version, so a released rules change
///   necessarily changes the hash even when the epoch bump is
///   forgotten. That forgetfulness is not hypothetical — 0.0.151
///   shipped the epoch-3 rules under epoch 2, and devices kept
///   serving the rejected 0.0.150 light renders after upgrading
///   until their caches were cleared by hand. The epoch still
///   matters for same-version binaries (dev builds, rebuilds)
///   whose rules differ; the version matters for releases, where
///   the epoch proved fallible.
///
/// The cost of the version axis is over-invalidation: a release
/// that does not touch the transform still re-renders once per
/// theme+source. A render costs about a second; silently serving
/// a stale render forever costs correctness. Fail toward fresh.
const RENDER_RULES_EPOCH: u32 = 5;

pub fn theme_hash(content: &str) -> String {
    theme_hash_with(content, RENDER_RULES_EPOCH, env!("CARGO_PKG_VERSION"))
}

/// The theme hash with an explicit rules identity, so tests can
/// pin that a change on either axis re-keys the cache.
fn theme_hash_with(content: &str, rules_epoch: u32, binary_version: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(content.as_bytes());
    hasher.update(format!(":aksp-rules-{}", rules_epoch).as_bytes());
    hasher.update(format!(":aksp-bin-{}", binary_version).as_bytes());
    hex::encode(&hasher.finalize()[..4])
}

pub fn noctalia_dir() -> Option<PathBuf> {
    let config = dirs::config_dir()?;
    let dir = config.join("noctalia");
    if dir.is_dir() {
        Some(dir)
    } else {
        None
    }
}

/// Find ~/.local/state/noctalia (where settings.toml lives).
pub fn noctalia_state_dir() -> Option<PathBuf> {
    let home = dirs::home_dir()?;
    let dir = home.join(".local").join("state").join("noctalia");
    if dir.is_dir() {
        Some(dir)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const THEME: &str = "{\"mPrimary\":\"#a8e000\"}";

    #[test]
    fn theme_hash_is_stable_for_identical_inputs() {
        assert_eq!(theme_hash(THEME), theme_hash(THEME));
        assert_ne!(theme_hash(THEME), theme_hash("{\"mPrimary\":\"#000000\"}"));
    }

    #[test]
    fn rules_epoch_change_rekeys_the_cache() {
        // A rules change declared via the epoch must change the
        // hash for identical theme content — otherwise renders
        // from the old ruleset are served as current.
        assert_ne!(
            theme_hash_with(THEME, 2, "0.0.151"),
            theme_hash_with(THEME, 3, "0.0.151")
        );
    }

    #[test]
    fn binary_version_change_rekeys_the_cache() {
        // The 0.0.151 defect: the rules changed but the epoch was
        // not bumped, so the hash — and every cached render —
        // survived the upgrade. A new release binary must re-key
        // even with the epoch held constant.
        assert_ne!(
            theme_hash_with(THEME, 2, "0.0.150"),
            theme_hash_with(THEME, 2, "0.0.151")
        );
    }

    #[test]
    fn theme_hash_carries_the_current_epoch_and_version() {
        assert_eq!(
            theme_hash(THEME),
            theme_hash_with(THEME, RENDER_RULES_EPOCH, env!("CARGO_PKG_VERSION"))
        );
    }
}
