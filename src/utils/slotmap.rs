//! Slot-map state: the persisted half of the slot-mediated recolor.
//!
//! Gabriel's method, as he stated it: (1) extract the colors of the
//! base picture, (2) map them to the *current* theme's colors,
//! (3) map the *new* theme's colors to the same slots, (4) recolor
//! the picture with the new theme's colors in the same places. Step
//! 2 happens against the outgoing theme — but by the time a recolor
//! runs, the incoming theme is already active and the outgoing
//! palette is gone from colors.json. This module is what makes the
//! outgoing palette knowable at recolor time:
//!
//! - After every completed recolor, the palette it ran under is
//!   snapshotted to `state/last-palette-<wallpaper-hash>.json` in
//!   the cache root — keyed to the base wallpaper, so recolors of
//!   different pictures never overwrite each other's snapshot. On
//!   the next run for the same wallpaper, if the active palette
//!   differs from its snapshot, the snapshot *is* the outgoing
//!   theme: it becomes the anchor, its slot map is used, and the
//!   picture is repainted with the active theme's colors for the
//!   same slots. One exception: a snapshot whose slot *names*
//!   differ from the active theme's — the theme gained or lost
//!   roles, as when the secondary family was incorporated —
//!   does not anchor. Role-carry cannot express roles the
//!   snapshot never had; the run cold-starts against the active
//!   theme instead (see `slot_names_match`).
//! - Slot maps are cached per (wallpaper, anchor palette) under
//!   `slotmaps/<wallpaper-hash>/<anchor-hash>.json`: the assignment
//!   is a property of the picture and the anchor palette, so a
//!   switch back to a previously seen outgoing theme reuses its map
//!   instead of re-deriving a different one. A map stores its
//!   anchor's slot colors and the cluster centers it was derived
//!   from; on reuse the centers are verified against a fresh
//!   extraction (extraction is deterministic, so they match unless
//!   the extraction itself changed across versions — then the map
//!   is re-derived against its own anchor palette and overwritten).
//!   Maps also carry a format version that is bumped when the
//!   assignment *rules* change, so a rule fix never inherits maps
//!   derived under the old rules.
//!
//! Cold start — no snapshot, snapshot for a different wallpaper, or
//! snapshot equal to the active palette (a manual re-run, a mode
//! flip already recorded, the daemon's catch-up): the anchor is the
//! active theme itself, and slots are assigned against it with the
//! same prominence rules. State is best-effort throughout: a missing
//! or unreadable state file degrades to a cold start, never to a
//! failed recolor.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::PathBuf;

use akspraypaint::NoctaliaTheme;

use crate::utils::cache;
use crate::utils::recolor::{assign_slots_mirrored, image_mode, theme_mode, PaletteColor};

/// Slot-map state format version. Bump whenever the assignment
/// rules change: a cached map is a frozen product of the rules
/// that derived it, and reusing one across a rule change would
/// silently resurrect the old behavior (v1 maps, derived under the
/// share-only prominence gate, assign the emblem's inlay to error;
/// the two-axis gate must not inherit that). Maps whose version
/// differs are ignored and re-derived. Last-palette snapshots are
/// unaffected — they store palettes, not assignments. (v3:
/// assignment may mirror lightness when the image's mode and the
/// anchor's mode disagree — v2 maps derived across a mode flip
/// pair roles by the old grade and must not be inherited.)
/// (v4: mirrored pairing no longer forces tinted-neutral sources
/// — chroma below MIRRORED_FORCE_CHROMATIC_CHROMA — onto
/// saturated slots; v3 maps derived across a mode flip hand
/// structural tones to the primary and must not be inherited.)
/// (v5: the secondary/tertiary family joins the assignment as
/// accent slots in its own right, and the color-bearing accent
/// slots gain hue-family discipline — v4 maps freeze the
/// secondary family out of the picture and pair accents by
/// lightness across hue families; neither may be inherited.)
/// (v6: the primary gains the accent guarantee — a foreign
/// accent family is rescued to the primary when no major cluster
/// took it; v5 maps encode assignments where the primary's
/// share of a foreign-accent picture is zero.)
const STATE_VERSION: u32 = 6;
/// A stored cluster center must sit this close (Oklab distance) to
/// the fresh extraction's center at the same position for a cached
/// slot map to be trusted.
const CENTER_MATCH_DIST: f32 = 0.03;
const WEIGHT_MATCH_TOL: f32 = 0.01;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SlotColor {
    pub name: String,
    pub rgb: [u8; 3],
}

