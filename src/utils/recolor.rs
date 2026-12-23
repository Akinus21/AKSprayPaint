use image::{Rgb, RgbImage};
use palette::{FromColor, IntoColor, OklabHue, Oklch, Srgb};
use quantette::{PaletteSize, Pipeline, QuantizeMethod};

use akspraypaint::NoctaliaTheme;

/// How sharply the hue/chroma delta field follows the nearest anchor.
/// Kept low (2.0) so the field varies smoothly across color space and
/// gradients stay gradients. The previous absolute-mapping code used 8.0,
/// which collapsed the weights onto the single nearest anchor and
/// posterized smooth tonal ramps into bands.
const DELTA_SHARPNESS: f32 = 2.0;
const EPSILON: f32 = 1e-6;

/// Chroma floor used when forming per-anchor chroma ratios, so a
/// near-neutral source anchor paired with a chromatic target (or the
/// reverse) cannot produce an explosive or vanishing ratio.
const CHROMA_FLOOR: f32 = 0.02;
const MIN_CHROMA_SCALE: f32 = 0.2;
const MAX_CHROMA_SCALE: f32 = 3.0;
const MAX_CHROMA: f32 = 0.4;

pub fn recolor_wallpaper(input: &RgbImage, theme: &NoctaliaTheme, verbose: bool) -> RgbImage {
    let mappings = match extract_wallpaper_theme(input, theme) {
        Ok(source) => {
            if verbose {
                eprintln!("Using matugen extraction for color mapping");
            }
            build_anchor_mappings(&source, theme, verbose)
        }
        Err(e) => {
            eprintln!("Matugen failed ({}), using quantette k-means fallback", e);
            fallback_mappings(input, theme)
        }
    };

    let (width, height) = input.dimensions();
    let mut output = RgbImage::new(width, height);

    for (x, y, pixel) in input.enumerate_pixels() {
        let orig = rgb_to_oklch(pixel);
        output.put_pixel(x, y, transfer_pixel(orig, &mappings));
    }

    output
}

/// Resolves the actual matugen binary to invoke, rather than relying on
/// bare PATH lookup. Confirmed root cause of a real bug: a bare
/// `Command::new("matugen")` resolves differently depending on the
/// calling process's PATH — a plugin-spawned subprocess (via Noctalia's
/// runAsync) can have a different PATH than an interactive shell, and if
/// matugen isn't found there at all, extract_wallpaper_theme() fails and
/// recolor_wallpaper() silently falls back to a different, lower-quality
/// algorithm — with no visible error anywhere in the UI. Consistently
/// worse output from the plugin than from a manual shell run, despite
/// identical theme/wallpaper/akspraypaint binary, is exactly what that
/// looks like.
///
/// Checked in order:
/// 1. Alongside akspraypaint's own running executable — CI bundles
///    matugen in the same directory at release time, so this is the
///    most reliable source of the actually-intended binary.
/// 2. Known Homebrew install locations (matching the same list
///    watcher.luau already uses for finding akspraypaint itself).
/// 3. Bare "matugen" via PATH, as a last resort (dev/cargo-run builds
///    without a bundled sibling).
fn matugen_binary() -> String {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let sibling = dir.join("matugen");
            if sibling.is_file() {
                return sibling.to_string_lossy().to_string();
            }
        }
    }

    for candidate in [
        "/opt/homebrew/bin/matugen",
        "/usr/local/bin/matugen",
        "/home/linuxbrew/.linuxbrew/bin/matugen",
    ] {
        if std::path::Path::new(candidate).is_file() {
            return candidate.to_string();
        }
    }

    "matugen".to_string()
}