#[derive(Debug, Serialize, Deserialize)]
struct MapEntry {
    l: f32,
    a: f32,
    b: f32,
    weight: f32,
    slot: String,
}

#[derive(Debug, Serialize, Deserialize)]
struct SlotMapFile {
    version: u32,
    wallpaper_hash: String,
    anchor_hash: String,
    anchor: Vec<SlotColor>,
    entries: Vec<MapEntry>,
}

#[derive(Debug, Serialize, Deserialize)]
struct LastPaletteFile {
    version: u32,
    /// Hash of the colors.json content this palette came from
    /// (theme::theme_hash), for diagnostics.
    theme_hash: String,
    wallpaper_hash: String,
    slots: Vec<SlotColor>,
}

/// The outcome of resolving a recolor's slot assignments.
pub struct Resolution {
    /// The theme the assignments were derived against.
    pub anchor: NoctaliaTheme,
    /// True when the anchor is a stored outgoing palette (a real
    /// theme switch); false for a cold start against the active theme.
    pub outgoing: bool,
    /// True when the slot map came from the cache rather than being
    /// derived in this run.
    pub reused: bool,
    /// One slot name per cluster, in cluster order.
    pub assignments: Vec<String>,
}

/// Content hash of a file (the base wallpaper's identity for all
/// slot-map state).
pub fn hash_file(path: &std::path::Path) -> Option<String> {
    let bytes = std::fs::read(path).ok()?;
    let mut hasher = Sha256::new();
    hasher.update(&bytes);
    Some(hex::encode(hasher.finalize()))
}

/// Short hash of a palette's slot colors, in the same 8-hex style
/// as theme::theme_hash. Identifies an anchor palette regardless of
/// whether it came from colors.json or from a stored snapshot.
pub fn palette_hash(theme: &NoctaliaTheme) -> String {
    let mut hasher = Sha256::new();
    for (name, rgb) in theme.slots() {
        hasher.update(name.as_bytes());
        hasher.update(rgb);
    }
    hex::encode(&hasher.finalize()[..4])
}

fn theme_slot_colors(theme: &NoctaliaTheme) -> Vec<SlotColor> {
    theme
        .slots()
        .into_iter()
        .map(|(name, rgb)| SlotColor {
            name: name.to_string(),
            rgb,
        })
        .collect()
}

fn slots_match(slots: &[SlotColor], theme: &NoctaliaTheme) -> bool {
    let mine = theme_slot_colors(theme);
    slots.len() == mine.len()
        && slots
            .iter()
            .zip(&mine)
            .all(|(a, b)| a.name == b.name && a.rgb == b.rgb)
}

/// Whether a stored palette names the same slots as the theme —
/// values aside, the same role vocabulary. A snapshot anchors a
/// switch by carrying the picture's roles across it, which is
/// only meaningful when both palettes speak the same roles: a
/// snapshot taken before the theme gained its secondary family
/// (a template that did not emit those keys yet, read by a
/// binary that could not carry them) has no secondary role to
/// carry, and anchoring on it would freeze the family out of
/// the picture switch after switch. Such a snapshot does not
/// anchor; the run cold-starts against the active theme, whose
/// full vocabulary the assignment can then use.
fn slot_names_match(slots: &[SlotColor], theme: &NoctaliaTheme) -> bool {
    let mine = theme_slot_colors(theme);
    slots.len() == mine.len() && slots.iter().zip(&mine).all(|(a, b)| a.name == b.name)
}

fn theme_from_slot_colors(slots: &[SlotColor]) -> Option<NoctaliaTheme> {
    let refs: Vec<(&str, [u8; 3])> = slots.iter().map(|s| (s.name.as_str(), s.rgb)).collect();
    NoctaliaTheme::from_slots(&refs)
}

fn state_dir() -> PathBuf {
    cache::cache_root().join("state")
}