fn extract_wallpaper_theme(
    input: &RgbImage,
    target: &NoctaliaTheme,
) -> Result<MatugenTheme, String> {
    let mut buf = std::io::Cursor::new(Vec::new());
    input
        .write_to(&mut buf, image::ImageFormat::Png)
        .map_err(|e| format!("failed to encode image: {}", e))?;

    let tmp_path = std::env::temp_dir().join("akspraypaint_wallpaper.png");
    std::fs::write(&tmp_path, buf.get_ref())
        .map_err(|e| format!("failed to write temp image: {}", e))?;

    let matugen = matugen_binary();
    let mut extracted_colors: Vec<Vec<[u8; 3]>> = Vec::new();
    for idx in 0..7 {
        let output = std::process::Command::new(&matugen)
            .args([
                "image",
                &tmp_path.to_string_lossy(),
                "--json",
                "hex",
                "--source-color-index",
                &idx.to_string(),
            ])
            .output()
            .map_err(|e| format!("matugen ({}) failed to start: {}", matugen, e))?;

        if output.status.success() {
            let stdout = String::from_utf8_lossy(&output.stdout).to_string();
            if let Ok(colors) = extract_colors_from_json(&stdout) {
                extracted_colors.push(colors);
            }
        }
    }

    std::fs::remove_file(&tmp_path).ok();

    if extracted_colors.is_empty() {
        return Err("matugen failed to extract any colors".to_string());
    }

    let target_colors = vec![
        rgb_to_oklch(&Rgb(target.primary)),
        rgb_to_oklch(&Rgb(target.on_primary)),
        rgb_to_oklch(&Rgb(target.surface)),
        rgb_to_oklch(&Rgb(target.on_surface)),
        rgb_to_oklch(&Rgb(target.surface_variant)),
        rgb_to_oklch(&Rgb(target.on_surface_variant)),
    ];
    let target_error = rgb_to_oklch(&Rgb(target.error));

    let all_extracted: Vec<Oklch<f32>> = extracted_colors
        .iter()
        .flat_map(|colors| colors.iter().map(|c| rgb_to_oklch(&Rgb(*c))))
        .collect();

    if all_extracted.is_empty() {
        return Err("no colors extracted".to_string());
    }

    let mut available_sources = all_extracted.clone();
    let mut matched_sources: Vec<[u8; 3]> = Vec::new();

    for target in &target_colors {
        let closest_idx = find_best_match_idx(&available_sources, target);
        let oklch = available_sources.remove(closest_idx);
        let srgb: Srgb<f32> = Srgb::from_color(oklch);
        matched_sources.push([
            (srgb.red * 255.0).round() as u8,
            (srgb.green * 255.0).round() as u8,
            (srgb.blue * 255.0).round() as u8,
        ]);
    }

    let source_primary = matched_sources[0];
    let source_on_primary = matched_sources[1];
    let source_surface = matched_sources[2];
    let source_on_surface = matched_sources[3];
    let source_surface_variant = matched_sources[4];
    let source_on_surface_variant = matched_sources[5];
    let source_error = {
        let srgb: Srgb<f32> = Srgb::from_color(target_error);
        [
            (srgb.red * 255.0).round() as u8,
            (srgb.green * 255.0).round() as u8,
            (srgb.blue * 255.0).round() as u8,
        ]
    };

    Ok(MatugenTheme {
        primary: source_primary,
        on_primary: source_on_primary,
        surface: source_surface,
        on_surface: source_on_surface,
        surface_variant: source_surface_variant,
        on_surface_variant: source_on_surface_variant,
        error: source_error,
    })
}

fn find_best_match_idx(colors: &[Oklch<f32>], target: &Oklch<f32>) -> usize {
    let target_l = target.l;
    let target_h = target.hue;
    let mut best_idx = 0;
    let mut best_score = f32::MAX;

    for (i, color) in colors.iter().enumerate() {
        let da_lightness = (color.l - target_l).abs();
        let da_hue = hue_dist(target_h, color.hue) / 180.0;
        let score = da_lightness * 0.5 + da_hue * 0.5;
        if score < best_score {
            best_score = score;
            best_idx = i;
        }
    }
    best_idx
}

fn extract_colors_from_json(json: &str) -> Result<Vec<[u8; 3]>, String> {
    let value: serde_json::Value =
        serde_json::from_str(json).map_err(|e| format!("failed to parse matugen JSON: {}", e))?;
    let obj = value.as_object().ok_or("not an object")?;
    let colors = obj
        .get("colors")
        .ok_or("missing colors")?
        .as_object()
        .ok_or("colors not object")?;

    let mut result = Vec::new();
    for key in &[
        "primary",
        "on_primary",
        "surface",
        "on_surface",
        "surface_variant",
        "on_surface_variant",
        "error",
    ] {
        if let Ok(rgb) = get_hex_from_scheme(colors, key) {
            result.push(rgb);
        }
    }
    Ok(result)
}

fn get_hex_from_scheme(
    obj: &serde_json::Map<String, serde_json::Value>,
    key: &str,
) -> Result<[u8; 3], String> {
    let entry = obj
        .get(key)
        .ok_or_else(|| format!("missing key: {}", key))?
        .as_object()
        .ok_or_else(|| format!("'{}' is not an object", key))?;
    for try_key in &["default", "dark", "light"] {
        let Some(inner) = entry.get(*try_key) else {
            continue;
        };
        if let Some(hex) = inner.as_str() {
            return parse_hex(hex);
        }
        if let Some(color_obj) = inner.as_object() {
            if let Some(hex) = color_obj.get("color").and_then(|v| v.as_str()) {
                return parse_hex(hex);
            }
        }
    }
    Err(format!("could not find color in '{}'", key))
}

#[derive(Debug)]
#[allow(dead_code)]
pub struct MatugenTheme {
    pub primary: [u8; 3],
    pub on_primary: [u8; 3],
    pub surface: [u8; 3],
    pub on_surface: [u8; 3],
    pub surface_variant: [u8; 3],
    pub on_surface_variant: [u8; 3],
    pub error: [u8; 3],
}

fn parse_hex(hex: &str) -> Result<[u8; 3], String> {
    let hex = hex.trim().trim_start_matches('#');
    if hex.len() != 6 {
        return Err(format!("invalid hex length: {}", hex));
    }
    let r = u8::from_str_radix(&hex[0..2], 16).map_err(|_| format!("invalid hex: {}", hex))?;
    let g = u8::from_str_radix(&hex[2..4], 16).map_err(|_| format!("invalid hex: {}", hex))?;
    let b = u8::from_str_radix(&hex[4..6], 16).map_err(|_| format!("invalid hex: {}", hex))?;
    Ok([r, g, b])
}

fn build_anchor_mappings(
    source: &MatugenTheme,
    target: &NoctaliaTheme,
    verbose: bool,
) -> Vec<(Oklch<f32>, Oklch<f32>)> {
    let slots: Vec<(&str, [u8; 3], [u8; 3])> = vec![
        ("primary", source.primary, target.primary),
        ("on_primary", source.on_primary, target.on_primary),
        ("surface", source.surface, target.surface),
        ("on_surface", source.on_surface, target.on_surface),
        (
            "surface_variant",
            source.surface_variant,
            target.surface_variant,
        ),
        (
            "on_surface_variant",
            source.on_surface_variant,
            target.on_surface_variant,
        ),
    ];

    let mappings: Vec<_> = slots
        .into_iter()
        .map(|(slot_name, src_rgb, target_rgb)| {
            let src_oklch = rgb_to_oklch(&Rgb(src_rgb));
            let target_oklch = rgb_to_oklch(&Rgb(target_rgb));

            if verbose {
                eprintln!(
                    "Source: {} | L:{:.3} C:{:.3} H:{:.1}°",
                    slot_name,
                    src_oklch.l,
                    src_oklch.chroma,
                    src_oklch.hue.into_positive_degrees()
                );
                eprintln!(
                    "Target: {} | L:{:.3} C:{:.3} H:{:.1}°",
                    slot_name,
                    target_oklch.l,
                    target_oklch.chroma,
                    target_oklch.hue.into_positive_degrees()
                );
                eprintln!("---");
            }

            (src_oklch, target_oklch)
        })
        .collect();

    mappings
}