fn slotmap_path(wallpaper_hash: &str, anchor_hash: &str) -> PathBuf {
    cache::cache_root()
        .join("slotmaps")
        .join(wallpaper_hash)
        .join(format!("{}.json", anchor_hash))
}

fn last_palette_path(wallpaper_hash: &str) -> PathBuf {
    state_dir().join(format!("last-palette-{}.json", wallpaper_hash))
}

fn load_last_palette(wallpaper_hash: &str) -> Option<LastPaletteFile> {
    let content = std::fs::read_to_string(last_palette_path(wallpaper_hash)).ok()?;
    let snapshot: LastPaletteFile = serde_json::from_str(&content).ok()?;
    if snapshot.wallpaper_hash == wallpaper_hash {
        Some(snapshot)
    } else {
        None
    }
}

fn load_slot_map(wallpaper_hash: &str, anchor_hash: &str) -> Option<SlotMapFile> {
    let content = std::fs::read_to_string(slotmap_path(wallpaper_hash, anchor_hash)).ok()?;
    let map: SlotMapFile = serde_json::from_str(&content).ok()?;
    if map.version == STATE_VERSION
        && map.wallpaper_hash == wallpaper_hash
        && map.anchor_hash == anchor_hash
    {
        Some(map)
    } else {
        None
    }
}

fn save_slot_map(
    wallpaper_hash: &str,
    anchor: &NoctaliaTheme,
    clusters: &[PaletteColor],
    assignments: &[String],
) {
    let map = SlotMapFile {
        version: STATE_VERSION,
        wallpaper_hash: wallpaper_hash.to_string(),
        anchor_hash: palette_hash(anchor),
        anchor: theme_slot_colors(anchor),
        entries: clusters
            .iter()
            .zip(assignments)
            .map(|(c, slot)| MapEntry {
                l: c.lab.l,
                a: c.lab.a,
                b: c.lab.b,
                weight: c.weight,
                slot: slot.clone(),
            })
            .collect(),
    };
    let path = slotmap_path(wallpaper_hash, &map.anchor_hash);
    if let Some(dir) = path.parent() {
        if std::fs::create_dir_all(dir).is_err() {
            return;
        }
    }
    if let Ok(json) = serde_json::to_string_pretty(&map) {
        let _ = std::fs::write(&path, json);
    }
}

/// Verify a cached map against a fresh extraction and return its
/// assignments, or None if the extraction has drifted from the one
/// the map was derived from (centers are stored in cluster order,
/// which extraction sorts by weight descending — deterministic for
/// a given image and extractor version).
fn match_entries(map: &SlotMapFile, clusters: &[PaletteColor]) -> Option<Vec<String>> {
    if map.entries.len() != clusters.len() {
        return None;
    }
    let mut assignments = Vec::with_capacity(clusters.len());
    for (entry, cluster) in map.entries.iter().zip(clusters) {
        let dl = entry.l - cluster.lab.l;
        let da = entry.a - cluster.lab.a;
        let db = entry.b - cluster.lab.b;
        if (dl * dl + da * da + db * db).sqrt() > CENTER_MATCH_DIST
            || (entry.weight - cluster.weight).abs() > WEIGHT_MATCH_TOL
        {
            return None;
        }
        assignments.push(entry.slot.clone());
    }
    Some(assignments)
}