fn fallback_mappings(input: &RgbImage, theme: &NoctaliaTheme) -> Vec<(Oklch<f32>, Oklch<f32>)> {
    const NUM_COLORS: usize = 7;

    let clusters = extract_quantette_palette(input, NUM_COLORS);

    if clusters.is_empty() {
        return build_identity_mappings(theme);
    }

    let theme_colors: Vec<Oklch<f32>> = theme
        .palette()
        .into_iter()
        .map(|c| rgb_to_oklch(&Rgb(c)))
        .collect();

    clusters
        .iter()
        .map(|&cluster| {
            let target = if cluster.chroma < 0.06 {
                theme_colors
                    .iter()
                    .min_by(|a, b| {
                        let da = (a.l - cluster.l).abs();
                        let db = (b.l - cluster.l).abs();
                        da.partial_cmp(&db).unwrap()
                    })
                    .copied()
                    .unwrap_or(cluster)
            } else {
                theme_colors
                    .iter()
                    .min_by(|a, b| {
                        let da = hue_dist(cluster.hue, a.hue);
                        let db = hue_dist(cluster.hue, b.hue);
                        da.partial_cmp(&db).unwrap()
                    })
                    .copied()
                    .unwrap_or(cluster)
            };
            (cluster, target)
        })
        .collect()
}

fn build_identity_mappings(theme: &NoctaliaTheme) -> Vec<(Oklch<f32>, Oklch<f32>)> {
    theme
        .palette()
        .into_iter()
        .map(|c| {
            let oklch = rgb_to_oklch(&Rgb(c));
            (oklch, oklch)
        })
        .collect()
}

fn extract_quantette_palette(input: &RgbImage, num_colors: usize) -> Vec<Oklch<f32>> {
    let raw_pixels: Vec<palette::Srgb<u8>> = input
        .pixels()
        .map(|p| palette::Srgb::new(p[0], p[1], p[2]))
        .collect();

    let palette_size = PaletteSize::from_u8_clamped(num_colors as u8);

    let palette = Pipeline::new()
        .palette_size(palette_size)
        .quantize_method(QuantizeMethod::kmeans())
        .input_slice(&raw_pixels)
        .expect("valid slice input")
        .output_srgb8_palette();

    palette
        .into_iter()
        .map(|rgb| {
            let s = palette::Srgb::new(
                rgb.red as f32 / 255.0,
                rgb.green as f32 / 255.0,
                rgb.blue as f32 / 255.0,
            );
            Oklch::from_color(s.into_linear())
        })
        .collect()
}

/// Transfer one pixel through the anchor mappings.
///
/// This is a *relative* (delta) transfer, not an absolute reassignment —
/// the distinction is the whole point. The anchors describe how the
/// source palette should move to become the theme palette; each pixel
/// keeps its own tonal value and is moved by the anchors' blended
/// delta:
///
/// - **Lightness is carried through untouched** (`out.l == orig.l`).
///   The source image's tonal structure — shadow detail, highlight
///   roll-off, brightness relationships — survives by construction.
///   (The old code recomputed lightness from the target anchors,
///   `tgt.l * (orig.l / src.l)` clamped to [0.5, 2.0]×, which reassigned
///   brightness from the palette: dark textures collapsed onto the
///   surface anchor, highlights blew out, and an already-on-palette
///   image came back visibly re-graded.)
/// - **Hue is rotated** by the circular weighted mean of the anchors'
///   signed hue deltas, so hue *relationships* inside the image are
///   preserved while the palette as a whole turns toward the theme.
/// - **Chroma is scaled** by the weighted geometric mean of the anchors'
///   chroma ratios (damped near neutral), so a pixel's own saturation
///   relationships survive: neutrals stay near-neutral, saturated
///   colors stay saturated, nothing is forced to an anchor's chroma.
///
/// Because the deltas are blended with a low-sharpness inverse-distance
/// field, the transfer is a smooth function of the input color: smooth
/// gradients map to smooth gradients, with no per-anchor snapping. And
/// when the source palette already matches the theme, every delta is
/// ~0 and the transfer is near-identity, as it should be.
///
/// The result is gamut-clamped by reducing chroma (never by clipping
/// RGB channels, which is what used to blow out the metallic highlights).
fn transfer_pixel(orig: Oklch<f32>, mappings: &[(Oklch<f32>, Oklch<f32>)]) -> Rgb<u8> {
    let mut total_w = 0.0f32;
    let mut hue_x = 0.0f32;
    let mut hue_y = 0.0f32;
    let mut log_chroma_scale = 0.0f32;

    for (src, tgt) in mappings {
        let dist = oklch_dist(&orig, src).max(EPSILON);
        let w = 1.0 / dist.powf(DELTA_SHARPNESS);
        total_w += w;

        let dh = signed_hue_delta_deg(src.hue, tgt.hue).to_radians();
        hue_x += w * dh.cos();
        hue_y += w * dh.sin();

        let ratio = ((tgt.chroma + CHROMA_FLOOR) / (src.chroma + CHROMA_FLOOR))
            .clamp(MIN_CHROMA_SCALE, MAX_CHROMA_SCALE);
        log_chroma_scale += w * ratio.ln();
    }

    if total_w <= 0.0 {
        return oklch_to_rgb(&orig);
    }

    let hue_shift_deg = if hue_x * hue_x + hue_y * hue_y > EPSILON {
        hue_y.atan2(hue_x).to_degrees()
    } else {
        0.0
    };
    let chroma_scale = (log_chroma_scale / total_w).exp();

    let out = Oklch {
        l: orig.l,
        chroma: (orig.chroma * chroma_scale).min(MAX_CHROMA),
        hue: OklabHue::from_degrees(orig.hue.into_positive_degrees() + hue_shift_deg),
    };
    oklch_to_rgb(&gamut_clamp(out))
}

/// Signed smallest rotation from hue `from` to hue `to`, in degrees,
/// in (-180, 180].
fn signed_hue_delta_deg(from: OklabHue<f32>, to: OklabHue<f32>) -> f32 {
    let d = (to.into_positive_degrees() - from.into_positive_degrees()) % 360.0;
    if d > 180.0 {
        d - 360.0
    } else if d < -180.0 {
        d + 360.0
    } else {
        d
    }
}

/// Oklch -> linear sRGB with the standard Oklab matrices, WITHOUT any
/// clamping. This cannot go through the `palette` crate's conversion:
/// palette 0.7 silently clamps negative linear channels to 0 in its
/// Oklab -> LinSrgb conversion, so an out-of-gamut color "converts"
/// to a different, brighter in-gamut color and any gamut test built on
/// it reports a false pass. (That silent clamp was also one of the
/// mechanisms behind the old pipeline's blown highlights.) The matrix
/// constants below are the canonical ones, and they agree with
/// palette's reverse (LinSrgb -> Oklab) direction, which does not
/// clamp.
fn oklch_to_lin_srgb(c: &Oklch<f32>) -> (f32, f32, f32) {
    let (a, b) = hue_to_ab(c.chroma, c.hue);
    let l_ = c.l + 0.396_337_78 * a + 0.215_803_76 * b;
    let m_ = c.l - 0.105_561_35 * a - 0.063_854_17 * b;
    let s_ = c.l - 0.089_484_18 * a - 1.291_485_5 * b;
    let (l, m, s) = (l_ * l_ * l_, m_ * m_ * m_, s_ * s_ * s_);
    (
        4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_93 * s,
        -1.268_438 * l + 2.609_757_4 * m - 0.341_319_4 * s,
        -0.004_196_086_3 * l - 0.703_418_6 * m + 1.707_614_7 * s,
    )
}

fn in_srgb_gamut(c: &Oklch<f32>) -> bool {
    let (r, g, b) = oklch_to_lin_srgb(c);
    [r, g, b].iter().all(|&v| (0.0..=1.0).contains(&v))
}