/// Resolve the slot assignments for a recolor of `wallpaper_hash`'s
/// picture into the active theme `target`: pick the anchor (the
/// stored outgoing palette on a switch, the active theme on a cold
/// start), reuse its cached slot map when it still matches the
/// extraction, otherwise derive and cache it.
pub fn resolve(
    wallpaper_hash: &str,
    clusters: &[PaletteColor],
    target: &NoctaliaTheme,
    verbose: bool,
) -> Resolution {
    let (anchor, outgoing) = match load_last_palette(wallpaper_hash) {
        Some(lp) if !slots_match(&lp.slots, target) && slot_names_match(&lp.slots, target) => {
            match theme_from_slot_colors(&lp.slots) {
                Some(theme) => (theme, true),
                None => (target.clone(), false),
            }
        }
        _ => (target.clone(), false),
    };
    let anchor_hash = palette_hash(&anchor);

    if !wallpaper_hash.is_empty() {
        if let Some(map) = load_slot_map(wallpaper_hash, &anchor_hash) {
            if let Some(assignments) = match_entries(&map, clusters) {
                if verbose {
                    eprintln!(
                        "slotmap: anchor {} ({}), map reused",
                        anchor_hash,
                        if outgoing {
                            "outgoing theme, from state"
                        } else {
                            "active theme"
                        }
                    );
                }
                return Resolution {
                    anchor,
                    outgoing,
                    reused: true,
                    assignments,
                };
            }
            if verbose {
                eprintln!(
                    "slotmap: cached map for anchor {} no longer matches the extraction; re-deriving",
                    anchor_hash
                );
            }
        }
    }

    // Pairing across a mode flip: when the picture's mode and the
    // anchor's mode disagree (a cold start under an opposite-mode
    // theme, or a wallpaper whose grade differs from the stored
    // outgoing palette), raw-lightness pairing hands the field to
    // an ink slot and freezes the old grade into the map. Mirror
    // the lightness term so roles pair by role. On the ordinary
    // switch path the anchor is the outgoing theme in the
    // picture's own mode, and nothing mirrors.
    let mirror = image_mode(clusters) != theme_mode(&anchor);
    let assignments = assign_slots_mirrored(clusters, &anchor, mirror);
    if !wallpaper_hash.is_empty() {
        save_slot_map(wallpaper_hash, &anchor, clusters, &assignments);
    }
    if verbose {
        eprintln!(
            "slotmap: anchor {} ({}), map derived{}",
            anchor_hash,
            if outgoing {
                "outgoing theme, from state"
            } else {
                "active theme, cold start"
            },
            if mirror { ", lightness mirrored" } else { "" }
        );
    }
    Resolution {
        anchor,
        outgoing,
        reused: false,
        assignments,
    }
}

/// Snapshot the palette a recolor just ran under, so the next run
/// can treat it as the outgoing theme. Best-effort: a failed write
/// only costs the next switch its anchor, never this recolor.
pub fn record_applied(wallpaper_hash: &str, theme: &NoctaliaTheme, theme_hash: &str) {
    if wallpaper_hash.is_empty() {
        return;
    }
    let snapshot = LastPaletteFile {
        version: STATE_VERSION,
        theme_hash: theme_hash.to_string(),
        wallpaper_hash: wallpaper_hash.to_string(),
        slots: theme_slot_colors(theme),
    };
    if std::fs::create_dir_all(state_dir()).is_err() {
        return;
    }
    if let Ok(json) = serde_json::to_string_pretty(&snapshot) {
        let _ = std::fs::write(last_palette_path(wallpaper_hash), json);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn core_theme() -> NoctaliaTheme {
        NoctaliaTheme {
            primary: [168, 224, 0],
            on_primary: [12, 14, 0],
            secondary: None,
            on_secondary: None,
            tertiary: None,
            on_tertiary: None,
            surface: [11, 7, 13],
            on_surface: [173, 155, 187],
            surface_variant: [36, 19, 48],
            on_surface_variant: [152, 120, 192],
            error: [255, 60, 78],
        }
    }

    fn full_theme() -> NoctaliaTheme {
        NoctaliaTheme {
            secondary: Some([138, 79, 176]),
            on_secondary: Some([240, 236, 255]),
            tertiary: Some([157, 108, 198]),
            on_tertiary: Some([245, 238, 255]),
            ..core_theme()
        }
    }

    #[test]
    fn slot_names_match_only_within_the_same_vocabulary() {
        let core = core_theme();
        let full = full_theme();
        // Same vocabulary, different values: a real switch.
        let mut other = core.clone();
        other.primary = [1, 2, 3];
        assert!(slot_names_match(&theme_slot_colors(&other), &core));
        assert!(!slots_match(&theme_slot_colors(&other), &core));
        // A snapshot from before the secondary family existed
        // does not name the active theme's roles, and the full
        // theme's snapshot does not match a core theme either.
        assert!(!slot_names_match(&theme_slot_colors(&core), &full));
        assert!(!slot_names_match(&theme_slot_colors(&full), &core));
        // Identical palettes match on both axes.
        assert!(slot_names_match(&theme_slot_colors(&full), &full));
        assert!(slots_match(&theme_slot_colors(&full), &full));
    }
}