/// Reduce chroma until the color fits the sRGB gamut, keeping lightness
/// and hue exact. Channel-wise clipping (the alternative) shifts hue and
/// flattens highlight detail; chroma reduction does neither.
fn gamut_clamp(c: Oklch<f32>) -> Oklch<f32> {
    if in_srgb_gamut(&c) {
        return c;
    }
    let (mut lo, mut hi) = (0.0f32, c.chroma);
    for _ in 0..16 {
        let mid = (lo + hi) / 2.0;
        if in_srgb_gamut(&Oklch { chroma: mid, ..c }) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    Oklch { chroma: lo, ..c }
}

fn hue_to_ab(chroma: f32, hue: OklabHue<f32>) -> (f32, f32) {
    let r = hue.into_radians();
    (chroma * r.cos(), chroma * r.sin())
}

fn hue_dist(a: OklabHue<f32>, b: OklabHue<f32>) -> f32 {
    let diff = (a.into_degrees() - b.into_degrees()).abs() % 360.0;
    if diff > 180.0 {
        360.0 - diff
    } else {
        diff
    }
}

fn oklch_dist(a: &Oklch<f32>, b: &Oklch<f32>) -> f32 {
    let (aa, ab) = hue_to_ab(a.chroma, a.hue);
    let (ba, bb) = hue_to_ab(b.chroma, b.hue);
    let dl = a.l - b.l;
    ((dl * dl) + (aa - ba).powi(2) + (ab - bb).powi(2)).sqrt()
}

fn rgb_to_oklch(p: &Rgb<u8>) -> Oklch<f32> {
    let s = Srgb::new(
        p[0] as f32 / 255.0,
        p[1] as f32 / 255.0,
        p[2] as f32 / 255.0,
    );
    Oklch::from_color(s.into_linear())
}

fn oklch_to_rgb(c: &Oklch<f32>) -> Rgb<u8> {
    let linear: palette::LinSrgb<f32> = (*c).into_color();
    let s: Srgb<f32> = linear.into_encoding();
    Rgb([
        (s.red * 255.0).round().clamp(0.0, 255.0) as u8,
        (s.green * 255.0).round().clamp(0.0, 255.0) as u8,
        (s.blue * 255.0).round().clamp(0.0, 255.0) as u8,
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_hex() {
        let c = parse_hex("ff0000").unwrap();
        assert_eq!(c, [255, 0, 0]);
        let c = parse_hex("#00ff00").unwrap();
        assert_eq!(c, [0, 255, 0]);
    }

    #[test]
    fn test_rgb_oklch_roundtrip() {
        let orig = Rgb([100, 150, 200]);
        let oklch = rgb_to_oklch(&orig);
        let back = oklch_to_rgb(&oklch);
        let diff = (back[0] as i32 - orig[0] as i32).abs()
            + (back[1] as i32 - orig[1] as i32).abs()
            + (back[2] as i32 - orig[2] as i32).abs();
        assert!(diff < 10, "roundtrip should be close, diff={}", diff);
    }

    /// A blue-ish source palette mapped onto the Purple Haze theme
    /// slots — deliberately non-identity in lightness, hue, and chroma.
    fn shifted_mappings() -> Vec<(Oklch<f32>, Oklch<f32>)> {
        let pairs: [([u8; 3], [u8; 3]); 6] = [
            ([64, 128, 255], [168, 224, 0]),    // primary -> lime
            ([240, 240, 240], [12, 14, 0]),     // on_primary
            ([30, 30, 36], [0, 0, 0]),          // surface
            ([200, 200, 210], [173, 155, 187]), // on_surface
            ([60, 50, 80], [31, 14, 43]),       // surface_variant
            ([150, 140, 170], [152, 120, 192]), // on_surface_variant
        ];
        pairs
            .iter()
            .map(|(s, t)| (rgb_to_oklch(&Rgb(*s)), rgb_to_oklch(&Rgb(*t))))
            .collect()
    }

    fn channel_diff(a: Rgb<u8>, b: Rgb<u8>) -> i32 {
        (0..3).map(|i| (a[i] as i32 - b[i] as i32).abs()).sum()
    }

    #[test]
    fn identity_mappings_are_near_identity() {
        // Source palette == target palette (an already-on-palette
        // image): every delta is zero, so the transfer must not
        // re-grade the image at all.
        let theme = NoctaliaTheme {
            primary: [168, 224, 0],
            on_primary: [12, 14, 0],
            surface: [0, 0, 0],
            on_surface: [173, 155, 187],
            surface_variant: [31, 14, 43],
            on_surface_variant: [152, 120, 192],
            error: [255, 60, 78],
        };
        let mappings: Vec<(Oklch<f32>, Oklch<f32>)> = theme
            .palette()
            .iter()
            .map(|c| {
                let o = rgb_to_oklch(&Rgb(*c));
                (o, o)
            })
            .collect();
        let pixels = [
            [0, 0, 0],
            [255, 255, 255],
            [128, 128, 128],
            [192, 192, 200], // silver
            [168, 224, 0],   // lime inlay
            [90, 40, 140],   // purple filigree
            [40, 160, 60],   // green filigree
            [200, 60, 40],
            [30, 30, 34],
        ];
        for p in pixels {
            let out = transfer_pixel(rgb_to_oklch(&Rgb(p)), &mappings);
            assert!(
                channel_diff(out, Rgb(p)) <= 6,
                "identity transfer moved {:?} to {:?}",
                p,
                out.0
            );
        }
    }

    #[test]
    fn lightness_is_never_reassigned() {
        // The headline property: whatever the palette mapping does to
        // hue and chroma, a pixel's own lightness comes through.
        let mappings = shifted_mappings();
        let pixels = [
            [8, 8, 10],
            [24, 22, 30],
            [60, 58, 66],
            [110, 108, 118],
            [168, 224, 0],
            [200, 200, 208],
            [238, 240, 244],
            [120, 40, 30],
            [30, 90, 160],
            [16, 120, 60],
        ];
        for p in pixels {
            let orig = rgb_to_oklch(&Rgb(p));
            let out = transfer_pixel(orig, &mappings);
            let out_l = rgb_to_oklch(&out).l;
            // Tolerance is u8 round-trip noise (worst on highly
            // saturated colors), not slack for re-grading: the old
            // absolute mapping moved lightness by 0.10+ on these.
            assert!(
                (out_l - orig.l).abs() <= 0.02,
                "lightness moved for {:?}: {} -> {}",
                p,
                orig.l,
                out_l
            );
        }
    }

    #[test]
    fn gray_ramp_stays_smooth_and_monotonic() {
        // A smooth ramp must not posterize: outputs stay monotonic in
        // lightness and keep (nearly) all of their distinct steps.
        let mappings = shifted_mappings();
        let steps = 64;
        let mut prev_l = -1.0f32;
        let mut distinct = std::collections::HashSet::new();
        for i in 0..steps {
            let v = (i as f32 / (steps - 1) as f32 * 255.0).round() as u8;
            let out = transfer_pixel(rgb_to_oklch(&Rgb([v, v, v])), &mappings);
            let l = rgb_to_oklch(&out).l;
            assert!(l >= prev_l - 0.005, "ramp not monotonic at step {}", i);
            prev_l = l;
            distinct.insert(out.0);
        }
        assert!(
            distinct.len() >= steps - 4,
            "ramp collapsed: only {} distinct outputs",
            distinct.len()
        );
    }

    #[test]
    fn gamut_check_sees_past_palette_clamping() {
        // This color's true linear red is about -0.064: far out of
        // gamut. palette's own conversion clamps that to 0 and would
        // call it in-gamut; the clamp must not be fooled.
        let c = Oklch {
            l: 0.5035,
            chroma: 0.1708,
            hue: OklabHue::from_degrees(162.0),
        };
        assert!(!in_srgb_gamut(&c));
        let clamped = gamut_clamp(c);
        assert!(in_srgb_gamut(&clamped));
        assert!(clamped.chroma < c.chroma);
        assert!((clamped.l - c.l).abs() < 1e-6);
    }

    #[test]
    fn anchor_pixel_adopts_target_hue_at_its_own_lightness() {
        let mappings = shifted_mappings();
        let (src, tgt) = mappings[0]; // blue primary -> lime primary
        let out = transfer_pixel(src, &mappings);
        let out_oklch = rgb_to_oklch(&out);
        let dh = signed_hue_delta_deg(out_oklch.hue, tgt.hue).abs();
        assert!(dh < 8.0, "hue should land on target, off by {} deg", dh);
        assert!(
            (out_oklch.l - src.l).abs() <= 0.01,
            "anchor lightness must stay the source's, not the target's"
        );
    }
}
