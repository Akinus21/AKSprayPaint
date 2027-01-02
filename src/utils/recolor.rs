//! Palette-to-palette recolor.
//!
//! The method, end to end:
//!
//! 1. **Extract the source palette from the image itself.** The image
//!    is clustered in Oklab (weighted k-means over a quantized color
//!    histogram of a downscaled copy), giving its own dominant colors
//!    with weights — its darks, lights, neutrals, and saturated accents
//!    as they actually are, not a scheme generated from it. Neutral
//!    and chromatic colors are clustered *separately*, with the
//!    cluster budget split by the square root of each group's pixel
//!    share: neutrals vary along essentially one axis (lightness) and
//!    need few centers, while a single mass-weighted clustering spends
//!    nearly the whole palette re-describing the dominant background
//!    shades and leaves the image's actual scheme colors — often a
//!    small share of pixels, in thin features a 256px extraction
//!    averages into the ground — with coarse, muted centroids that
//!    represent nothing in the image faithfully.
//! 2. **Assign each source color to a theme *slot* by role.** The
//!    mapping is mediated by the scheme's named slots (primary,
//!    surface, error, …), not by raw color distance: a source cluster
//!    is assigned to the slot whose color *in the anchor theme* it
//!    most closely aligns with, and the recolor paints it with the
//!    *target* theme's color for that same slot. On a theme switch
//!    the anchor is the outgoing theme and the target the incoming
//!    one, so roles carry across the switch — a color that held the
//!    primary role keeps it, in the new theme's primary. (For a cold
//!    start the anchor and target are the same theme.) Assignment
//!    cost is the role-ordered closeness of step 2's history:
//!    lightness (structure) dominates, chroma difference is next, hue
//!    proximity breaks ties. Assignment is two-sided by chroma class:
//!    near-neutral sources are only assigned to the theme's own
//!    low-chroma slots, so grays and silvers land on theme neutrals,
//!    never on a saturated accent — and scheme (non-neutral) sources
//!    are only assigned to slots with real chroma, never to a
//!    near-neutral text slot whose hue is an accident of its tint.
//!    And assignment respects *prominence correspondence*: a slot's
//!    role has a prominence in the scheme (the primary and surface
//!    families are major; secondary/tertiary are accents; the error
//!    family is minor — it exists to signal errors, a rare accent),
//!    and a minor slot may only ever receive a genuinely minor
//!    picture color — minor in share *and* near-neutral. A dominant
//!    picture color landing on error is wrong no matter how close
//!    the raw distance is: under Gruvbox, v0.0.143 painted the
//!    emblem's purple filigree — one of the picture's major
//!    colors — with the theme's error red, simply because error
//!    was the closest chromatic slot at its lightness. And share
//!    alone is not the measure: the emblem's inlay is 0.43% of the
//!    pixels but its highest-chroma, signature color, and a
//!    share-only gate let it take error under Eldritch, Noctalia
//!    and Rosé Pine — the same wrong, one size down.
//! 3. **Relight the paired theme color to the source color's
//!    lightness**, along the theme color's own hue, with the theme
//!    color's own chroma (reduced only to fit the sRGB gamut at that
//!    lightness). The anchor target is a genuine theme color — hue
//!    *and* saturation register are the theme's — but at the source's
//!    tonal position, so the palette swap cannot re-grade the image.
//! 4. **Remap every pixel through the anchors continuously.** A
//!    pixel's rendered color *is* its anchor's target color — the
//!    theme's hue and the theme's chroma — at the pixel's own
//!    lightness. What survives of the pixel's own color is only a
//!    residue: OFFSET_RESIDUE (a fifth) of its chroma-plane offset
//!    from the anchor, rotated into the target's hue frame, which
//!    carries the fine texture (engraving shading, skin modeling)
//!    without carrying the source's color identity. A pixel is
//!    mapped by the responsibility-weighted blend of the anchors'
//!    candidate colors — every candidate is a complete recolor of
//!    the pixel, so the blend interpolates between full recolors,
//!    and its smoothness keeps gradients gradients: no
//!    nearest-anchor snapping, no banding. (Carrying the offset at
//!    full size, as v0.0.143–0.0.144 did, preserved each pixel's
//!    chroma excess over its muted centroid and added it to the
//!    target — populations kept the source's saturation register
//!    and stopped halfway in hue; and the most saturated pixels,
//!    whose nearest anchors are often near-neutral centroids,
//!    received translation-only candidates that were near-identity.
//!    Measured in the Phase 1 distributions of the Eldritch switch:
//!    the fix is in the transfer, not the pairing.)
//! 5. **Extremes are pinned — within a mode.** Synthetic
//!    black→black and white→white anchors keep near-black
//!    near-black and near-white near-white, whatever the theme's
//!    darkest and lightest slots are. On a re-grade the pins are
//!    dropped (see `build_anchors`): an identity extreme has no
//!    meaning in the new grade, and the picture's own extreme
//!    clusters carry their tails through the remap — a vignette
//!    tail follows the field, a specular tail follows the ink,
//!    each in its own role. (Pinned, the vignette tore against
//!    the re-graded field into a ragged mid-gray band; re-anchored
//!    to the lightest target, the white pin cliffed against the
//!    ink anchor and speckled the rim.)
//! 6. **Mode flips re-grade.** Steps 3–4 preserve the image's tonal
//!    grade *within* a mode: a dark wallpaper recolored into another
//!    dark theme stays dark, as it should. But when the incoming
//!    theme's mode disagrees with the image's own — a dark wallpaper
//!    under a light theme — preserving lightness is precisely the
//!    bug: the accents adopt the light palette while the picture
//!    itself stays dark, a dark image wearing light-theme colors.
//!    On a flip, designated anchors stop relighting and take their
//!    slot's theme color outright — hue, chroma *and* lightness —
//!    so the field lands on the theme's field lightness and the
//!    linework on its ink lightness: the picture is redrawn in the
//!    incoming scheme's tonal design, not just its hues. Shading
//!    survives through the transfer's lightness remap (see
//!    `remap_lightness`): each pixel's offset from its anchor is
//!    carried across, compressed toward whichever extreme the
//!    anchor moved to, never expanded, never sign-flipped — a
//!    highlight stays a highlight, a shadow stays a shadow, on the
//!    new ground. How much of the picture re-grades depends on the
//!    image kind: a graphic/emblem image (flat color masses, tight
//!    clusters) re-grades in full — every slot is a designed color
//!    and the scheme is self-consistent, and a graphic's clusters
//!    are its regions, so redrawing them redraws the picture. A
//!    photograph does not re-grade under `auto`: its clusters are
//!    not regions — the field-slot centers thread through the
//!    subject — so even a field-only lift bleeds the new ground
//!    across faces (measured; see `regrade_plan`). `field` and
//!    `full` remain available as explicit user choices for a photo
//!    whose owner wants the lift anyway. The kind is measured, not
//!    guessed (see `cluster_tightness`), and the `Regrade` setting
//!    lets the user override the measurement or switch re-grading
//!    off entirely. Assignment
//!    has a matching flip case: when the *anchor* theme's mode
//!    disagrees with the image's (a cold start under the incoming
//!    theme, with no outgoing snapshot), lightness-first pairing
//!    would hand the dark field to a dark *ink* slot — the pairing
//!    itself encodes the old grade — so the assignment cost
//!    mirrors cluster lightness around the anchor's ground–ink
//!    axis and the field pairs with the field slot by role (see
//!    `assign_slots_mirrored`). The stateful resolver decides when
//!    that applies; direct assignment never mirrors. And on a
//!    re-grade the picture's ground is ONE color: field-role
//!    anchors take the theme's canonical ground (the surface
//!    slot) outright, even when assigned to surface_variant —
//!    the surface/surface_variant step is a UI container
//!    distinction, and a ground split across both slots lets
//!    neighboring field anchors land on two different outright
//!    colors whose responsibility-blend geography mottles the
//!    new ground. Among dark targets the drift is invisible; on
//!    a light ground it reads as blotches. The tonal separation
//!    between field clusters survives as shading through the
//!    remap, not as two grounds.
//! 7. **Accents anchor to the palette.** Step 3's relight treats
//!    every slot alike, but an accent slot is an *identity* color:
//!    its lightness is part of what it is. Relighting an accent
//!    to the source cluster's lightness strands it off the
//!    palette's value — the emblem's lime, drawn at the source's
//!    own tonal position, rendered as a pale sage at the
//!    cluster's lightness with the accent's chroma spread thin
//!    over pixels brighter still, instead of the palette's vivid
//!    #A8E000. So for a graphic (whose clusters are regions),
//!    accent-role anchors take their slot's theme color outright
//!    in ANY mode — hue, chroma and lightness — and each pixel's
//!    shading offset carries across through the same remap the
//!    re-grade uses, compressed toward the headroom. Structural
//!    colors (field and line roles) keep the relight rule: their
//!    job is the picture's tonal structure, not an identity. The
//!    anchoring reaches only genuinely chromatic colors (see
//!    ACCENT_ANCHOR_MIN_CHROMA): a tinted neutral that happens
//!    to sit on an accent slot is a structural tone in the
//!    picture whatever its slot, and keeps the relight rule. A
//!    photograph's accents are not exempted — its clusters are
//!    not regions, so nothing in it anchors outright within a
//!    mode, the same protection as step 6's.
//!    Anchoring reaches every accent family the theme carries:
//!    a scheme is a three-color structure — a background, an
//!    accent, and a secondary accent — and the secondary (and
//!    tertiary) slots are assignment targets and anchoring
//!    slots on the same terms as the primary whenever the
//!    theme source provides them. When it does not, the
//!    picture's second accent family has nowhere to land but
//!    the structural slots, and its depth is crushed to
//!    theirs: the emblem's violet filigree, a designed color
//!    of the source art, relit through surface_variant at
//!    C 0.058 while its lime sibling anchored at C 0.212 —
//!    one accent amplified, the other extinguished, and the
//!    theme's own purple (#8A4FB0 in Purple Haze) nowhere in
//!    the render at all. And an anchored accent must survive
//!    the transfer, not just the anchor table: the
//!    responsibility blend averages an identity anchor's
//!    candidate against the structural candidates around it,
//!    whose chroma vectors are small and can point against
//!    the accent's, so the accent's gradient shell rendered
//!    at a third of the anchor's chroma. The transfer
//!    therefore defends an identity anchor's chroma with a
//!    floor following the square root of its responsibility
//!    (see IDENTITY_DEFEND_SHARE) — the accent pops in its
//!    own place, in proportion to its governance there, and
//!    the blend's smoothness survives everywhere else. The
//!    defense is scoped to dark targets: the light branch
//!    (step 8) is accepted as it stands, and light targets
//!    take the same treatment as their own follow-on rather
//!    than as a side effect of this fix.
//! 8. **The transform branches on the target's mode.** Steps 6–7
//!    are the dark path, and they stand as they are: a flip into
//!    a dark theme takes slot colors outright, and dark renders
//!    are the reference behaviour. A flip into a LIGHT theme is
//!    a different problem and takes a different pipeline. The
//!    outright rule fails there because slot lightness is
//!    mode-relative in a way the assignment cannot see: a slot
//!    that is an ink under the outgoing dark theme can be the
//!    ground itself under the incoming light one (Gruvbox
//!    Light's on_primary IS its surface color — text on an olive
//!    primary is cream), so linework parked on it takes the
//!    ground's color outright and the picture's internal
//!    contrast vanishes — silver detail on cream, the artwork
//!    bleached to its accent stroke. The light path therefore
//!    works ground-first, in the order the eye does: **the
//!    ground is fixed first** (the theme's canonical surface,
//!    taken outright by every field anchor — the one-ground
//!    rule, now the foundation rather than an exception), and
//!    **every other anchor is placed relative to that known
//!    ground**: its lightness is its own source contrast — its
//!    offset from the picture's own ground — restated against
//!    the new ground, scaled by the ratio of the target's
//!    ground-to-ink span to the source's contrast span, never
//!    expanded, monotone in source lightness so no two clusters
//!    cross or collapse (see `light_flip_directives`). Hue and
//!    chroma still come from the cluster's slot; only lightness
//!    is placed. Accents keep their identity when the palette
//!    itself separates them from the ground at least as much as
//!    the source separated them from its ground; an accent the
//!    palette holds too close to the ground is placed at its
//!    required separation instead. And a cluster with no hue
//!    identity of its own that assignment parked on an accent
//!    slot takes the ink family's hue at its placed lightness —
//!    a structural tone keeps a structural color, so a tinted
//!    shadow cannot wash a light ground with the accent. The
//!    branch is the target's mode, judged from the scheme
//!    itself (step 6's ground/ink reading): dark targets never
//!    enter this path, and neither do photographs under `auto`
//!    (they do not re-grade at all) or the `field` treatment
//!    (a ground lift only — the detail was never re-graded).
//!
//! Failure modes this design replaces: absolute anchor mapping
//! (v0.0.139) reassigned each pixel's lightness *from the palette*,
//! crushing shadow texture and blowing highlights; the delta transfer
//! that followed it (v0.0.140) preserved lightness by barely moving
//! hue at all — a tint, not a recolor. v0.0.141–0.0.142 paired the
//! right slots but still read as a tint on real wallpapers: extraction
//! averaged thin saturated features into muted centroids, target
//! chroma was clamped to a ratio of the *source's* chroma so the
//! theme's saturation register was never adopted, and the blended
//! displacement field averaged each real move against near-zero
//! deltas from the background anchors. Here the colors fully change
//! *and* the lightness structure survives, because what is preserved
//! is each pixel's position within its region, not a frozen hue or a
//! palette-imposed brightness.
//!
//! When the image's scheme already matches the theme, every anchor
//! pairs with a near-identical color and the result is near-identity,
//! as it should be.

use image::{Rgb, RgbImage};
use palette::{FromColor, IntoColor, Oklab, OklabHue, Oklch, Srgb};

use akspraypaint::NoctaliaTheme;

/// Number of dominant colors extracted from the source image.
const PALETTE_COLORS: usize = 16;
/// Extraction works on a copy downscaled to at most this many pixels
/// on its long edge — clustering does not need full resolution. Kept
/// high enough that thin saturated features (engraved strokes, wires,
/// stems) survive the downscale as colors of their own instead of
/// being averaged into the ground behind them.
const EXTRACT_MAX_DIM: u32 = 512;
/// Histogram bins below this chroma are clustered as neutrals,
/// separately from the chromatic bins (see the module docs, step 1).
const NEUTRAL_SPLIT_CHROMA: f32 = 0.025;
/// The chromatic group always gets at least this many centers when it
/// holds at least MIN_CHROMATIC_SHARE of the image — a small vivid
/// logo on a neutral field is still the image's scheme.
const MIN_CHROMATIC_CLUSTERS: usize = 3;
const MIN_CHROMATIC_SHARE: f32 = 0.001;
/// Oklab histogram quantization for clustering (bins per unit).
const HISTOGRAM_BIN_SCALE: f32 = 48.0;
const KMEANS_MAX_ITERS: usize = 100;

/// A source color counts as neutral below this chroma, and may then
/// only pair with a theme color below NEUTRAL_TARGET_CHROMA.
const NEUTRAL_SOURCE_CHROMA: f32 = 0.03;
const NEUTRAL_TARGET_CHROMA: f32 = 0.09;

/// A non-neutral (scheme) source color may only pair with a theme
/// color at or above this chroma — the theme's own scheme colors,
/// never a near-neutral "on_" text slot. A text slot's hue is an
/// accident of its tint: pairing a saturated cluster with it either
/// strands the cluster in its foreign hue family (when the tint
/// happens to share that family) or hands it a nonsense target on the
/// far side of the color wheel that the displacement field dilutes
/// into a half-move. Measured on v0.0.141: the emblem's green filigree
/// paired with Purple Haze's green-tinted on_primary and moved 8.6° —
/// it stayed green under a theme with no green in it.
const CHROMATIC_TARGET_CHROMA: f32 = 0.04;

/// In mirrored (cross-mode) pairing, a source color is only
/// *forced* onto the theme's chromatic slots at or above this
/// chroma — a color with a hue identity of its own. Below it a
/// source is a tinted neutral and pairs by role (see
/// `assign_slot`).
const MIRRORED_FORCE_CHROMATIC_CHROMA: f32 = 0.06;

/// Accent anchoring (step 7) applies only to a source color at
/// or above this chroma — the same genuine-chroma bar as the
/// mirrored pairing gate, and for the same reason: below it a
/// color is a tinted neutral, a whisper of hue over a structural
/// tone, with no identity of its own to anchor. A tinted shadow
/// that the chroma-class gate forced onto an accent slot (a
/// scheme with no dark chromatic structural slot leaves it
/// nowhere else to go) must keep the relight rule: anchored, it
/// would take the accent's full lightness, and sitting within
/// blend radius of the field anchor it drags the whole ground
/// to the accent with it (measured: the emblem's C 0.038 shadow
/// under Gruvbox turned the field olive). The picture's real
/// accents — the inlay at C 0.12–0.13 — clear the bar easily.
const ACCENT_ANCHOR_MIN_CHROMA: f32 = 0.06;

/// Pairing cost weights: lightness first (structure/role), chroma
/// second, hue only as a gated tiebreak.
const COST_W_LIGHTNESS: f32 = 1.0;
const COST_W_CHROMA: f32 = 0.5;
const COST_W_HUE: f32 = 0.3;

/// The hue-family window for the color-bearing accent slots
/// (primary, secondary, tertiary), in degrees. The pairing cost
/// is lightness-led with hue as a tiebreak, which is right for
/// structural slots — but an accent slot is a hue identity: when
/// a theme carries more than one accent, a chromatic cluster
/// whose hue belongs to one accent's family must not be handed
/// to another accent merely because its lightness sits closer
/// (measured: the emblem's mid-green cluster under Gruvbox,
/// whose pink secondary is lightness-near and 132° of hue away,
/// took the secondary and rendered pink). So when any major
/// accent slot is within this window of a chromatic cluster's
/// hue, the out-of-family accent slots are gated out of the
/// strict competition — they remain reachable through the
/// relaxed fallback, so a picture whose colors belong to no
/// accent family still lands its signature on an accent by
/// cost, exactly as before. With a single-accent theme the
/// gate can never fire (the one accent is either in-family or
/// nothing is), so seven-slot schemes pair exactly as they
/// always have.
const ACCENT_HUE_FAMILY_DEG: f32 = 60.0;

/// Chroma at or above which a cluster counts as a color-bearing
/// accent candidate for the primary rescue (see rescue_primary):
/// comfortably above the neutral bar, below the chroma of a
/// typical foreign accent family (the cityscape's cyan measures
/// 0.105–0.13 in Oklch).
const ACCENT_RESCUE_MIN_CHROMA: f32 = 0.08;

/// Chroma at or above which a cluster on an accent slot counts
/// as a rescued family's shaded tail (see rescue_primary):
/// below the candidacy bar — a tail cluster could not carry
/// the accent alone — but above the neutral boundary, so what
/// is claimed is still a color, not a tinted gray.
const ACCENT_RESCUE_TAIL_CHROMA: f32 = 0.05;

/// The primary counts as present in a picture only when major
/// clusters carrying it reach this share. Below it, the primary
/// is a token — a small cluster that took the slot on cost and
/// whose color the anchor blend then averages away (the Hong
/// Kong skyline's 1.7% blue cluster, measured live 2027-01-01:
/// assigned to the primary, invisible in the render).
const PRIMARY_PRESENCE_SHARE: f32 = 0.03;

/// Hue distance (degrees) at which two source families count as
/// distinct accent families for the primary rescue: the rescued
/// family must sit at least this far from the family that owns
/// the theme's secondary, so the rescue separates families
/// instead of splitting one.
const ACCENT_FAMILY_DISTINCT_DEG: f32 = 40.0;

/// Prominence correspondence, the load-bearing constraint on slot
/// assignment: a *minor* slot (the error family — a rare signal
/// accent in a scheme) may only receive a genuinely minor picture
/// color. "Genuinely minor" is measured on two axes, and a color
/// must be minor on BOTH:
///
/// - Share: below MINOR_SLOT_MAX_SHARE of the image. At or above
///   1% of pixels a color is a real participant in the picture's
///   scheme (the emblem's filigree colors run 2–3% each); below it,
///   it may be a mere detail. This was the original gate, and it is
///   what keeps a dominant picture color off error.
/// - Chroma: below NEUTRAL_SOURCE_CHROMA — near-neutral, the same
///   boundary the extraction and the chroma-class gate use. A
///   saturated color is a deliberate participant in the picture's
///   scheme at ANY share: the emblem's inlay is 0.43% of the pixels
///   but the highest-chroma color in the image, its signature
///   accent. Share alone called it minor, and under anchors whose
///   error sits at its lightness (Eldritch, Noctalia, Rosé Pine) it
///   took error and rendered in the salmon signal register —
///   the same wrongness as the Gruvbox purple case, one size down.
///   Above the neutral boundary a color has a hue identity of its
///   own; error may not overwrite it, however few pixels it covers.
///
/// What remains eligible for a minor slot is a near-neutral speck
/// of negligible share — a color with no register of its own to
/// violate (and the chroma-class gate already keeps neutrals off
/// saturated slots whenever the scheme offers a neutral target, so
/// in practice error retires from painting picture content at all;
/// it stays reachable only through the relaxation fallback below,
/// for degenerate schemes that offer a cluster nothing else). The
/// gate is one-directional: a minor picture color may still take a
/// major slot when it aligns best there.
const MINOR_SLOT_MAX_SHARE: f32 = 0.01;

/// A slot's prominence in the scheme, from its role family. Major:
/// the primary and surface families — the scheme's structural
/// colors and main accent. Accent: the secondary and tertiary
/// families. Minor: the error family. Defined by role name, so it
/// holds for any scheme that names its slots the matugen way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SlotTier {
    Major,
    Accent,
    Minor,
}

fn slot_tier(name: &str) -> SlotTier {
    if name.starts_with("error") || name.starts_with("on_error") {
        SlotTier::Minor
    } else if name.starts_with("secondary")
        || name.starts_with("tertiary")
        || name.starts_with("on_secondary")
        || name.starts_with("on_tertiary")
    {
        SlotTier::Accent
    } else {
        SlotTier::Major
    }
}

/// The fraction of a pixel's chroma-plane offset from its anchor
/// that survives the transfer, rotated into the target's hue frame.
/// Everything else about the pixel's color is the target's: hue and
/// chroma are adopted, not nudged toward. The residue exists only
/// to keep intra-cluster variation — the fine chroma texture of an
/// engraving, the modeling of a face — from flattening into a
/// single flat color per cluster; at a fifth of its original size
/// it reads as shading, not as the source color. (v0.0.143–0.0.144
/// carried the offset at full size, scaled by the anchors' chroma
/// ratio: measured on the Purple Haze -> Eldritch switch, the
/// purple population's rendered chroma was the target's *plus* its
/// own preserved excess — 0.056 against a 0.038 target — and its
/// hue stopped halfway to the target. The centroid moved; the
/// color didn't.)
const OFFSET_RESIDUE: f32 = 0.2;

/// Texture suppression on a re-grade. A pixel's offset from its
/// anchor — its lightness shading and its chroma residue — is
/// texture designed for the source ground: brushed noise that is
/// subtle on a near-black field reads as dirt at the same Oklab
/// amplitude on a pale one, and anchor-responsibility noise
/// between anchors whose targets a flip has pulled far apart
/// becomes visible mottle. The farther an anchor's lightness
/// moved, the less of the source texture survives its transfer:
/// keep = (1 - TEXTURE_SUPPRESS_PER_MOVE * move), floored at
/// TEXTURE_KEEP_MIN. Within a mode every target is relit to its
/// source, the move is zero, and the keep is exactly 1 — the
/// legacy transfer is untouched.
const TEXTURE_SUPPRESS_PER_MOVE: f32 = 1.15;
const TEXTURE_KEEP_MIN: f32 = 0.12;

/// Responsibility field shape: weight = 1 / (dist² + FIELD_RADIUS²)^SHARPNESS.
const FIELD_RADIUS: f32 = 0.04;
const FIELD_SHARPNESS: f32 = 2.0;

/// The responsibility share at which an identity anchor (see
/// `Anchor::identity`) starts defending its chroma in the blend.
/// The defense is a floor, not a takeover: the blended chroma
/// may not fall below the square root of the anchor's share,
/// times its candidate's chroma. Vector averaging is why a
/// floor is needed at all — the lavender line family's chroma
/// vector points ~180° from the lime's, so a pixel in the
/// accent's gradient shell averages to a chroma far below its
/// accent share (measured on the emblem's inlay shell:
/// candidate C 0.212, blended C 0.067). The square root is the
/// perceptual shape of the rule: chroma reads compressively,
/// and in a real shell the accent's responsibility is diffuse
/// (a fifth to a half, spread over the neighbouring structural
/// anchors), so a linear floor sits below the blend's own
/// result and defends nothing — the emblem's shell rendered
/// C 0.106 against the anchor's 0.212 under a linear floor,
/// barely above the undefended 0.097 at viewing size. At a
/// fifth governance the root floor is ~45% of the candidate's
/// chroma; at outright governance it is all of it. Hue and
/// lightness stay the blend's own — only the magnitude is
/// restored, and only ever upward, so the blend's smoothness
/// survives. Below the gate the anchor is a whisper among the
/// structural anchors and the blend stands: that is the
/// accent's gradient dying out into the ground, as it should.
/// (A takeover rule — the candidate used outright above a
/// threshold — was considered and rejected: the shell is a
/// gradient, and a step from full accent to blend mid-gradient
/// would draw a contour line across the accent's own shading.)
const IDENTITY_DEFEND_SHARE: f32 = 0.15;

const EPSILON: f32 = 1e-6;

/// A scheme's mode, read off the scheme itself: the surface slot is
/// the ground and the on_surface slot is the ink on it, so whichever
/// is lighter states the mode — no settings file, no metadata.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeMode {
    Dark,
    Light,
}

/// The mode of a theme, from its own ground/ink pair.
pub fn theme_mode(theme: &NoctaliaTheme) -> ThemeMode {
    let ground = rgb_to_oklab(&Rgb(theme.surface)).l;
    let ink = rgb_to_oklab(&Rgb(theme.on_surface)).l;
    if ground > ink {
        ThemeMode::Light
    } else {
        ThemeMode::Dark
    }
}

/// The image's own mode: the lightness of its middle pixel mass
/// (the weight-median cluster lightness). The field dominates any
/// real wallpaper's mass, so the median sits on the field's side of
/// the axis; a lone mid-tone has no field, but it also has no
/// linework whose roles could invert, and the median still states
/// its grade honestly.
pub fn image_mode(clusters: &[PaletteColor]) -> ThemeMode {
    if clusters.is_empty() {
        return ThemeMode::Dark;
    }
    let mut by_l: Vec<&PaletteColor> = clusters.iter().collect();
    by_l.sort_by(|a, b| a.lab.l.partial_cmp(&b.lab.l).unwrap());
    let total: f32 = by_l.iter().map(|c| c.weight).sum();
    let mut acc = 0.0f32;
    let mut median = by_l[by_l.len() - 1].lab.l;
    for c in &by_l {
        acc += c.weight;
        if acc >= total * 0.5 {
            median = c.lab.l;
            break;
        }
    }
    if median >= 0.5 {
        ThemeMode::Light
    } else {
        ThemeMode::Dark
    }
}

/// What kind of image this is, for re-grading: a graphic/emblem
/// image is built from flat color masses and can be redrawn in a
/// flipped scheme wholesale; a photograph's continuous tones may
/// only re-grade at the field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageKind {
    Graphic,
    Photo,
}

/// How mode-flip re-grading engages (step 6 of the module docs).
/// `Auto` measures the image kind: graphics re-grade in full,
/// photographs not at all (their clusters are not regions; see
/// `regrade_plan`). `Full` and `FieldOnly` force a treatment for
/// any image; `Off` is the legacy behavior — lightness is always
/// preserved, whatever the modes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Regrade {
    Auto,
    Full,
    FieldOnly,
    Off,
}

/// A slot's tonal role, by name (the same role-by-name principle as
/// `slot_tier`): the surface family is the picture's ground, the
/// on_ family is the ink drawn on a ground or container, and the
/// remaining slots (primary, the secondary/tertiary and error
/// families) are accents — identity colors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SlotRole {
    Field,
    Line,
    Accent,
}

fn slot_role(name: &str) -> SlotRole {
    if name == "surface" || name == "surface_variant" {
        SlotRole::Field
    } else if name.starts_with("error") || name.starts_with("on_error") {
        SlotRole::Accent
    } else if name.starts_with("on_") {
        SlotRole::Line
    } else {
        SlotRole::Accent
    }
}

/// Histogram bins within this Oklab distance of their cluster
/// center count as *on* the color — the flatness measure behind
/// the graphic/photo distinction.
const TIGHTNESS_RADIUS: f32 = 0.03;
/// An image is graphic when at least this share of its pixels sit
/// on a cluster color. Calibrated on Gabriel's real inputs
/// (measured 2026-12-31, extraction bins vs centers): the emblem
/// wallpaper 0.906 and the emblem alone 0.818, against photographs
/// at 0.557 and 0.478 — the threshold sits in the empty band
/// between the two families, biased toward the photo side, because
/// the failure directions are asymmetric: a graphic misread as a
/// photo merely under-grades (visible, and the user can force
/// `full`), while a photo misread as a graphic is re-graded in
/// full and stops reading as a photograph.
const GRAPHIC_TIGHTNESS_MIN: f32 = 0.70;

/// The share of the image's pixels whose histogram bin sits within
/// TIGHTNESS_RADIUS of a cluster center — how much of the picture
/// is flat color mass, as opposed to continuous tone spread
/// between centers.
pub fn cluster_tightness(input: &RgbImage, clusters: &[PaletteColor]) -> f32 {
    if clusters.is_empty() {
        return 0.0;
    }
    let bins = histogram_bins(input);
    let total: f64 = bins.iter().map(|(_, n)| n).sum();
    if total <= 0.0 {
        return 0.0;
    }
    let r2 = TIGHTNESS_RADIUS * TIGHTNESS_RADIUS;
    let tight: f64 = bins
        .iter()
        .filter(|(p, _)| {
            clusters
                .iter()
                .map(|c| oklab_dist2(p, &c.lab))
                .fold(f32::MAX, f32::min)
                <= r2
        })
        .map(|(_, n)| n)
        .sum();
    (tight / total) as f32
}

/// Classify an image as graphic or photographic by cluster
/// tightness (see GRAPHIC_TIGHTNESS_MIN for the calibration).
pub fn image_kind(input: &RgbImage, clusters: &[PaletteColor]) -> ImageKind {
    if cluster_tightness(input, clusters) >= GRAPHIC_TIGHTNESS_MIN {
        ImageKind::Graphic
    } else {
        ImageKind::Photo
    }
}

/// Carry a pixel's lightness from its anchor's source lightness to
/// its anchor's target lightness. The anchor point itself lands
/// exactly on the target; offsets keep their sign and are scaled
/// by the headroom ratio in their direction, capped at 1 — shading
/// is preserved or compressed toward the extreme the anchor moved
/// to, never expanded (a dark field's ±0.05 vignette must not
/// become a light field's ±0.35 gradient) and never reflected (a
/// lit surface stays lit from the same side). When source and
/// target lightness coincide — every same-mode recolor, where the
/// target was relit to the source — the map is the identity, so
/// this one function serves both the legacy transfer and the
/// re-grade.
fn remap_lightness(p_l: f32, src_l: f32, tgt_l: f32) -> f32 {
    let d = p_l - src_l;
    let slope = if d >= 0.0 {
        if src_l >= 1.0 - EPSILON {
            1.0
        } else {
            ((1.0 - tgt_l) / (1.0 - src_l)).min(1.0)
        }
    } else if src_l <= EPSILON {
        1.0
    } else {
        (tgt_l / src_l).min(1.0)
    };
    (tgt_l + d * slope).clamp(0.0, 1.0)
}

#[derive(Debug, Clone, Copy)]
pub struct PaletteColor {
    pub lab: Oklab<f32>,
    pub weight: f32,
}

/// Recolor an image into a theme, assigning its colors to the
/// theme's own slots (cold start: anchor and target are the same
/// theme — see the module docs, step 2).
pub fn recolor_wallpaper(input: &RgbImage, theme: &NoctaliaTheme, verbose: bool) -> RgbImage {
    let clusters = extract_source_palette(input);
    let assignments = assign_slots(&clusters, theme);
    recolor_with_assignments(input, &clusters, &assignments, theme, verbose)
}

/// Recolor an image whose clusters were assigned to slots against
/// an *anchor* theme, painting each cluster with the *target*
/// theme's color for its assigned slot. This is Gabriel's switch
/// step: extract, map to the (outgoing) theme's slots, map the new
/// theme's colors to the same slots, recolor in the same places.
/// Legacy transfer rules: lightness is always preserved (no
/// re-grading, whatever the modes).
pub fn recolor_with_assignments(
    input: &RgbImage,
    clusters: &[PaletteColor],
    assignments: &[String],
    target: &NoctaliaTheme,
    verbose: bool,
) -> RgbImage {
    recolor_with_assignments_graded(input, clusters, assignments, target, Regrade::Off, verbose)
}

/// As `recolor_with_assignments`, with the re-grading rules
/// under the given setting (steps 6–8 of the module docs): on a
/// mode flip the anchors the setting designates re-grade — into
/// a dark theme by taking their slot colors outright, into a
/// light theme by ground-first placement — and within a mode a
/// graphic's accent-role anchors anchor to the palette's accent
/// values.
pub fn recolor_with_assignments_graded(
    input: &RgbImage,
    clusters: &[PaletteColor],
    assignments: &[String],
    target: &NoctaliaTheme,
    regrade: Regrade,
    verbose: bool,
) -> RgbImage {
    let (plan, flipped) = regrade_plan(input, clusters, assignments, target, regrade, verbose);
    let anchors = build_anchors(clusters, assignments, target, &plan, flipped, verbose);

    let (width, height) = input.dimensions();
    let mut output = RgbImage::new(width, height);

    for (x, y, pixel) in input.enumerate_pixels() {
        let orig = rgb_to_oklab(pixel);
        output.put_pixel(x, y, transfer_pixel(orig, &anchors));
    }

    output
}

/// What one anchor does with its slot's theme color, decided by
/// `regrade_plan`:
///
/// - `Relight`: the legacy rule — the theme color's hue and chroma
///   at the source cluster's lightness (step 3).
/// - `Outright`: the theme color verbatim — hue, chroma *and*
///   lightness (the re-grade of step 6, the accent anchoring of
///   step 7, and the light path's ground).
/// - `Placed(l)`: the light path only (step 8) — the slot's hue
///   and chroma at a lightness *placed relative to the target's
///   ground*, computed from the source cluster's own contrast
///   against the source ground.
#[derive(Debug, Clone, Copy, PartialEq)]
enum AnchorDirective {
    Relight,
    Outright,
    Placed(f32),
}

/// Decide, per cluster, what its anchor does with the slot's theme
/// color under the given setting, and whether a genuine mode-flip
/// re-grade is in effect (the pin rule in `build_anchors` keys on
/// the flip, not on outright anchors as such). The rules:
///
/// - **Dark target, or no flip**: steps 6–7 as they always were —
///   on a flip to a dark theme every designated anchor takes its
///   slot color outright; within a mode only a graphic's accents
///   anchor outright.
/// - **Light target, flipped picture**: the light path (step 8) —
///   the ground is fixed first and every other anchor is placed
///   relative to it (`light_flip_directives`).
///
/// `Off` opts out of every rule (its contract is literal:
/// lightness is always preserved); `FieldOnly` is a flip
/// treatment and adds no accent anchoring of its own.
fn regrade_plan(
    input: &RgbImage,
    clusters: &[PaletteColor],
    assignments: &[String],
    target: &NoctaliaTheme,
    regrade: Regrade,
    verbose: bool,
) -> (Vec<AnchorDirective>, bool) {
    let none = vec![AnchorDirective::Relight; clusters.len()];
    if regrade == Regrade::Off {
        return (none, false);
    }
    let img_mode = image_mode(clusters);
    let th_mode = theme_mode(target);
    if img_mode == th_mode {
        // No flip: the relight rule stands for structural colors,
        // but a graphic's accents anchor to the palette (step 7).
        // A photograph's clusters are not regions, so its accents
        // keep the relight rule like everything else in it.
        if regrade != Regrade::FieldOnly && image_kind(input, clusters) == ImageKind::Graphic {
            let plan: Vec<AnchorDirective> = assignments
                .iter()
                .zip(clusters.iter())
                .map(|(slot, cluster)| {
                    if slot_role(slot) == SlotRole::Accent
                        && Oklch::from_color(cluster.lab).chroma >= ACCENT_ANCHOR_MIN_CHROMA
                    {
                        AnchorDirective::Outright
                    } else {
                        AnchorDirective::Relight
                    }
                })
                .collect();
            if verbose {
                eprintln!(
                    "regrade: image {:?}, theme {:?} — same mode; accent anchoring \
                     ({} of {} anchors take their slot colors outright)",
                    img_mode,
                    th_mode,
                    plan.iter()
                        .filter(|&&d| d == AnchorDirective::Outright)
                        .count(),
                    plan.len()
                );
            }
            return (plan, false);
        }
        if verbose {
            eprintln!(
                "regrade: image {:?}, theme {:?} — same mode, no re-grade",
                img_mode, th_mode
            );
        }
        return (none, false);
    }
    // Under Auto a photograph does not re-grade at all. The
    // field-only treatment was tried first and measured on a real
    // photo (the Dec 31 calibration set): in cluster space a
    // photo's field-slot clusters are not its background — the
    // same centers thread through the subject (skin highlights,
    // eyes, clothing), so lifting them bleeds the new ground
    // across faces and the picture solarizes. Cluster space is
    // not region space; there is no slot subset that isolates a
    // photo's background. A graphic's clusters ARE its regions,
    // which is why full re-grading is safe there and only there.
    // FieldOnly remains as the explicit user choice for a photo
    // whose owner wants the background lift anyway.
    let field_only = match regrade {
        Regrade::Full => false,
        Regrade::FieldOnly => true,
        Regrade::Auto => {
            if image_kind(input, clusters) == ImageKind::Photo {
                if verbose {
                    eprintln!(
                        "regrade: image {:?}, theme {:?} — mode flip, but the image is \
                         photographic; auto leaves photographs ungraded (force with \
                         --regrade field/full)",
                        img_mode, th_mode
                    );
                }
                return (none, false);
            }
            false
        }
        Regrade::Off => unreachable!(),
    };
    if !field_only && th_mode == ThemeMode::Light {
        // The light path (step 8): a full re-grade into a light
        // theme is ground-first placement, not outright slot
        // colors. FieldOnly keeps the legacy treatment — it is a
        // ground lift only, the detail was never re-graded.
        let plan = light_flip_directives(clusters, assignments, target);
        if verbose {
            eprintln!(
                "regrade: image {:?}, theme {:?} — mode flip; light path \
                 (ground first, {} anchors placed relative to it, {} outright)",
                img_mode,
                th_mode,
                plan.iter()
                    .filter(|d| matches!(d, AnchorDirective::Placed(_)))
                    .count(),
                plan.iter()
                    .filter(|&&d| d == AnchorDirective::Outright)
                    .count(),
            );
        }
        return (plan, true);
    }
    let plan: Vec<AnchorDirective> = assignments
        .iter()
        .map(|slot| {
            if !field_only || slot_role(slot) == SlotRole::Field {
                AnchorDirective::Outright
            } else {
                AnchorDirective::Relight
            }
        })
        .collect();
    if verbose {
        eprintln!(
            "regrade: image {:?}, theme {:?} — mode flip; {} ({} of {} anchors re-grade)",
            img_mode,
            th_mode,
            if field_only {
                "field slots only"
            } else {
                "full"
            },
            plan.iter()
                .filter(|&&d| d == AnchorDirective::Outright)
                .count(),
            plan.len()
        );
    }
    (plan, true)
}

/// The light path's plan (step 8 of the module docs): place every
/// anchor relative to the target's ground, which is fixed first.
///
/// The ground is the theme's canonical surface color, taken
/// outright by every field-role anchor (the one-ground rule). The
/// source ground is read from the picture's mass, not its
/// slots: the heaviest field-role cluster when it carries real
/// mass (at least half the dominant cluster's weight), otherwise
/// the dominant cluster itself. It must NOT be read off the
/// field-role clusters unconditionally: assignment is free to
/// park the dominant mass on a non-field slot (under Gruvbox's
/// dark anchor the emblem's field sits on on_primary, whose
/// dark-theme color is a dark neutral), and the only field-role
/// clusters may be minor mid-tones — taking one of those as the
/// source ground inverts the placement and the real field lands
/// above the new ground, bleached to white.
/// Every other cluster's placement is its own contrast restated
/// against the new ground:
///
///     placed_L = ground_L − (source_L − source_ground_L) × scale
///     scale    = min(1, (ground_L − ink_L) / max_detail_offset)
///
/// where ink_L is the target's on_surface lightness and
/// max_detail_offset is the largest source offset from the source
/// ground among non-field clusters. The scale is derived from the
/// source's own contrast span and the target's own ground-to-ink
/// span: separation is preserved or compressed toward the ink,
/// never expanded, and the map is monotone in source lightness,
/// so clusters cannot cross or collapse onto each other — the
/// fine detail a hair above the source ground lands a hair below
/// the new one, at the same scaled distance the picture itself
/// drew. Hue and chroma still come from the cluster's slot (in
/// `build_anchors`); only lightness is placed.
///
/// Accent-role clusters with a genuine hue identity keep the
/// palette's color outright when the palette itself separates
/// that color from the ground at least as much as the source
/// separated the cluster from its ground — identity is the
/// palette's to give when it gives enough contrast. When it
/// doesn't (a bright accent slot hovering just off a light
/// ground), the accent is placed at its required separation with
/// the slot's hue and chroma: placement is ground-relative, not
/// source-absolute.
fn light_flip_directives(
    clusters: &[PaletteColor],
    assignments: &[String],
    target: &NoctaliaTheme,
) -> Vec<AnchorDirective> {
    let ground_tgt = rgb_to_oklab(&Rgb(target.surface)).l;
    let ink_tgt = rgb_to_oklab(&Rgb(target.on_surface)).l;

    // The picture's own ground (see the doc comment above): the
    // heaviest field-role cluster when it carries real mass (at
    // least half the dominant cluster's weight — the assignment
    // found the field and the field is substantial); otherwise
    // the dominant mass itself, whatever slot it holds.
    let w_max = clusters.iter().map(|c| c.weight).fold(0.0f32, f32::max);
    let ground_src = clusters
        .iter()
        .zip(assignments.iter())
        .filter(|(c, slot)| slot_role(slot) == SlotRole::Field && c.weight >= 0.5 * w_max)
        .max_by(|(a, _), (b, _)| a.weight.partial_cmp(&b.weight).unwrap())
        .map(|(c, _)| c.lab.l)
        .unwrap_or_else(|| {
            clusters
                .iter()
                .max_by(|a, b| a.weight.partial_cmp(&b.weight).unwrap())
                .map(|c| c.lab.l)
                .unwrap_or(0.0)
        });

    let max_d = clusters
        .iter()
        .zip(assignments.iter())
        .filter(|(_, slot)| slot_role(slot) != SlotRole::Field)
        .map(|(c, _)| c.lab.l - ground_src)
        .fold(0.0f32, f32::max);
    let scale = if max_d > EPSILON {
        ((ground_tgt - ink_tgt) / max_d).min(1.0)
    } else {
        0.0
    };
    let placed = |src_l: f32| (ground_tgt - (src_l - ground_src) * scale).clamp(0.0, 1.0);

    clusters
        .iter()
        .zip(assignments.iter())
        .map(|(cluster, slot)| {
            let role = slot_role(slot);
            if role == SlotRole::Field {
                return AnchorDirective::Outright;
            }
            let chroma = Oklch::from_color(cluster.lab).chroma;
            if role == SlotRole::Accent && chroma >= ACCENT_ANCHOR_MIN_CHROMA {
                // Identity accent: the palette's color stands if
                // it separates from the ground at least as much
                // as the source separated this cluster from its
                // ground (same side of the ground included);
                // otherwise the accent is placed at the required
                // separation with the slot's hue and chroma.
                let slot_l = target
                    .slot_rgb(slot)
                    .map(|rgb| rgb_to_oklab(&Rgb(rgb)).l)
                    .unwrap_or(ink_tgt);
                let need = (cluster.lab.l - ground_src) * scale;
                let have = ground_tgt - slot_l;
                let outright = if need >= 0.0 {
                    have >= need
                } else {
                    have <= need
                };
                if outright {
                    return AnchorDirective::Outright;
                }
                return AnchorDirective::Placed(placed(cluster.lab.l));
            }
            AnchorDirective::Placed(placed(cluster.lab.l))
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Source palette extraction: weighted k-means in Oklab
// ---------------------------------------------------------------------------

/// Deterministic RNG (xorshift64*) so extraction — and therefore the
/// recolor, and the cache keyed on its output — is reproducible.
struct Rng(u64);

impl Rng {
    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn next_f32(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / (1u64 << 24) as f32
    }
}

/// The image's quantized Oklab histogram: bin centers (the mean
/// color of each bin's pixels) with pixel counts, in deterministic
/// order. Extraction clusters these bins, and the graphic/photo
/// classification measures the image against the same bins, so
/// both must come from one binning.
fn histogram_bins(input: &RgbImage) -> Vec<(Oklab<f32>, f64)> {
    let (w, h) = input.dimensions();
    let small = if w.max(h) > EXTRACT_MAX_DIM {
        let scale = EXTRACT_MAX_DIM as f32 / w.max(h) as f32;
        let nw = ((w as f32 * scale).round() as u32).max(1);
        let nh = ((h as f32 * scale).round() as u32).max(1);
        image::imageops::resize(input, nw, nh, image::imageops::FilterType::Triangle)
    } else {
        input.clone()
    };

    // Quantized Oklab histogram: bin -> (sum L, sum a, sum b, count).
    // BTreeMap keeps iteration order deterministic.
    let mut bins: std::collections::BTreeMap<(i32, i32, i32), (f64, f64, f64, u64)> =
        std::collections::BTreeMap::new();
    for pixel in small.pixels() {
        let lab = rgb_to_oklab(pixel);
        let key = (
            (lab.l * HISTOGRAM_BIN_SCALE).round() as i32,
            (lab.a * HISTOGRAM_BIN_SCALE).round() as i32,
            (lab.b * HISTOGRAM_BIN_SCALE).round() as i32,
        );
        let e = bins.entry(key).or_insert((0.0, 0.0, 0.0, 0));
        e.0 += lab.l as f64;
        e.1 += lab.a as f64;
        e.2 += lab.b as f64;
        e.3 += 1;
    }
    bins.values()
        .map(|&(sl, sa, sb, n)| {
            let n = n as f64;
            (
                Oklab {
                    l: (sl / n) as f32,
                    a: (sa / n) as f32,
                    b: (sb / n) as f32,
                },
                n,
            )
        })
        .collect()
}

pub fn extract_source_palette(input: &RgbImage) -> Vec<PaletteColor> {
    let bins = histogram_bins(input);
    if bins.is_empty() {
        return Vec::new();
    }

    let pts: Vec<Oklab<f32>> = bins.iter().map(|(p, _)| *p).collect();
    let wts: Vec<f64> = bins.iter().map(|(_, n)| *n).collect();
    let total: f64 = wts.iter().sum();

    // Split the histogram into neutrals and chromatics and cluster
    // each group on its own budget. A single mass-weighted clustering
    // spends its centers where the pixels are — on a photographic or
    // illustrated wallpaper that is the background, described several
    // times over at slightly different shades — and the colors the
    // recolor exists to move end up as one or two averaged centroids.
    // Neutrals vary along lightness alone and need few centers;
    // chromatic colors vary in three dimensions and get the rest.
    // Budgets split by the square root of pixel share (a compromise
    // between pure mass proportionality, which starves the scheme
    // colors, and an even split, which would waste half the palette
    // re-describing a near-uniform ground).
    let chroma_of = |p: &Oklab<f32>| (p.a * p.a + p.b * p.b).sqrt();
    let (mut n_pts, mut n_wts, mut c_pts, mut c_wts) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for (p, w) in pts.iter().zip(&wts) {
        if chroma_of(p) < NEUTRAL_SPLIT_CHROMA {
            n_pts.push(*p);
            n_wts.push(*w);
        } else {
            c_pts.push(*p);
            c_wts.push(*w);
        }
    }
    let n_share = n_wts.iter().sum::<f64>() / total;
    let c_share = 1.0 - n_share;

    let (k_n, k_c) = if c_pts.is_empty() {
        (PALETTE_COLORS, 0)
    } else if n_pts.is_empty() {
        (0, PALETTE_COLORS)
    } else {
        let kc = (PALETTE_COLORS as f64 * c_share.sqrt() / (c_share.sqrt() + n_share.sqrt()))
            .round() as usize;
        let kc = if c_share >= MIN_CHROMATIC_SHARE as f64 {
            kc.clamp(MIN_CHROMATIC_CLUSTERS, PALETTE_COLORS - 2)
        } else {
            kc.min(PALETTE_COLORS - 2)
        };
        (PALETTE_COLORS - kc, kc)
    };

    let mut palette: Vec<PaletteColor> = Vec::new();
    for (lab, w) in cluster_group(&n_pts, &n_wts, k_n, 0x853c_49e6_748f_ea9b) {
        palette.push(PaletteColor {
            lab,
            weight: (w / total) as f32,
        });
    }
    for (lab, w) in cluster_group(&c_pts, &c_wts, k_c, 0x9e37_79b9_7f4a_7c15) {
        palette.push(PaletteColor {
            lab,
            weight: (w / total) as f32,
        });
    }
    palette.sort_by(|a, b| b.weight.partial_cmp(&a.weight).unwrap());
    palette
}

/// Weighted k-means (k-means++ seeding + Lloyd's iterations) over one
/// group of histogram bins. Returns (center, raw bin weight) pairs.
fn cluster_group(pts: &[Oklab<f32>], wts: &[f64], k: usize, seed: u64) -> Vec<(Oklab<f32>, f64)> {
    let k = k.min(pts.len());
    if k == 0 {
        return Vec::new();
    }
    let mut rng = Rng(seed);

    // k-means++ seeding, weighted by bin counts.
    let pick_weighted = |rng: &mut Rng, weights: &[f64]| -> usize {
        let sum: f64 = weights.iter().sum();
        let mut roll = rng.next_f32() as f64 * sum;
        for (i, w) in weights.iter().enumerate() {
            roll -= w;
            if roll <= 0.0 {
                return i;
            }
        }
        weights.len() - 1
    };

    let mut centers: Vec<Oklab<f32>> = Vec::with_capacity(k);
    let first = pick_weighted(&mut rng, wts);
    centers.push(pts[first]);
    let mut d2: Vec<f64> = pts
        .iter()
        .map(|p| oklab_dist2(p, &pts[first]) as f64)
        .collect();
    while centers.len() < k {
        let probs: Vec<f64> = d2.iter().zip(wts).map(|(d, w)| d * w).collect();
        if probs.iter().sum::<f64>() <= 0.0 {
            break;
        }
        let idx = pick_weighted(&mut rng, &probs);
        centers.push(pts[idx]);
        for (i, p) in pts.iter().enumerate() {
            d2[i] = d2[i].min(oklab_dist2(p, &pts[idx]) as f64);
        }
    }

    // Lloyd's iterations, weighted.
    let mut cluster_weight = vec![0f64; centers.len()];
    for _ in 0..KMEANS_MAX_ITERS {
        let mut sums = vec![(0f64, 0f64, 0f64, 0f64); centers.len()];
        for (p, w) in pts.iter().zip(wts) {
            let mut best = 0usize;
            let mut best_d = f32::MAX;
            for (j, c) in centers.iter().enumerate() {
                let d = oklab_dist2(p, c);
                if d < best_d {
                    best_d = d;
                    best = j;
                }
            }
            let s = &mut sums[best];
            s.0 += p.l as f64 * w;
            s.1 += p.a as f64 * w;
            s.2 += p.b as f64 * w;
            s.3 += w;
        }
        let mut max_shift = 0f32;
        for (j, s) in sums.iter().enumerate() {
            cluster_weight[j] = s.3;
            if s.3 > 0.0 {
                let new = Oklab {
                    l: (s.0 / s.3) as f32,
                    a: (s.1 / s.3) as f32,
                    b: (s.2 / s.3) as f32,
                };
                max_shift = max_shift.max(oklab_dist2(&new, &centers[j]).sqrt());
                centers[j] = new;
            }
        }
        if max_shift < 1e-5 {
            break;
        }
    }

    centers
        .into_iter()
        .zip(&cluster_weight)
        .filter(|&(_, &w)| w > 0.0)
        .map(|(lab, &w)| (lab, w))
        .collect()
}

fn oklab_dist2(a: &Oklab<f32>, b: &Oklab<f32>) -> f32 {
    let dl = a.l - b.l;
    let da = a.a - b.a;
    let db = a.b - b.b;
    dl * dl + da * da + db * db
}

// ---------------------------------------------------------------------------
// Pairing and anchor construction
// ---------------------------------------------------------------------------

/// The theme's slots as assignment targets, in canonical slot order.
fn theme_targets(theme: &NoctaliaTheme) -> Vec<(&'static str, Oklch<f32>)> {
    theme
        .slots()
        .into_iter()
        .map(|(name, rgb)| (name, rgb_to_oklch(&Rgb(rgb))))
        .collect()
}

/// Assign every extracted cluster to a slot of the anchor theme.
/// Returns one slot name per cluster, in cluster order. The slot map
/// this produces is a property of the picture and the anchor theme;
/// the caller may cache it and repaint with any other theme's colors
/// for the same slots.
pub fn assign_slots(clusters: &[PaletteColor], anchor: &NoctaliaTheme) -> Vec<String> {
    assign_slots_mirrored(clusters, anchor, false)
}

/// Assign clusters to the anchor theme's slots, optionally with
/// the lightness term mirrored. Mirroring applies when the image's
/// mode disagrees with the anchor theme's mode (the stateful
/// resolver decides; see `slotmap::resolve`): the cluster's
/// lightness is reflected around the anchor's ground–ink axis —
/// L(surface) + L(on_surface) — before costs are compared, so the
/// picture's dark field is cost-closest to the anchor's *field*
/// slot rather than to whichever ink slot happens to sit at its
/// lightness. Without it, a cold start under an opposite-mode
/// theme pairs roles by raw lightness and encodes the old grade
/// into the slot map itself, where no painting rule can undo it.
/// The reflection is clamped to the anchor's own ground–ink
/// range: a source field darker than anything in the anchor maps
/// to the anchor's ground exactly, not past it — the anchor has
/// no roles beyond its own ground and ink (unclamped, the emblem's
/// field overshoots to L 1.0 and pairs with on_primary, a sibling
/// light-neutral, instead of with surface). Chroma and hue terms
/// are unmirrored — only the tonal axis inverts in a mode flip.
pub fn assign_slots_mirrored(
    clusters: &[PaletteColor],
    anchor: &NoctaliaTheme,
    mirror: bool,
) -> Vec<String> {
    let targets = theme_targets(anchor);
    let axis = if mirror {
        let ground = rgb_to_oklab(&Rgb(anchor.surface)).l;
        let ink = rgb_to_oklab(&Rgb(anchor.on_surface)).l;
        Some((ground + ink, ground.min(ink), ground.max(ink)))
    } else {
        None
    };
    let mut assigned: Vec<String> = clusters
        .iter()
        .map(|c| targets[assign_slot(c, &targets, axis)].0.to_string())
        .collect();
    rescue_primary(clusters, &targets, &mut assigned);
    assigned
}

/// The accent guarantee: the theme's primary is its signature
/// accent, and a picture with a second accent family must show
/// it. Cost assignment alone cannot promise that: lightness
/// dominates the cost, so a picture whose accent families both
/// sit nearer the theme's secondary hue than its primary (the
/// synthwave cityscape's cyan and the Hong Kong skyline's lit
/// blue towers under Purple Haze, both measured live 2027-01-01)
/// collapses both families into the purple slots and the
/// primary's share of the picture is zero or a token cluster —
/// the recolor reads as a one-hue tint of the theme instead of
/// the theme itself.
///
/// The rescue runs only when the primary is effectively absent
/// (its major-cluster share below PRIMARY_PRESENCE_SHARE; a
/// token cluster relit to the primary washes out in the anchor
/// blend and does not count). The family that legitimately owns
/// the secondary — the prominent chromatic family sitting on
/// the accent slots within the secondary's hue family — keeps
/// its slots. The most prominent remaining chromatic family
/// that is hue-distinct from that owner is reassigned to the
/// primary, as a family. Clusters on the ground slots are never
/// taken: a picture's field stays its field, however chromatic
/// (a blue sky is a ground, not an accent). A genuinely
/// one-family picture has no distinct second family and keeps
/// its natural mapping.
fn rescue_primary(
    clusters: &[PaletteColor],
    targets: &[(&'static str, Oklch<f32>)],
    assigned: &mut [String],
) {
    let Some((_, primary)) = targets.iter().find(|(n, _)| *n == "primary") else {
        return;
    };
    if primary.chroma < CHROMATIC_TARGET_CHROMA {
        return;
    }
    let primary_share: f32 = clusters
        .iter()
        .zip(assigned.iter())
        .filter(|(c, s)| s.as_str() == "primary" && c.weight >= MINOR_SLOT_MAX_SHARE)
        .map(|(c, _)| c.weight)
        .sum();
    if primary_share >= PRIMARY_PRESENCE_SHARE {
        return;
    }
    // The secondary's owner family: the chromatic cluster
    // sitting on an accent slot CLOSEST in hue to the secondary
    // itself — the slot's own family, as opposed to a second
    // family merely sharing the slot (two families can sit on
    // the secondary at once; the closer one owns it, the other
    // is the rescue's candidate). Its hue is the one a rescued
    // family must be distinct from.
    let owner_hue = targets
        .iter()
        .find(|(n, _)| *n == "secondary")
        .and_then(|(_, sec)| {
            clusters
                .iter()
                .zip(assigned.iter())
                .filter(|(c, s)| {
                    matches!(s.as_str(), "secondary" | "tertiary")
                        && Oklch::from_color(c.lab).chroma >= ACCENT_RESCUE_MIN_CHROMA
                        && hue_dist(Oklch::from_color(c.lab).hue, sec.hue) <= ACCENT_HUE_FAMILY_DEG
                })
                .min_by(|(a, _), (b, _)| {
                    let da = hue_dist(Oklch::from_color(a.lab).hue, sec.hue);
                    let db = hue_dist(Oklch::from_color(b.lab).hue, sec.hue);
                    da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
                })
                .map(|(c, _)| Oklch::from_color(c.lab).hue)
        });
    // Candidates: clearly chromatic clusters off the ground
    // slots, hue-distinct from the owner family.
    type Candidate = (usize, OklabHue<f32>, f32); // (index, hue, prominence)
    let mut candidates: Vec<Candidate> = Vec::new();
    for (i, c) in clusters.iter().enumerate() {
        let src = Oklch::from_color(c.lab);
        if src.chroma < ACCENT_RESCUE_MIN_CHROMA || assigned[i] == "primary" {
            continue;
        }
        if matches!(assigned[i].as_str(), "surface" | "surface_variant")
            || assigned[i].starts_with("surface_container")
        {
            continue;
        }
        if let Some(owner) = owner_hue {
            if hue_dist(src.hue, owner) < ACCENT_FAMILY_DISTINCT_DEG {
                continue;
            }
        }
        candidates.push((i, src.hue, c.weight * src.chroma));
    }
    let Some(&(win, win_hue, _)) = candidates
        .iter()
        .max_by(|a, b| a.2.partial_cmp(&b.2).unwrap_or(std::cmp::Ordering::Equal))
    else {
        return;
    };
    let mut family: Vec<usize> = candidates
        .iter()
        .filter(|(_, h, _)| hue_dist(*h, win_hue) <= ACCENT_HUE_FAMILY_DEG)
        .map(|(i, _, _)| *i)
        .collect();
    let family_weight: f32 = family.iter().map(|&i| clusters[i].weight).sum();
    if family_weight < 2.0 * MINOR_SLOT_MAX_SHARE && clusters[win].weight < MINOR_SLOT_MAX_SHARE {
        return;
    }
    // The family's shaded tail: clusters on the OTHER accent
    // slots inside the winner's hue window whose chroma falls
    // below the candidacy bar. They are not the accent — too
    // pale to carry it alone — but they are the family's own
    // shading: the synthwave cityscape's mid-tone cyan windows
    // (hue 238°, C 0.078, on the secondary) are the same family
    // as its rescued bright cores, and leaving them on the
    // secondary rendered the dim half of the family purple
    // while the bright half went lime (measured live
    // 2027-01-01: dim cyan pixels 87.5% purple, bright 95.7%
    // lime). The tail claim reaches only the accent slots: a
    // family's tail that fell to a ground slot stays the
    // ground's — that is the field's shading, and claiming it
    // would take the sky with it (the Hong Kong field, the
    // fjord).
    for (i, c) in clusters.iter().enumerate() {
        if family.contains(&i) || assigned[i] == "primary" {
            continue;
        }
        if !matches!(assigned[i].as_str(), "secondary" | "tertiary") {
            continue;
        }
        let src = Oklch::from_color(c.lab);
        if src.chroma < ACCENT_RESCUE_TAIL_CHROMA
            || hue_dist(src.hue, win_hue) > ACCENT_HUE_FAMILY_DEG
        {
            continue;
        }
        if let Some(owner) = owner_hue {
            if hue_dist(src.hue, owner) < ACCENT_FAMILY_DISTINCT_DEG {
                continue;
            }
        }
        family.push(i);
    }
    for i in family {
        assigned[i] = "primary".to_string();
    }
}

/// Assign one source cluster to its slot in the anchor theme, by
/// role-ordered closeness: lightness (structure) dominates, chroma
/// difference is next, hue proximity breaks ties. Two gates apply
/// before cost is even compared:
///
/// - Chroma class, two-sided: near-neutral sources only consider the
///   theme's low-chroma slots, so they land on theme neutrals;
///   scheme (non-neutral) sources only consider slots with real
///   chroma, so a dominant color is always carried to an actual
///   theme color — the distinction between a native scheme color
///   (which finds its near-identical slot and stays) and a foreign
///   one (which is moved into the theme's register) falls out of
///   the theme's own palette, not a special case.
/// - Prominence: a minor slot (the error family) is ineligible for
///   any cluster that is major on either prominence axis — at or
///   above MINOR_SLOT_MAX_SHARE of the image, or at or above
///   NEUTRAL_SOURCE_CHROMA (a saturated color is a scheme
///   participant at any share; see the constant's docs). The gate
///   relaxes only if it would leave the cluster with no slot at
///   all (a scheme whose only eligible slot is a minor one) —
///   prominence orders the scheme's roles, it does not strand a
///   color.
/// - Hue family: when the theme carries several accent slots and
///   one of them sits in a chromatic cluster's hue family, the
///   out-of-family accent slots are ineligible in the strict
///   competition (see ACCENT_HUE_FAMILY_DEG). Like prominence,
///   it relaxes through the same fallback rather than stranding
///   the cluster.
fn assign_slot(
    cluster: &PaletteColor,
    targets: &[(&'static str, Oklch<f32>)],
    mirror_axis: Option<(f32, f32, f32)>,
) -> usize {
    let src = Oklch::from_color(cluster.lab);
    let src_c = src.chroma;
    // The lightness the cost compares: the cluster's own, or its
    // reflection around the anchor's ground–ink axis when the
    // caller is pairing across a mode flip (see
    // assign_slots_mirrored). The gates below still judge the
    // cluster's real chroma — only the tonal position mirrors.
    let src_l = match mirror_axis {
        Some((axis, lo, hi)) => (axis - src.l).clamp(lo, hi),
        None => src.l,
    };
    // Across a mode flip (mirrored pairing) the forcing bar is
    // higher. A tinted neutral — a whisper of chroma over a
    // structural tone, C 0.03–0.05 — has no hue identity to
    // protect; its mirrored lightness lands on the field, and
    // barring it from the low-chroma field family on a chroma
    // technicality forces it onto a saturated slot, which the
    // re-grade then takes outright: a seventh of the emblem,
    // tinted-neutral shadow tones, painted vivid primary. Within
    // a grade the original bar stands — lightness-first pairing
    // is trustworthy there, and the gate's protection of genuine
    // scheme colors (the v0.0.141 filigree case) is calibrated
    // to it.
    let force_chromatic_at = if mirror_axis.is_some() {
        MIRRORED_FORCE_CHROMATIC_CHROMA
    } else {
        NEUTRAL_SOURCE_CHROMA
    };
    let neutral_only = src_c < NEUTRAL_SOURCE_CHROMA
        && targets
            .iter()
            .any(|(_, t)| t.chroma < NEUTRAL_TARGET_CHROMA);
    let chromatic_only = src_c >= force_chromatic_at
        && targets
            .iter()
            .any(|(_, t)| t.chroma >= CHROMATIC_TARGET_CHROMA);

    // Hue-family discipline for the accent slots (see
    // ACCENT_HUE_FAMILY_DEG): does any color-bearing accent sit
    // in this cluster's hue family? Computed once; the gate
    // itself is applied per-target alongside the minor gate.
    let major_accent_in_family = src_c >= NEUTRAL_SOURCE_CHROMA
        && targets.iter().any(|(name, t)| {
            matches!(*name, "primary" | "secondary" | "tertiary")
                && hue_dist(src.hue, t.hue) <= ACCENT_HUE_FAMILY_DEG
        });

    let mut best: Option<(usize, f32)> = None;
    let mut best_relaxed: Option<(usize, f32)> = None;
    for (i, (name, tgt)) in targets.iter().enumerate() {
        if neutral_only && tgt.chroma >= NEUTRAL_TARGET_CHROMA {
            continue;
        }
        if chromatic_only && tgt.chroma < CHROMATIC_TARGET_CHROMA {
            continue;
        }
        let dh = hue_dist(src.hue, tgt.hue) / 180.0;
        let gate = (src_c / 0.08).min(1.0) * (tgt.chroma / 0.08).min(1.0);
        let cost = COST_W_LIGHTNESS * (src_l - tgt.l).abs()
            + COST_W_CHROMA * (src_c - tgt.chroma).abs()
            + COST_W_HUE * dh * gate;
        if best_relaxed.is_none_or(|(_, c)| cost < c) {
            best_relaxed = Some((i, cost));
        }
        if slot_tier(name) == SlotTier::Minor
            && (cluster.weight >= MINOR_SLOT_MAX_SHARE || src_c >= NEUTRAL_SOURCE_CHROMA)
        {
            continue;
        }
        if major_accent_in_family
            && matches!(*name, "primary" | "secondary" | "tertiary")
            && hue_dist(src.hue, tgt.hue) > ACCENT_HUE_FAMILY_DEG
        {
            continue;
        }
        if best.is_none_or(|(_, c)| cost < c) {
            best = Some((i, cost));
        }
    }
    best.or(best_relaxed).map(|(i, _)| i).unwrap_or(0)
}

/// Move a theme color to the source anchor's lightness, along the
/// theme color's own hue, with the theme color's own chroma: the
/// anchor target is the theme color itself — its hue and its
/// saturation register — at the source's tonal position. Chroma is
/// reduced only by the gamut fit at that lightness. (Bounding the
/// target's chroma by a ratio of the source's, as v0.0.141–0.0.142
/// did, meant the theme's register was never adopted: measured on a
/// live render, whole color populations kept their source chroma to
/// within ±0.005 while their hues moved partway — a tint.)
fn relight_target(tgt: &Oklch<f32>, src: &PaletteColor) -> Oklab<f32> {
    let src_lch = Oklch::from_color(src.lab);
    let fitted = gamut_clamp(Oklch {
        l: src_lch.l,
        chroma: tgt.chroma,
        hue: tgt.hue,
    });
    Oklab::from_color(fitted)
}

/// One palette anchor: a source cluster color and the theme color
/// it maps to.
///
/// `rot` is the unit rotation (cos Δhue, sin Δhue) that carries a
/// pixel's chroma-plane offset from the source into the target's
/// hue frame. It is `None` when either side is near-neutral — hue
/// is meaningless at the neutral axis, so those anchors pass the
/// (residue-scaled) offset through unrotated.
#[derive(Debug, Clone, Copy)]
struct Anchor {
    src: Oklab<f32>,
    tgt: Oklab<f32>,
    rot: Option<(f32, f32)>,
    /// Fraction of a pixel's offset (lightness shading and
    /// chroma residue) that survives this anchor's transfer:
    /// 1 within a mode, suppressed on a re-grade in proportion
    /// to how far the anchor's lightness moved (see
    /// TEXTURE_SUPPRESS_PER_MOVE).
    keep: f32,
    /// An identity anchor: an accent-role anchor that took its
    /// slot's theme color outright under the within-mode
    /// anchoring rule (step 7). Its color is the palette's, not
    /// a position in the picture's tonal structure — but the
    /// responsibility blend averages its candidate against the
    /// structural anchors' candidates, whose chroma vectors are
    /// small and, for the lavender line family, nearly
    /// hue-opposite the lime, so the average cancels the very
    /// chroma the anchoring exists to deliver (measured on the
    /// emblem under Purple Haze at native resolution: the
    /// inlay's anchor is exactly #A8E000, but its pixel
    /// population rendered at C 0.137 against the anchor's
    /// 0.212, and the gradient shell at C 0.067). The transfer
    /// therefore defends an identity anchor's chroma with a
    /// floor proportional to its responsibility (see
    /// IDENTITY_DEFEND_SHARE). The flag is set only for
    /// same-mode anchoring into a dark theme — on a flip every
    /// designated anchor is outright, the grade itself is
    /// moving, and the blend is what keeps the re-grade's
    /// gradients gradients; and light targets are out of this
    /// fix's scope by decision (their own follow-on), so no
    /// light render changes here.
    identity: bool,
    /// A foreign anchor: the source cluster's hue sits outside
    /// its target's hue family (rotation past
    /// ACCENT_HUE_FAMILY_DEG). Computed in Anchor::new.
    foreign: bool,
    /// Paint this anchor's pixels by ROTATION instead of
    /// adoption (see candidate): the pixel's own color, its hue
    /// rotated by the anchor's rotation and its chroma scaled
    /// by the anchors' chroma ratio, at the pixel's own
    /// lightness. Adoption — every pixel takes the target's hue
    /// and chroma, a fifth of its variation surviving as
    /// residue — is the right paint for flat design, whose
    /// regions ARE palette colors; it is the wrong paint for a
    /// family with internal structure, where it flattens glow
    /// gradients into a slab at full chroma and washes modeled
    /// shading milky (the Hong Kong towers and the cityscape's
    /// horizon band under the adoption paint, judged live
    /// 2027-01-01; the rotation paint judged "MUCH better" on
    /// the same image). A foreign family is by definition one
    /// the palette does not contain, so its pixels keep their
    /// own relationships and only change register. Set only for
    /// same-mode anchoring into a dark theme, the identity
    /// envelope; in-family anchors adopt, as they always have.
    rotate_family: bool,
}

impl Anchor {
    fn new(src: Oklab<f32>, tgt: Oklab<f32>) -> Anchor {
        let s = Oklch::from_color(src);
        let t = Oklch::from_color(tgt);
        let rot = if s.chroma >= NEUTRAL_SOURCE_CHROMA && t.chroma >= NEUTRAL_SOURCE_CHROMA {
            let dtheta = (t.hue - s.hue).into_radians();
            Some((dtheta.cos(), dtheta.sin()))
        } else {
            None
        };
        let keep = (1.0 - TEXTURE_SUPPRESS_PER_MOVE * (tgt.l - src.l).abs()).max(TEXTURE_KEEP_MIN);
        let foreign = s.chroma >= NEUTRAL_SOURCE_CHROMA
            && t.chroma >= NEUTRAL_SOURCE_CHROMA
            && hue_dist(s.hue, t.hue) > ACCENT_HUE_FAMILY_DEG;
        Anchor {
            src,
            tgt,
            rot,
            keep,
            identity: false,
            foreign,
            rotate_family: false,
        }
    }

    /// This anchor's full recolor of one pixel: the target color
    /// itself, at the pixel's lightness carried across the
    /// anchor's lightness move (see `remap_lightness` — the
    /// identity when the target was relit to the source, a
    /// re-grade when it was taken outright), plus OFFSET_RESIDUE
    /// of the pixel's chroma-plane offset from the source,
    /// rotated into the target's hue frame. The pixel's hue and
    /// chroma *are* the target's; only a fifth of its variation
    /// around the anchor survives, as texture. A pixel sitting on
    /// the source maps to the target exactly.
    fn candidate(&self, p: &Oklab<f32>) -> Oklab<f32> {
        // The rotation paint for a foreign family (see the
        // field's docs): the pixel's own chroma vector, rotated
        // by the anchor's rotation and scaled by the anchors'
        // chroma ratio, at the pixel's own lightness. The
        // family's internal structure — which of its pixels are
        // vivid, which are glow, how its shading falls — is
        // carried across whole; only the register changes.
        if self.rotate_family {
            if let Some((c, s)) = self.rot {
                let src_c = Oklch::from_color(self.src).chroma;
                let tgt_c = Oklch::from_color(self.tgt).chroma;
                if src_c > EPSILON {
                    let k = tgt_c / src_c;
                    return Oklab {
                        l: p.l,
                        a: (c * p.a - s * p.b) * k,
                        b: (s * p.a + c * p.b) * k,
                    };
                }
            }
        }
        let da = p.a - self.src.a;
        let db = p.b - self.src.b;
        let (oa, ob) = match self.rot {
            Some((c, s)) => (
                OFFSET_RESIDUE * self.keep * (c * da - s * db),
                OFFSET_RESIDUE * self.keep * (s * da + c * db),
            ),
            None => (
                OFFSET_RESIDUE * self.keep * da,
                OFFSET_RESIDUE * self.keep * db,
            ),
        };
        // The pixel's lightness offset is pulled toward the
        // anchor by the same keep factor before the remap carries
        // it across: shading designed for the old ground arrives
        // muted on the new one (see TEXTURE_SUPPRESS_PER_MOVE).
        let shaded_l = self.src.l + (p.l - self.src.l) * self.keep;
        Oklab {
            l: remap_lightness(shaded_l, self.src.l, self.tgt.l),
            a: self.tgt.a + oa,
            b: self.tgt.b + ob,
        }
    }
}

fn build_anchors(
    clusters: &[PaletteColor],
    assignments: &[String],
    target_theme: &NoctaliaTheme,
    plan: &[AnchorDirective],
    flipped: bool,
    verbose: bool,
) -> Vec<Anchor> {
    let mut anchors: Vec<Anchor> = Vec::with_capacity(clusters.len() + 2);

    for (i, (cluster, slot)) in clusters.iter().zip(assignments.iter()).enumerate() {
        let src_lch = Oklch::from_color(cluster.lab);
        // An anchor the plan grades takes its slot's theme color
        // outright — its own lightness included (module docs,
        // steps 6–7); any other anchor relights the theme color
        // to the source's lightness, as always. One exception,
        // on a flip only: a re-grading FIELD anchor takes the
        // theme's canonical ground — the surface slot's color —
        // even when its assigned slot is surface_variant. A
        // picture has one ground; the surface/surface_variant
        // step is a UI container distinction, and a ground split
        // across both slots lets neighboring field anchors land
        // on two different outright colors whose blend geography
        // mottles the new ground (invisible among dark targets,
        // glaring on a light one). The assigned slot itself is
        // untouched — only the graded target unifies.
        let directive = plan.get(i).copied().unwrap_or(AnchorDirective::Relight);
        let graded = directive != AnchorDirective::Relight;
        let tgt_rgb = if graded && flipped && slot_role(slot) == SlotRole::Field {
            target_theme.surface
        } else {
            target_theme.slot_rgb(slot).unwrap_or(target_theme.primary)
        };
        let tgt = rgb_to_oklch(&Rgb(tgt_rgb));
        let target = match directive {
            AnchorDirective::Outright => Oklab::from_color(gamut_clamp(tgt)),
            AnchorDirective::Relight => relight_target(&tgt, cluster),
            AnchorDirective::Placed(l) => {
                // The light path (step 8): the slot's hue and
                // chroma at the lightness the ground-relative
                // placement computed. One exception: a cluster
                // with no hue identity of its own (below the
                // accent-anchoring chroma bar) that assignment
                // parked on an accent slot takes the theme's ink
                // hue and chroma instead — in the source it is a
                // structural tone, and the accent slot's saturated
                // color at ink depth would paint the picture's
                // shading with the accent (measured: the emblem's
                // tinted shadow cluster on Gruvbox's primary
                // washed the disc interior green on the light
                // switch). A structural tone keeps a structural
                // color, placed.
                let hc = if slot_role(slot) == SlotRole::Accent
                    && src_lch.chroma < ACCENT_ANCHOR_MIN_CHROMA
                {
                    rgb_to_oklch(&Rgb(target_theme.on_surface))
                } else {
                    tgt
                };
                Oklab::from_color(gamut_clamp(Oklch {
                    l,
                    chroma: hc.chroma,
                    hue: hc.hue,
                }))
            }
        };
        if verbose {
            eprintln!(
                "palette: w={:5.1}% L:{:.3} C:{:.3} H:{:.0}° -> {} ({} L:{:.3} C:{:.3} H:{:.0}°)",
                cluster.weight * 100.0,
                src_lch.l,
                src_lch.chroma,
                src_lch.hue.into_positive_degrees(),
                slot,
                if matches!(directive, AnchorDirective::Placed(_)) {
                    "ground-placed"
                } else if graded && flipped {
                    "re-graded"
                } else if graded {
                    "accent-anchored"
                } else {
                    "relit"
                },
                target.l,
                {
                    let t = Oklch::from_color(target);
                    t.chroma
                },
                Oklch::from_color(target).hue.into_positive_degrees(),
            );
        }
        let mut anchor = Anchor::new(cluster.lab, target);
        // Identity is a same-mode, dark-target property (see
        // the field's docs): the within-mode accent anchoring
        // of step 7 is the only unflipped producer of outright
        // anchors, and it is the case whose contract — the
        // pixel IS the palette color, shaded — the blend was
        // unmaking. The dark gate is deliberate scope, not a
        // property of the mechanism: the light branch is
        // accepted as it stands, and light targets get this
        // same treatment as their own follow-on, not as a
        // side effect of the dark fix.
        anchor.identity = !flipped
            && directive == AnchorDirective::Outright
            && slot_role(slot) == SlotRole::Accent
            && theme_mode(target_theme) == ThemeMode::Dark;
        // The rotation paint lives in the same envelope as the
        // identity defense (same mode, dark target) but is not
        // tied to the outright directive: a foreign family can
        // sit on a relit anchor (a photograph's accents relight),
        // and its structure needs the rotation either way.
        anchor.rotate_family =
            !flipped && anchor.foreign && theme_mode(target_theme) == ThemeMode::Dark;
        anchors.push(anchor);
    }

    // Pin the extremes — within a mode only. The pins are
    // identity anchors: black stays black, white stays white,
    // whatever the theme's darkest and lightest slots are. On a
    // re-grade they have no meaning: there is no identity extreme
    // in the new grade for them to stand for, and every target a
    // pin could take is wrong for the pixels it governs. Pinned
    // to black, a near-black vignette pixel — the *field,
    // shaded* — tears against its field anchor re-grading to the
    // new ground (the ragged gray band of the first light
    // renders); re-anchored to the lightest re-graded target, a
    // white pin paints the linework's specular highlights with
    // the field's color and cliffs against the ink anchor across
    // a few hundredths of lightness (a speckled rim). On a flip
    // the extreme clusters carry their own tails instead:
    // `remap_lightness` is monotone and slope-capped, so a
    // highlight above the ink cluster lands above the ink target
    // and a shadow below the field cluster lands below the field
    // target — each extreme stays in its own role, shaded.
    let black = Oklab {
        l: 0.0,
        a: 0.0,
        b: 0.0,
    };
    let white = Oklab {
        l: 1.0,
        a: 0.0,
        b: 0.0,
    };
    // The pins drop on a mode flip only. Accent anchoring within
    // a mode (step 7) also produces outright anchors, but there
    // the grade is unchanged and the identity extremes keep their
    // meaning: near-black stays near-black, near-white near-white.
    if !flipped {
        anchors.push(Anchor::new(black, black));
        anchors.push(Anchor::new(white, white));
    }
    anchors
}

// ---------------------------------------------------------------------------
// Transfer
// ---------------------------------------------------------------------------

/// Map one pixel through the anchors: the responsibility-weighted
/// blend of the anchors' candidate colors, responsibilities from a
/// smooth rational kernel over Oklab distance to each anchor's
/// source. Every candidate is a complete recolor of the pixel under
/// one anchor's transform, so the blend interpolates between full
/// recolors — it cannot average a real move away against another
/// anchor's near-zero displacement, the dilution that made the old
/// delta field read as a tint. The blend is smooth in the input
/// color, so gradients map to gradients.
///
/// One exception, for identity anchors (step 7's within-mode
/// accent anchoring): the blend may not cancel an identity
/// anchor's chroma below the share of it that the anchor's
/// responsibility represents (see IDENTITY_DEFEND_SHARE). An
/// identity color averaged against the structural candidates
/// around it is not a shaded version of the palette color — it
/// is a different, weaker color, and the picture's one
/// saturated region rendered as a tint of itself is the failure
/// the anchoring was built to end.
fn transfer_pixel(orig: Oklab<f32>, anchors: &[Anchor]) -> Rgb<u8> {
    // Anchors number at most PALETTE_COLORS clusters plus the
    // two extreme pins; the arrays are sized past that, and any
    // excess (impossible from extraction) is simply not blended.
    const MAX_ANCHORS: usize = 32;
    let mut weights = [0.0f32; MAX_ANCHORS];
    let mut candidates = [Oklab {
        l: 0.0,
        a: 0.0,
        b: 0.0,
    }; MAX_ANCHORS];
    let n = anchors.len().min(MAX_ANCHORS);
    let mut total_w = 0.0f32;
    let mut identity: Option<(usize, f32)> = None;

    for (i, anchor) in anchors.iter().take(n).enumerate() {
        let d2 = oklab_dist2(&orig, &anchor.src);
        let w = 1.0 / (d2 + FIELD_RADIUS * FIELD_RADIUS).powf(FIELD_SHARPNESS);
        weights[i] = w;
        candidates[i] = anchor.candidate(&orig);
        total_w += w;
        if anchor.identity && identity.is_none_or(|(_, bw)| w > bw) {
            identity = Some((i, w));
        }
    }

    if total_w <= EPSILON {
        return oklch_to_rgb(&gamut_clamp(Oklch::from_color(orig)));
    }

    let (mut l, mut a, mut b) = (0.0f32, 0.0f32, 0.0f32);
    for i in 0..n {
        let w = weights[i];
        l += w * candidates[i].l;
        a += w * candidates[i].a;
        b += w * candidates[i].b;
    }

    let mut out = Oklab {
        l: l / total_w,
        a: a / total_w,
        b: b / total_w,
    };

    // The identity defense: if the strongest identity anchor
    // holds a real share of this pixel (at or above the gate)
    // but the averaged chroma fell below that anchor's floor —
    // the square root of its share of its own candidate's
    // chroma; the opposition cancelled it — scale the blended
    // chroma vector back up to the floor. Hue and lightness
    // stay the blend's; only the magnitude is restored, and
    // only ever upward.
    if let Some((i, w)) = identity {
        let share = w / total_w;
        if share >= IDENTITY_DEFEND_SHARE {
            let cand = candidates[i];
            let cand_c = (cand.a * cand.a + cand.b * cand.b).sqrt();
            let floor = share.sqrt() * cand_c;
            let blend_c = (out.a * out.a + out.b * out.b).sqrt();
            if blend_c > EPSILON && blend_c < floor {
                let k = floor / blend_c;
                out.a *= k;
                out.b *= k;
            } else if blend_c <= EPSILON && cand_c > EPSILON {
                // The average cancelled to the neutral axis:
                // the hue is the candidates' to give, and the
                // identity anchor is the one that leads.
                out.a = cand.a / cand_c * floor;
                out.b = cand.b / cand_c * floor;
            }
        }
    }

    oklch_to_rgb(&gamut_clamp(Oklch::from_color(out)))
}

// ---------------------------------------------------------------------------
// Color conversion helpers
// ---------------------------------------------------------------------------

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

fn rgb_to_oklch(p: &Rgb<u8>) -> Oklch<f32> {
    Oklch::from_color(rgb_to_oklab(p))
}

fn rgb_to_oklab(p: &Rgb<u8>) -> Oklab<f32> {
    let s = Srgb::new(
        p[0] as f32 / 255.0,
        p[1] as f32 / 255.0,
        p[2] as f32 / 255.0,
    );
    Oklab::from_color(s.into_linear())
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

    /// Gabriel's Purple Haze (dark) — the scheme the Niello emblem is
    /// already painted in.
    fn purple_haze() -> NoctaliaTheme {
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

    /// Rosé Pine (dark), Noctalia's slot mapping.
    fn rose_pine() -> NoctaliaTheme {
        NoctaliaTheme {
            primary: [235, 188, 186],
            on_primary: [25, 23, 36],
            secondary: None,
            on_secondary: None,
            tertiary: None,
            on_tertiary: None,
            surface: [25, 23, 36],
            on_surface: [224, 222, 244],
            surface_variant: [38, 35, 58],
            on_surface_variant: [144, 140, 170],
            error: [235, 111, 146],
        }
    }

    /// The builtin "Noctalia" theme's slot values, as rendered into
    /// colors.json on Gabriel's desktop (Dec 23, 2026) — the palette
    /// his "purple and green did not change" screenshot was made with.
    fn builtin_noctalia() -> NoctaliaTheme {
        NoctaliaTheme {
            primary: [247, 233, 168],
            on_primary: [48, 44, 30],
            secondary: None,
            on_secondary: None,
            tertiary: None,
            on_tertiary: None,
            surface: [0, 0, 0],
            on_surface: [236, 233, 244],
            surface_variant: [14, 15, 43],
            on_surface_variant: [165, 167, 198],
            error: [237, 130, 150],
        }
    }

    fn block_image(colors: &[[u8; 3]], block: u32) -> RgbImage {
        let n = colors.len() as u32;
        let mut img = RgbImage::new(block * n, block);
        for (i, c) in colors.iter().enumerate() {
            for x in i as u32 * block..(i as u32 + 1) * block {
                for y in 0..block {
                    img.put_pixel(x, y, Rgb(*c));
                }
            }
        }
        img
    }

    fn center_pixel(img: &RgbImage, idx: u32, block: u32) -> Rgb<u8> {
        *img.get_pixel(idx * block + block / 2, block / 2)
    }

    fn channel_sum_diff(a: Rgb<u8>, b: Rgb<u8>) -> i32 {
        (0..3).map(|i| (a[i] as i32 - b[i] as i32).abs()).sum()
    }

    #[test]
    fn test_rgb_oklch_roundtrip() {
        let orig = Rgb([100, 150, 200]);
        let oklch = rgb_to_oklch(&orig);
        let back = oklch_to_rgb(&oklch);
        assert!(
            channel_sum_diff(back, orig) < 10,
            "roundtrip should be close, got {:?}",
            back.0
        );
    }

    #[test]
    fn extraction_is_deterministic_and_weighted() {
        // Four equal blocks: black, white, lime, purple.
        let img = block_image(
            &[[0, 0, 0], [255, 255, 255], [168, 224, 0], [107, 63, 160]],
            32,
        );
        let a = extract_source_palette(&img);
        let b = extract_source_palette(&img);
        assert_eq!(a.len(), b.len());
        for (x, y) in a.iter().zip(&b) {
            assert_eq!(x.lab, y.lab);
            assert_eq!(x.weight, y.weight);
        }
        // Four dominant colors, each near a quarter of the image.
        assert!(a.len() >= 4, "expected >= 4 clusters, got {}", a.len());
        let total: f32 = a.iter().map(|c| c.weight).sum();
        assert!((total - 1.0).abs() < 0.01);
        for c in a.iter().take(4) {
            assert!(
                (c.weight - 0.25).abs() < 0.06,
                "top cluster weight {} not near 0.25",
                c.weight
            );
        }
    }

    #[test]
    fn identity_scheme_is_near_identity() {
        // The emblem's own colors recolored to Purple Haze — the
        // scheme they were drawn from. A palette-to-palette recolor
        // must leave an already-on-scheme image essentially alone.
        // The filigree green is the one exception, by Gabriel's
        // ruling: it is FOREIGN to Purple Haze (the theme has no
        // green), so it must be carried to a theme color even here —
        // near-identity is a property of native scheme colors. It is
        // asserted separately below.
        let green_idx = 4;
        let colors: [[u8; 3]; 7] = [
            [11, 7, 13],     // Purple Haze surface / emblem background
            [168, 224, 0],   // lime inlay
            [107, 63, 160],  // emblem purple
            [192, 192, 200], // silver
            [52, 84, 58],    // emblem filigree green (dark, muted)
            [0, 0, 0],
            [255, 255, 255],
        ];
        let img = block_image(&colors, 24);
        let out = recolor_wallpaper(&img, &purple_haze(), false);
        for (i, c) in colors.iter().enumerate() {
            if i == green_idx {
                continue;
            }
            let got = center_pixel(&out, i as u32, 24);
            let orig = Rgb(*c);
            let dl = (rgb_to_oklch(&got).l - rgb_to_oklch(&orig).l).abs();
            assert!(
                dl <= 0.025,
                "block {:?} lightness moved {} -> {} (dL {})",
                c,
                rgb_to_oklch(&orig).l,
                rgb_to_oklch(&got).l,
                dl
            );
            // Per-block worst case (a flat color sitting between
            // anchors); the full-image mean is far tighter — the
            // emblem render measures mean |dRGB| ~2.4/255. The bar
            // here is "same family, no re-grade", with dL above.
            assert!(
                channel_sum_diff(got, orig) <= 40,
                "block {:?} changed too much under its own scheme: {:?}",
                c,
                got.0
            );
        }

        // The foreign green: lightness holds, hue is carried into
        // Purple Haze's purple family (its surface_variant register).
        let got = rgb_to_oklch(&center_pixel(&out, green_idx as u32, 24));
        let orig = rgb_to_oklch(&Rgb(colors[green_idx]));
        assert!(
            (got.l - orig.l).abs() <= 0.03,
            "green lightness moved: {} -> {}",
            orig.l,
            got.l
        );
        let ph_purple_hue = rgb_to_oklch(&Rgb(purple_haze().surface_variant)).hue;
        assert!(
            hue_dist(got.hue, orig.hue) > 40.0,
            "foreign green barely moved under Purple Haze: {:.0}° -> {:.0}°",
            orig.hue.into_positive_degrees(),
            got.hue.into_positive_degrees()
        );
        assert!(
            hue_dist(got.hue, ph_purple_hue) <= 45.0,
            "green did not land in Purple Haze's purple family: {:.0}° (family {:.0}°)",
            got.hue.into_positive_degrees(),
            ph_purple_hue.into_positive_degrees()
        );
    }

    #[test]
    fn dominant_colors_adopt_builtin_noctalia() {
        // Gabriel's screenshot case: the emblem under the builtin
        // Noctalia theme. In v0.0.141 the purple paired with the
        // near-neutral on_primary text slot (hue 94°) and the field
        // diluted the move, and the green slid to a muted olive that
        // is no color the theme owns. Both dominant scheme colors
        // must land on real theme colors: purple on the theme's
        // violet surface_variant register, green out of the green
        // family entirely, the lime inlay on a theme accent (the
        // pale-yellow primary — at this block's 33% share the error
        // slot is prominence-gated; see signature_accent tests for
        // the small-share case).
        let theme = builtin_noctalia();
        let purple = Rgb([107, 63, 160]);
        let green = Rgb([52, 84, 58]);
        let lime = Rgb([168, 224, 0]);
        let img = block_image(&[purple.0, green.0, lime.0], 24);
        let out = recolor_wallpaper(&img, &theme, false);

        let sv_hue = rgb_to_oklch(&Rgb(theme.surface_variant)).hue;
        let out_purple = rgb_to_oklch(&center_pixel(&out, 0, 24));
        let in_purple = rgb_to_oklch(&purple);
        assert!(
            hue_dist(out_purple.hue, sv_hue) <= 40.0,
            "purple did not adopt the theme violet: {:.0}° -> {:.0}° (target family {:.0}°)",
            in_purple.hue.into_positive_degrees(),
            out_purple.hue.into_positive_degrees(),
            sv_hue.into_positive_degrees()
        );
        assert!((out_purple.l - in_purple.l).abs() <= 0.03);

        let out_green = rgb_to_oklch(&center_pixel(&out, 1, 24));
        let in_green = rgb_to_oklch(&green);
        assert!(
            hue_dist(out_green.hue, in_green.hue) > 40.0,
            "green stayed in its foreign family: {:.0}° -> {:.0}°",
            in_green.hue.into_positive_degrees(),
            out_green.hue.into_positive_degrees()
        );
        assert!((out_green.l - in_green.l).abs() <= 0.03);

        // The inlay must land ON one of the theme's accent hues
        // (the pale-yellow primary; the error salmon only ever
        // receives genuinely minor colors — minor in share *and*
        // near-neutral — and this block is neither). Note the move
        // need not be large: the primary's yellow sits only ~28°
        // from lime, so adoption is measured by distance to the
        // accent hue, not distance traveled.
        let err_hue = rgb_to_oklch(&Rgb(theme.error)).hue;
        let prim_hue = rgb_to_oklch(&Rgb(theme.primary)).hue;
        let out_lime = rgb_to_oklch(&center_pixel(&out, 2, 24));
        let in_lime = rgb_to_oklch(&lime);
        assert!(
            hue_dist(out_lime.hue, err_hue) <= 50.0 || hue_dist(out_lime.hue, prim_hue) <= 40.0,
            "inlay did not adopt a theme accent: {:.0}° -> {:.0}° (error {:.0}°, primary {:.0}°)",
            in_lime.hue.into_positive_degrees(),
            out_lime.hue.into_positive_degrees(),
            err_hue.into_positive_degrees(),
            prim_hue.into_positive_degrees()
        );
        assert!((out_lime.l - in_lime.l).abs() <= 0.03);
    }

    #[test]
    fn cross_theme_recolor_moves_hue_and_keeps_structure() {
        // Emblem colors taken to Rosé Pine: a genuine recolor — hues
        // land in the new scheme — while extremes and lightness hold.
        let purple = Rgb([107, 63, 160]);
        let lime = Rgb([168, 224, 0]);
        let img = block_image(&[purple.0, lime.0, [0, 0, 0], [255, 255, 255]], 24);
        let out = recolor_wallpaper(&img, &rose_pine(), false);

        let out_purple = rgb_to_oklch(&center_pixel(&out, 0, 24));
        let in_purple = rgb_to_oklch(&purple);
        assert!(
            hue_dist(out_purple.hue, in_purple.hue) > 8.0,
            "purple hue barely moved: {:.0}° -> {:.0}°",
            in_purple.hue.into_positive_degrees(),
            out_purple.hue.into_positive_degrees()
        );
        assert!(
            (out_purple.l - in_purple.l).abs() <= 0.03,
            "purple lightness moved: {} -> {}",
            in_purple.l,
            out_purple.l
        );

        let out_lime = rgb_to_oklch(&center_pixel(&out, 1, 24));
        let in_lime = rgb_to_oklch(&lime);
        assert!(
            hue_dist(out_lime.hue, in_lime.hue) > 40.0,
            "lime inlay should adopt the theme accent hue: {:.0}° -> {:.0}°",
            in_lime.hue.into_positive_degrees(),
            out_lime.hue.into_positive_degrees()
        );
        assert!((out_lime.l - in_lime.l).abs() <= 0.03);

        let out_black = center_pixel(&out, 2, 24);
        assert!(
            out_black.0.iter().all(|&v| v <= 16),
            "black did not stay black: {:?}",
            out_black.0
        );
        let out_white = center_pixel(&out, 3, 24);
        assert!(
            out_white.0.iter().all(|&v| v >= 240),
            "white did not stay white: {:?}",
            out_white.0
        );
    }

    /// Gruvbox (dark), the palette Noctalia serves on Gabriel's
    /// desktop — warm, muted, earthy; its chromatic slots are a
    /// bright green primary and a vivid red error.
    fn gruvbox() -> NoctaliaTheme {
        NoctaliaTheme {
            primary: [184, 187, 38],
            on_primary: [40, 40, 40],
            secondary: None,
            on_secondary: None,
            tertiary: None,
            on_tertiary: None,
            surface: [0, 0, 0],
            on_surface: [251, 241, 199],
            surface_variant: [25, 22, 21],
            on_surface_variant: [235, 219, 178],
            error: [251, 73, 52],
        }
    }

    #[test]
    fn muted_source_adopts_theme_register() {
        // Skin-tone-like muted warm color taken to Purple Haze. By
        // role (lightness first) it pairs with the theme's light
        // muted foreground, on_surface — a lavender-gray. The recolor
        // must genuinely adopt that theme color — its hue *and* its
        // muted saturation register — not keep the source's warm hue
        // and chroma with a nudge (the v0.0.141–0.0.142 chroma ratio
        // clamp did exactly that, and read as a tint). Adoption cuts
        // both ways: a vivid slot saturates a muted source, a muted
        // slot desaturates it. Lightness still holds.
        let skin = Rgb([198, 144, 112]);
        let img = block_image(&[skin.0], 24);
        let out = recolor_wallpaper(&img, &purple_haze(), false);
        let got = rgb_to_oklch(&center_pixel(&out, 0, 24));
        let orig = rgb_to_oklch(&skin);
        let slot = rgb_to_oklch(&Rgb(purple_haze().on_surface));
        assert!(
            hue_dist(got.hue, slot.hue) <= 20.0,
            "hue did not adopt the theme slot: {:.0}° -> {:.0}° (slot {:.0}°)",
            orig.hue.into_positive_degrees(),
            got.hue.into_positive_degrees(),
            slot.hue.into_positive_degrees()
        );
        assert!(
            (got.chroma - slot.chroma).abs() <= 0.025 && got.chroma < orig.chroma - 0.01,
            "chroma did not adopt the theme register: {} -> {} (slot {})",
            orig.chroma,
            got.chroma,
            slot.chroma
        );
        assert!((got.l - orig.l).abs() <= 0.03);
    }

    #[test]
    fn emblem_colors_adopt_gruvbox() {
        // Gabriel's live case (Dec 23, 2026): the emblem under
        // Gruvbox. v0.0.142 moved the purple halfway (306° -> 341°)
        // at unchanged chroma; v0.0.143 landed it ON a theme color —
        // but the color was error, the theme's minor signal slot,
        // chosen only because it was the closest chromatic slot at
        // the filigree's lightness. Gabriel's ruling: the error
        // register is a very minor color in the theme; a major
        // picture color must land on a major slot. Under Gruvbox the
        // only major chromatic slot is the primary green, so all
        // three scheme colors take it, at their own lightnesses —
        // the emblem redrawn in Gruvbox's register.
        let theme = gruvbox();
        let purple = Rgb([107, 63, 160]);
        let green = Rgb([52, 84, 58]);
        let lime = Rgb([168, 224, 0]);
        let img = block_image(&[purple.0, green.0, lime.0], 24);
        let out = recolor_wallpaper(&img, &theme, false);

        let err = rgb_to_oklch(&Rgb(theme.error));
        let prim = rgb_to_oklch(&Rgb(theme.primary));

        let out_purple = rgb_to_oklch(&center_pixel(&out, 0, 24));
        let in_purple = rgb_to_oklch(&purple);
        assert!(
            hue_dist(out_purple.hue, prim.hue) <= 20.0,
            "purple did not adopt the primary register: {:.0}° -> {:.0}° (slot {:.0}°)",
            in_purple.hue.into_positive_degrees(),
            out_purple.hue.into_positive_degrees(),
            prim.hue.into_positive_degrees()
        );
        assert!(
            hue_dist(out_purple.hue, err.hue) > 40.0,
            "purple took the error register: {:.0}° -> {:.0}° (slot {:.0}°)",
            in_purple.hue.into_positive_degrees(),
            out_purple.hue.into_positive_degrees(),
            err.hue.into_positive_degrees()
        );
        assert!(
            out_purple.chroma >= 0.08,
            "purple chroma not adopted: {} -> {}",
            in_purple.chroma,
            out_purple.chroma
        );
        assert!((out_purple.l - in_purple.l).abs() <= 0.03);

        let out_green = rgb_to_oklch(&center_pixel(&out, 1, 24));
        let in_green = rgb_to_oklch(&green);
        assert!(
            hue_dist(out_green.hue, prim.hue) <= 20.0,
            "green did not adopt the primary register: {:.0}° -> {:.0}°",
            in_green.hue.into_positive_degrees(),
            out_green.hue.into_positive_degrees()
        );
        assert!(
            hue_dist(out_green.hue, in_green.hue) > 25.0,
            "green barely moved: {:.0}° -> {:.0}°",
            in_green.hue.into_positive_degrees(),
            out_green.hue.into_positive_degrees()
        );
        assert!(
            out_green.chroma >= 0.08,
            "green chroma not adopted: {} -> {}",
            in_green.chroma,
            out_green.chroma
        );
        assert!((out_green.l - in_green.l).abs() <= 0.03);

        let out_lime = rgb_to_oklch(&center_pixel(&out, 2, 24));
        let in_lime = rgb_to_oklch(&lime);
        assert!(
            hue_dist(out_lime.hue, prim.hue) <= 15.0,
            "inlay did not adopt the primary: {:.0}° -> {:.0}° (slot {:.0}°)",
            in_lime.hue.into_positive_degrees(),
            out_lime.hue.into_positive_degrees(),
            prim.hue.into_positive_degrees()
        );
        assert!((out_lime.l - in_lime.l).abs() <= 0.03);
    }

    /// Eldritch (dark), the palette Noctalia serves on Gabriel's
    /// desktop — mint primary, deep blue surfaces, salmon error at
    /// a mid lightness.
    fn eldritch() -> NoctaliaTheme {
        NoctaliaTheme {
            primary: [55, 244, 153],
            on_primary: [23, 25, 40],
            secondary: None,
            on_secondary: None,
            tertiary: None,
            on_tertiary: None,
            surface: [0, 0, 0],
            on_surface: [235, 250, 250],
            surface_variant: [10, 16, 34],
            on_surface_variant: [171, 180, 218],
            error: [241, 108, 117],
        }
    }

    #[test]
    fn foreign_accent_family_is_rescued_to_primary() {
        // Gabriel's judged case (Jan 1, 2027): the synthwave
        // cityscape under Purple Haze. The picture's own accent
        // family is cyan (Oklab hue ~218-225°, C 0.105-0.13);
        // every Purple Haze accent is purple or lime, so cost
        // assignment (lightness-dominant) parked the cyan on
        // light neutrals and the purples on the purple slots,
        // and the primary's share of the picture was exactly
        // zero — all purples perfect, no green anywhere. The
        // cluster values are the real extraction's.
        let theme = NoctaliaTheme {
            secondary: Some([138, 79, 176]),
            on_secondary: Some([240, 236, 255]),
            tertiary: Some([157, 108, 198]),
            on_tertiary: Some([240, 236, 255]),
            ..purple_haze()
        };
        let pc = |l: f32, a: f32, b: f32, weight: f32| PaletteColor {
            lab: Oklab { l, a, b },
            weight,
        };
        let clusters = vec![
            pc(0.179, 0.017, -0.048, 0.292),
            pc(0.238, 0.036, -0.053, 0.130),
            pc(0.206, 0.032, -0.052, 0.100),
            pc(0.291, 0.082, -0.052, 0.091),
            pc(0.363, 0.121, -0.046, 0.072),
            pc(0.290, -0.010, -0.060, 0.052),
            pc(0.448, 0.154, -0.046, 0.048),
            pc(0.425, -0.042, -0.066, 0.039),
            pc(0.353, -0.023, -0.064, 0.036),
            pc(0.695, -0.097, -0.076, 0.024), // cyan accent
            pc(0.551, 0.194, -0.038, 0.023),
            pc(0.577, -0.074, -0.074, 0.022), // cyan accent
            pc(0.652, 0.187, -0.030, 0.022),
            pc(0.499, -0.056, -0.071, 0.021),
            pc(0.170, 0.017, -0.057, 0.015),
            pc(0.691, 0.122, 0.020, 0.013),
        ];
        let assignments = assign_slots(&clusters, &theme);
        assert_eq!(
            assignments[9], "primary",
            "the bright cyan cluster was not rescued to the primary"
        );
        assert_eq!(
            assignments[11], "primary",
            "the cyan family was not rescued together"
        );
        let primary_share: f32 = clusters
            .iter()
            .zip(assignments.iter())
            .filter(|(_, s)| s.as_str() == "primary")
            .map(|(c, _)| c.weight)
            .sum();
        assert!(
            primary_share >= 0.04,
            "primary share still negligible: {primary_share}"
        );
    }

    #[test]
    fn second_accent_family_is_rescued_past_a_token_primary() {
        // Gabriel's second judged case (Jan 1, 2027): the Hong
        // Kong skyline under Purple Haze. Two source families —
        // magenta (which owns the purple secondary) and a lit
        // blue (hue ~262°) sharing the accent slots with it —
        // collapsed into the one purple register, while a token
        // 1.7% cluster held the primary and washed out in the
        // blend: all purple, no green. The deep blue field sits
        // on surface_variant and must stay the field. Cluster
        // values are the real extraction's (L, C, hue, weight).
        let theme = NoctaliaTheme {
            secondary: Some([138, 79, 176]),
            on_secondary: Some([240, 236, 255]),
            tertiary: Some([157, 108, 198]),
            on_tertiary: Some([240, 236, 255]),
            ..purple_haze()
        };
        let pc = |l: f32, c: f32, hue: f32, weight: f32| {
            let r = hue.to_radians();
            PaletteColor {
                lab: Oklab {
                    l,
                    a: c * r.cos(),
                    b: c * r.sin(),
                },
                weight,
            }
        };
        let clusters = vec![
            pc(0.27, 0.082, 261.0, 0.289), // blue field
            pc(0.34, 0.107, 260.0, 0.154), // blue field
            pc(0.42, 0.151, 262.0, 0.056), // lit blue towers
            pc(0.52, 0.163, 263.0, 0.027), // lit blue towers
            pc(0.44, 0.140, 307.0, 0.031), // magenta (owner)
            pc(0.63, 0.185, 329.0, 0.021), // magenta (owner)
            pc(0.63, 0.092, 240.0, 0.017), // token primary
            pc(0.18, 0.020, 267.0, 0.119), // dark ground
        ];
        let assignments = assign_slots(&clusters, &theme);
        assert_eq!(
            assignments[2], "primary",
            "the lit blue family was not rescued to the primary"
        );
        assert_eq!(assignments[3], "primary");
        assert_ne!(
            assignments[0], "primary",
            "the blue field was stolen from the ground"
        );
        assert_eq!(
            assignments[4], "secondary",
            "the owner family lost its slot"
        );
    }

    #[test]
    fn rescue_claims_the_familys_shaded_tail_on_accent_slots() {
        // The cityscape's mid-tone cyan (real extraction: hue
        // 238°, C 0.078, on the secondary) is the rescued
        // family's shaded tail — below the candidacy chroma
        // bar, but the same family. It must follow the family
        // to the primary, or the family's dim half renders in
        // the secondary's register while its bright half takes
        // the primary.
        let theme = NoctaliaTheme {
            secondary: Some([138, 79, 176]),
            on_secondary: Some([240, 236, 255]),
            tertiary: Some([157, 108, 198]),
            on_tertiary: Some([240, 236, 255]),
            ..purple_haze()
        };
        let pc = |l: f32, c: f32, hue: f32, weight: f32| {
            let r = hue.to_radians();
            PaletteColor {
                lab: Oklab {
                    l,
                    a: c * r.cos(),
                    b: c * r.sin(),
                },
                weight,
            }
        };
        let clusters = vec![
            pc(0.69, 0.123, 218.0, 0.024), // cyan core
            pc(0.58, 0.105, 225.0, 0.022), // cyan core
            pc(0.42, 0.078, 238.0, 0.039), // the shaded tail
            pc(0.45, 0.161, 343.0, 0.048), // magenta (owner)
            pc(0.65, 0.189, 351.0, 0.022), // magenta (owner)
            pc(0.18, 0.051, 290.0, 0.292), // field
            pc(0.24, 0.064, 304.0, 0.130), // field
        ];
        let assignments = assign_slots(&clusters, &theme);
        assert_eq!(assignments[0], "primary");
        assert_eq!(
            assignments[2], "primary",
            "the family's shaded tail was left on the secondary"
        );
        assert_eq!(assignments[3], "secondary", "the owner family moved");
    }

    #[test]
    fn foreign_anchor_rotates_the_family_instead_of_adopting() {
        // A foreign anchor under the rotation paint: the pixel
        // keeps its own lightness, its hue lands on the
        // target's, and its chroma scales by the anchors'
        // ratio — a pale family member stays pale.
        let src = rgb_to_oklab(&Rgb([40, 120, 190])); // lit blue
        let tgt_rgb = Rgb([168, 224, 0]); // PH lime
        let mut anchor = Anchor::new(src, Oklab::from_color(gamut_clamp(rgb_to_oklch(&tgt_rgb))));
        assert!(anchor.foreign, "blue -> lime must read as foreign");
        anchor.rotate_family = true;
        let s = Oklch::from_color(src);
        let t = rgb_to_oklch(&tgt_rgb);
        let core = Oklch::from_color(anchor.candidate(&src));
        assert!(
            hue_dist(core.hue, t.hue) <= 2.0,
            "core pixel did not land on the target hue"
        );
        assert!(
            (core.chroma - t.chroma).abs() <= 0.01,
            "core pixel did not take the target register: {} vs {}",
            core.chroma,
            t.chroma
        );
        assert!((core.l - s.l).abs() <= 0.001, "lightness moved");
        // A pale member: half the cluster's chroma, lighter.
        let pale = Oklab::from_color(Oklch {
            l: s.l + 0.15,
            chroma: s.chroma * 0.5,
            hue: s.hue,
        });
        let got = Oklch::from_color(anchor.candidate(&pale));
        assert!(
            (got.chroma - t.chroma * 0.5).abs() <= 0.01,
            "pale member did not stay pale: {} vs {}",
            got.chroma,
            t.chroma * 0.5
        );
        assert!((got.l - pale.l).abs() <= 0.001, "pale lightness moved");
    }

    #[test]
    fn in_family_accents_are_never_stolen_by_the_rescue() {
        // A one-family picture: a strong magenta cluster under
        // Purple Haze belongs to the secondary by hue family.
        // The rescue must not fire — there is no foreign accent,
        // and the primary legitimately stays empty.
        let theme = NoctaliaTheme {
            secondary: Some([138, 79, 176]),
            on_secondary: Some([240, 236, 255]),
            tertiary: Some([157, 108, 198]),
            on_tertiary: Some([240, 236, 255]),
            ..purple_haze()
        };
        let pc = |l: f32, a: f32, b: f32, weight: f32| PaletteColor {
            lab: Oklab { l, a, b },
            weight,
        };
        let magenta = rgb_to_oklab(&Rgb([200, 60, 180]));
        let clusters = vec![
            pc(0.15, 0.010, -0.020, 0.55),
            pc(magenta.l, magenta.a, magenta.b, 0.25),
            pc(0.85, 0.005, -0.010, 0.20),
        ];
        let assignments = assign_slots(&clusters, &theme);
        assert!(
            matches!(
                assignments[1].as_str(),
                "secondary" | "tertiary" | "on_surface_variant"
            ),
            "magenta left the purple family: {}",
            assignments[1]
        );
        assert!(
            assignments.iter().all(|s| s != "primary"),
            "rescue fired on an in-family picture: {assignments:?}"
        );
    }

    #[test]
    fn minor_vivid_accent_never_takes_error() {
        // The prominence gate's chroma axis: a vivid accent is a
        // scheme participant at ANY share. This is the construction
        // the pre-0.0.147 rule blessed taking error — 0.5% of the
        // image, a saturated orange-red whose closest slot is
        // Gruvbox's error. Gabriel's ruling (the Eldritch inlay
        // case): share alone is the wrong measure of prominence;
        // a saturated, deliberate accent must land on a major or
        // accent slot — here Gruvbox's primary.
        let theme = gruvbox();
        let mut img = RgbImage::new(200, 100);
        for p in img.pixels_mut() {
            *p = Rgb([30, 28, 26]);
        }
        for x in 0..10 {
            for y in 0..10 {
                img.put_pixel(x, y, Rgb([235, 95, 40]));
            }
        }
        let clusters = extract_source_palette(&img);
        let assignments = assign_slots(&clusters, &theme);
        let accent_idx = clusters
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| a.weight.partial_cmp(&b.weight).unwrap())
            .map(|(i, _)| i)
            .unwrap();
        assert!(
            clusters[accent_idx].weight < MINOR_SLOT_MAX_SHARE,
            "accent is not minor in share: w={}",
            clusters[accent_idx].weight
        );
        assert!(
            Oklch::from_color(clusters[accent_idx].lab).chroma >= NEUTRAL_SOURCE_CHROMA,
            "accent is not chromatic: C={}",
            Oklch::from_color(clusters[accent_idx].lab).chroma
        );
        assert_eq!(
            assignments[accent_idx], "primary",
            "vivid minor accent did not take the major slot"
        );

        let out = recolor_wallpaper(&img, &theme, false);
        let got = rgb_to_oklch(&out.get_pixel(5, 5));
        let err = rgb_to_oklch(&Rgb(theme.error));
        let prim = rgb_to_oklch(&Rgb(theme.primary));
        assert!(
            hue_dist(got.hue, prim.hue) <= 25.0,
            "accent did not render in the primary register: {:.0}° (slot {:.0}°)",
            got.hue.into_positive_degrees(),
            prim.hue.into_positive_degrees()
        );
        assert!(
            hue_dist(got.hue, err.hue) > 40.0,
            "accent rendered in the error register: {:.0}° (slot {:.0}°)",
            got.hue.into_positive_degrees(),
            err.hue.into_positive_degrees()
        );
    }

    #[test]
    fn signature_accent_never_takes_error() {
        // Gabriel's judged case (Dec 23, 2026): the emblem
        // wallpaper's inlay — 0.43% of the pixels, but the image's
        // highest-chroma cluster (C 0.134), its signature accent.
        // Eldritch's error sits at almost exactly the inlay's
        // lightness (ΔL 0.009) and beat its primary on cost
        // (0.201 vs 0.252); the share-only gate let it through,
        // and the switch to Noctalia painted the inlay with
        // Noctalia's error — salmon pink in a blue/yellow theme.
        // The cluster values below are the real extraction's,
        // verbatim. Under Eldritch it must now take the primary;
        // under Noctalia itself (the cold start has the same
        // defect: its error is again the closest slot) it must
        // not take error either.
        let inlay = PaletteColor {
            lab: Oklab {
                l: 0.686,
                a: -0.076,
                b: 0.110,
            },
            weight: 0.0043,
        };
        let ground = PaletteColor {
            lab: Oklab {
                l: 0.118,
                a: 0.004,
                b: -0.009,
            },
            weight: 0.20,
        };
        let clusters = [ground, inlay];
        assert_eq!(assign_slots(&clusters, &eldritch())[1], "primary");
        assert_ne!(assign_slots(&clusters, &builtin_noctalia())[1], "error");
    }

    #[test]
    fn minor_neutral_speck_may_still_take_error() {
        // The gate's remnant: a color minor on BOTH axes — tiny
        // share, near-neutral — has no register of its own for
        // error to violate, and stays eligible. Constructed with
        // an all-vivid scheme (no low-chroma slot at all, so the
        // chroma-class gate does not pre-filter the speck away
        // from error) whose error sits at the speck's lightness.
        let theme = NoctaliaTheme {
            primary: [55, 244, 153],
            on_primary: [200, 30, 90],
            secondary: None,
            on_secondary: None,
            tertiary: None,
            on_tertiary: None,
            surface: [20, 60, 200],
            on_surface: [240, 200, 40],
            surface_variant: [120, 40, 200],
            on_surface_variant: [20, 120, 160],
            error: [241, 108, 117],
        };
        let speck = PaletteColor {
            lab: Oklab {
                l: 0.68,
                a: 0.004,
                b: 0.002,
            },
            weight: 0.002,
        };
        assert_eq!(assign_slots(&[speck], &theme)[0], "error");
    }

    #[test]
    fn minor_gate_relaxes_rather_than_stranding() {
        // Prominence orders roles; it does not strand a color. In
        // a degenerate scheme whose only chromatic slot is the
        // error family, a saturated cluster still takes error via
        // the relaxation fallback rather than having no slot.
        let theme = NoctaliaTheme {
            primary: [128, 128, 128],
            on_primary: [40, 40, 40],
            secondary: None,
            on_secondary: None,
            tertiary: None,
            on_tertiary: None,
            surface: [0, 0, 0],
            on_surface: [235, 235, 235],
            surface_variant: [25, 25, 25],
            on_surface_variant: [170, 170, 170],
            error: [241, 108, 117],
        };
        let inlay = PaletteColor {
            lab: Oklab {
                l: 0.686,
                a: -0.076,
                b: 0.110,
            },
            weight: 0.0043,
        };
        assert_eq!(assign_slots(&[inlay], &theme)[0], "error");
    }

    #[test]
    fn slot_roles_carry_across_a_switch() {
        // Gabriel's switch, mechanically: assign the emblem colors
        // to slots against Purple Haze (the scheme they were drawn
        // in), then repaint with Gruvbox's colors for the SAME
        // slots. The purple holds on_surface_variant under Purple
        // Haze, so under Gruvbox it must become Gruvbox's
        // on_surface_variant (warm cream, muted) — not Gruvbox's
        // error red (a cold-start Gruvbox assignment's rejected
        // outcome) and not its primary green (the cold-start
        // outcome). The lime holds primary under both, so it lands
        // on Gruvbox's primary green either way.
        let img = block_image(&[[107, 63, 160], [52, 84, 58], [168, 224, 0]], 24);
        let clusters = extract_source_palette(&img);
        let assignments = assign_slots(&clusters, &purple_haze());
        let slot_of = |hue_lo: f32, hue_hi: f32, light: bool| -> String {
            clusters
                .iter()
                .zip(&assignments)
                .find(|(c, _)| {
                    let l = Oklch::from_color(c.lab);
                    let h = l.hue.into_positive_degrees();
                    h >= hue_lo && h < hue_hi && (l.l > 0.6) == light
                })
                .map(|(_, s)| s.clone())
                .unwrap()
        };
        assert_eq!(slot_of(270.0, 335.0, false), "on_surface_variant");
        assert_eq!(slot_of(85.0, 165.0, false), "surface_variant");
        assert_eq!(slot_of(85.0, 165.0, true), "primary");

        let switched = recolor_with_assignments(&img, &clusters, &assignments, &gruvbox(), false);
        let cold = recolor_wallpaper(&img, &gruvbox(), false);

        let sw_purple = rgb_to_oklch(&center_pixel(&switched, 0, 24));
        let cold_purple = rgb_to_oklch(&center_pixel(&cold, 0, 24));
        assert!(
            cold_purple.chroma >= 0.08,
            "cold-start purple should adopt the primary's chroma: {}",
            cold_purple.chroma
        );
        assert!(
            sw_purple.chroma <= 0.075 && sw_purple.chroma < cold_purple.chroma,
            "switched purple kept a major slot's chroma: {} (cold {})",
            sw_purple.chroma,
            cold_purple.chroma
        );
        let err_hue = rgb_to_oklch(&Rgb(gruvbox().error)).hue;
        assert!(
            hue_dist(sw_purple.hue, err_hue) > 40.0,
            "switched purple took the error hue: {:.0}°",
            sw_purple.hue.into_positive_degrees()
        );

        let sw_lime = rgb_to_oklch(&center_pixel(&switched, 2, 24));
        let prim_hue = rgb_to_oklch(&Rgb(gruvbox().primary)).hue;
        assert!(
            hue_dist(sw_lime.hue, prim_hue) <= 15.0 && sw_lime.chroma >= 0.12,
            "switched inlay did not land on Gruvbox primary: {:.0}° C{}",
            sw_lime.hue.into_positive_degrees(),
            sw_lime.chroma
        );
    }

    #[test]
    fn gray_ramp_stays_smooth_and_monotonic() {
        // A smooth ramp must not posterize under a foreign theme:
        // outputs stay monotonic in lightness and keep their steps.
        let steps = 64u32;
        let mut img = RgbImage::new(steps * 4, 4);
        for i in 0..steps {
            let v = (i as f32 / (steps - 1) as f32 * 255.0).round() as u8;
            for x in i * 4..(i + 1) * 4 {
                for y in 0..4 {
                    img.put_pixel(x, y, Rgb([v, v, v]));
                }
            }
        }
        let out = recolor_wallpaper(&img, &rose_pine(), false);
        let mut prev_l = -1.0f32;
        let mut distinct = std::collections::HashSet::new();
        for i in 0..steps {
            let p = *out.get_pixel(i * 4 + 2, 2);
            let l = rgb_to_oklch(&p).l;
            assert!(l >= prev_l - 0.005, "ramp not monotonic at step {}", i);
            prev_l = l;
            distinct.insert(p.0);
        }
        assert!(
            distinct.len() >= steps as usize - 4,
            "ramp collapsed: only {} distinct outputs",
            distinct.len()
        );
    }

    /// Gruvbox Light — the light counterpart of the desktop's
    /// Gruvbox: cream field, dark ink, olive primary.
    fn gruvbox_light() -> NoctaliaTheme {
        NoctaliaTheme {
            primary: [152, 151, 26],
            on_primary: [251, 241, 199],
            secondary: None,
            on_secondary: None,
            tertiary: None,
            on_tertiary: None,
            surface: [251, 241, 199],
            on_surface: [60, 56, 54],
            surface_variant: [235, 219, 178],
            on_surface_variant: [124, 111, 100],
            error: [204, 36, 29],
        }
    }

    /// The builtin Noctalia theme's light variant: pale lavender
    /// field, deep indigo ink and primary.
    fn noctalia_light() -> NoctaliaTheme {
        NoctaliaTheme {
            primary: [80, 88, 177],
            on_primary: [240, 239, 247],
            secondary: None,
            on_secondary: None,
            tertiary: None,
            on_tertiary: None,
            surface: [220, 221, 234],
            on_surface: [41, 43, 69],
            surface_variant: [207, 210, 228],
            on_surface_variant: [65, 71, 101],
            error: [165, 60, 89],
        }
    }

    #[test]
    fn theme_mode_reads_the_scheme_itself() {
        assert_eq!(theme_mode(&purple_haze()), ThemeMode::Dark);
        assert_eq!(theme_mode(&rose_pine()), ThemeMode::Dark);
        assert_eq!(theme_mode(&gruvbox()), ThemeMode::Dark);
        assert_eq!(theme_mode(&gruvbox_light()), ThemeMode::Light);
        assert_eq!(theme_mode(&noctalia_light()), ThemeMode::Light);
    }

    #[test]
    fn remap_lightness_is_identity_without_a_move() {
        for l in [0.0f32, 0.13, 0.37, 0.5, 0.83, 1.0] {
            for a in [0.0f32, 0.13, 0.5, 0.88, 1.0] {
                let got = remap_lightness(l, a, a);
                assert!((got - l).abs() < 1e-6, "identity failed: {} at {}", l, a);
            }
        }
    }

    #[test]
    fn remap_lightness_lands_the_anchor_and_never_expands() {
        // (source anchor, target anchor) pairs from both flip
        // directions: dark field -> light field, silver -> ink.
        for (src, tgt) in [(0.13f32, 0.88f32), (0.85, 0.28), (0.5, 0.95), (0.5, 0.05)] {
            assert!((remap_lightness(src, src, tgt) - tgt).abs() < 1e-6);
            let mut prev = remap_lightness(0.0, src, tgt);
            for i in 1..=20 {
                let p = i as f32 / 20.0;
                let got = remap_lightness(p, src, tgt);
                assert!(
                    got >= prev - 1e-6,
                    "not monotonic at {} ({} -> {})",
                    p,
                    src,
                    tgt
                );
                assert!(
                    (got - tgt).abs() <= (p - src).abs() + 1e-6,
                    "offset expanded: {} -> {} around {} -> {}",
                    p,
                    got,
                    src,
                    tgt
                );
                assert!((0.0..=1.0).contains(&got));
                prev = got;
            }
        }
    }

    #[test]
    fn tightness_separates_blocks_from_gradients() {
        // Flat blocks: every pixel sits on a cluster color.
        let blocks = block_image(&[[11, 7, 13], [192, 192, 200], [168, 224, 0]], 32);
        let clusters = extract_source_palette(&blocks);
        assert_eq!(image_kind(&blocks, &clusters), ImageKind::Graphic);
        // A smooth multi-hue gradient: continuous tone, spread
        // between any 16 centers a clustering can offer.
        let grad = RgbImage::from_fn(256, 256, |x, y| {
            let t = x as f32 / 255.0;
            let s = y as f32 / 255.0;
            Rgb([
                (255.0 * t) as u8,
                (255.0 * s) as u8,
                (255.0 * (1.0 - t) * s) as u8,
            ])
        });
        let clusters = extract_source_palette(&grad);
        assert_eq!(image_kind(&grad, &clusters), ImageKind::Photo);
    }

    #[test]
    fn mirrored_assignment_pairs_field_with_field() {
        // The emblem's dark field and silver linework, cold-started
        // against a LIGHT theme. Unmirrored, lightness-first
        // pairing hands the field to a dark ink slot (the pairing
        // encodes the old grade); mirrored, the field pairs with
        // the theme's field family.
        let colors: [[u8; 3]; 3] = [[11, 7, 13], [192, 192, 200], [168, 224, 0]];
        let img = block_image(&colors, 24);
        let clusters = extract_source_palette(&img);
        let nearest = |c: [u8; 3]| {
            let lab = rgb_to_oklab(&Rgb(c));
            clusters
                .iter()
                .enumerate()
                .min_by(|(_, a), (_, b)| {
                    oklab_dist2(&lab, &a.lab)
                        .partial_cmp(&oklab_dist2(&lab, &b.lab))
                        .unwrap()
                })
                .map(|(i, _)| i)
                .unwrap()
        };
        let field = nearest(colors[0]);
        let plain = assign_slots(&clusters, &noctalia_light());
        assert!(
            slot_role(&plain[field]) != SlotRole::Field,
            "unmirrored pairing unexpectedly gave the field a field slot: {}",
            plain[field]
        );
        let mirrored = assign_slots_mirrored(&clusters, &noctalia_light(), true);
        assert_eq!(
            slot_role(&mirrored[field]),
            SlotRole::Field,
            "mirrored pairing did not give the field a field slot: {}",
            mirrored[field]
        );
    }

    #[test]
    fn light_flip_regrades_the_emblem_grade() {
        // Gabriel's case, end to end at block scale: the dark
        // emblem colors under a light theme. With re-grading the
        // field comes out LIGHT and the silver linework DARK — the
        // picture itself changes mode, not just its accents. With
        // Regrade::Off the field stays dark: the pre-fix behavior,
        // pinned here so the two can never blur together.
        let colors: [[u8; 3]; 4] = [
            [11, 7, 13],     // field
            [192, 192, 200], // silver linework
            [168, 224, 0],   // lime inlay
            [107, 63, 160],  // emblem purple
        ];
        let img = block_image(&colors, 24);
        let clusters = extract_source_palette(&img);
        let theme = noctalia_light();
        let assignments = assign_slots_mirrored(&clusters, &theme, true);

        let out = recolor_with_assignments_graded(
            &img,
            &clusters,
            &assignments,
            &theme,
            Regrade::Auto,
            false,
        );
        let field = rgb_to_oklch(&center_pixel(&out, 0, 24));
        assert!(
            field.l > 0.75,
            "field did not re-grade to light: L {:.3}",
            field.l
        );
        let silver = rgb_to_oklch(&center_pixel(&out, 1, 24));
        assert!(
            silver.l < 0.5,
            "linework did not re-grade to dark: L {:.3}",
            silver.l
        );
        let inlay = rgb_to_oklch(&center_pixel(&out, 2, 24));
        let prim = rgb_to_oklch(&Rgb(theme.primary));
        assert!(
            hue_dist(inlay.hue, prim.hue) <= 30.0,
            "inlay did not adopt the light primary: {:.0}° (primary {:.0}°)",
            inlay.hue.into_positive_degrees(),
            prim.hue.into_positive_degrees()
        );
        // Lightness: the light path (step 8) supersedes this
        // test's original outright expectation. The inlay is the
        // picture's widest-contrast accent (its offset from the
        // field is the span), and Noctalia Light's primary
        // separates from its ground by less than that — so the
        // accent is placed at its source-relative separation,
        // down at the ink, in the primary's hue. (Pre-0.0.151 it
        // took the primary's lightness outright, ±0.18.)
        let ink = rgb_to_oklch(&Rgb(theme.on_surface));
        assert!(
            inlay.l <= prim.l - 0.10 && inlay.l >= ink.l - 0.02,
            "inlay not placed by its source contrast: L {:.3} (primary {:.3}, ink {:.3})",
            inlay.l,
            prim.l,
            ink.l
        );

        let legacy = recolor_with_assignments(&img, &clusters, &assignments, &theme, false);
        let field = rgb_to_oklch(&center_pixel(&legacy, 0, 24));
        assert!(
            field.l < 0.3,
            "legacy transfer re-graded the field: L {:.3}",
            field.l
        );
    }

    #[test]
    fn auto_leaves_photographs_ungraded_on_a_flip() {
        // A continuous-tone image under an opposite-mode theme:
        // Auto must produce exactly the legacy render — a photo's
        // clusters are not regions, so no slot subset isolates its
        // background (see regrade_plan).
        let grad = RgbImage::from_fn(256, 256, |x, y| {
            let t = x as f32 / 255.0;
            let s = y as f32 / 255.0;
            Rgb([
                (255.0 * t) as u8,
                (255.0 * s) as u8,
                (255.0 * (1.0 - t) * s) as u8,
            ])
        });
        let clusters = extract_source_palette(&grad);
        let theme = noctalia_light();
        let assignments = assign_slots_mirrored(&clusters, &theme, true);
        let auto = recolor_with_assignments_graded(
            &grad,
            &clusters,
            &assignments,
            &theme,
            Regrade::Auto,
            false,
        );
        let legacy = recolor_with_assignments(&grad, &clusters, &assignments, &theme, false);
        assert_eq!(auto, legacy);
    }

    #[test]
    fn mirrored_pairing_keeps_tinted_neutrals_structural() {
        // The emblem's shadow tones, verbatim from a cold-start
        // extraction under Noctalia Light: a seventh of the
        // picture at C 0.034–0.036 — a whisper of purple tint
        // over a structural tone. Mirrored pairing under the old
        // forcing bar handed them to the primary, and the
        // re-grade painted them vivid indigo across the field.
        // A tinted neutral pairs by role: the field family.
        let tinted = PaletteColor {
            lab: Oklab {
                l: 0.148,
                a: 0.0232,
                b: -0.0276,
            },
            weight: 0.075,
        };
        let mirrored = assign_slots_mirrored(&[tinted], &noctalia_light(), true);
        assert_eq!(
            slot_role(&mirrored[0]),
            SlotRole::Field,
            "tinted neutral took a chromatic slot across a flip: {}",
            mirrored[0]
        );
        // A genuinely chromatic color keeps the gate's
        // protection across a flip: it is still forced onto the
        // theme's chromatic slots, never a tinted text slot.
        let vivid = PaletteColor {
            lab: Oklab {
                l: 0.388,
                a: 0.032,
                b: -0.099,
            },
            weight: 0.017,
        };
        let mirrored = assign_slots_mirrored(&[vivid], &noctalia_light(), true);
        let tgt = rgb_to_oklch(&Rgb(noctalia_light().slot_rgb(&mirrored[0]).unwrap()));
        assert!(
            tgt.chroma >= CHROMATIC_TARGET_CHROMA,
            "vivid color stranded on a near-neutral slot across a flip: {} (C {:.3})",
            mirrored[0],
            tgt.chroma
        );
    }

    #[test]
    fn flip_vignette_tail_follows_the_field_not_the_black_pin() {
        // A graphic whose darkest mass is pure black — the
        // vignette tail of a dark field. On a flip the tail is
        // the field, shaded: it must land near the re-graded
        // field, not torn toward the identity black pin (the
        // ragged mid-gray band of the first light renders).
        let colors: [[u8; 3]; 3] = [[11, 7, 13], [0, 0, 0], [192, 192, 200]];
        let img = block_image(&colors, 24);
        let clusters = extract_source_palette(&img);
        let theme = noctalia_light();
        let assignments = assign_slots_mirrored(&clusters, &theme, true);
        let out = recolor_with_assignments_graded(
            &img,
            &clusters,
            &assignments,
            &theme,
            Regrade::Full,
            false,
        );
        let black = rgb_to_oklch(&center_pixel(&out, 1, 24));
        assert!(
            black.l > 0.6,
            "vignette tail did not follow the field on a flip: L {:.3}",
            black.l
        );
    }

    #[test]
    fn dark_flip_regrades_a_light_field() {
        // The mirror direction: a light graphic (cream field, dark
        // ink, olive accent — Gruvbox Light's own colors) taken to
        // Purple Haze dark. The field must come out dark.
        let colors: [[u8; 3]; 3] = [[251, 241, 199], [60, 56, 54], [152, 151, 26]];
        let img = block_image(&colors, 24);
        let clusters = extract_source_palette(&img);
        let assignments = assign_slots_mirrored(&clusters, &purple_haze(), true);
        let out = recolor_with_assignments_graded(
            &img,
            &clusters,
            &assignments,
            &purple_haze(),
            Regrade::Full,
            false,
        );
        let field = rgb_to_oklch(&center_pixel(&out, 0, 24));
        assert!(
            field.l < 0.35,
            "light field did not re-grade to dark: L {:.3}",
            field.l
        );
    }

    #[test]
    fn accent_anchors_to_the_palette_accent_within_a_mode() {
        // Gabriel's dark-mode case (step 7): the emblem's lime
        // under Purple Haze. The source lime sits at its own tonal
        // position (L ~0.72), well off the palette accent's
        // (L 0.837); the relight rule rendered it at the source's
        // lightness with the accent's chroma spread over it — a
        // pale sage, not the palette's vivid lime. Under Auto a
        // graphic's accent anchor takes the palette's accent
        // outright: the block lands ON #A8E000. Under Off (the
        // literal legacy contract) it keeps the source lightness.
        let img = block_image(&[[11, 7, 13], [140, 190, 30], [192, 192, 200]], 24);
        let clusters = extract_source_palette(&img);
        let theme = purple_haze();
        let assignments = assign_slots(&clusters, &theme);
        let prim = rgb_to_oklch(&Rgb(theme.primary));

        let auto = recolor_with_assignments_graded(
            &img,
            &clusters,
            &assignments,
            &theme,
            Regrade::Auto,
            false,
        );
        let got = rgb_to_oklch(&center_pixel(&auto, 1, 24));
        assert!(
            hue_dist(got.hue, prim.hue) <= 8.0,
            "accent hue off the palette accent: {:.0}° (accent {:.0}°)",
            got.hue.into_positive_degrees(),
            prim.hue.into_positive_degrees()
        );
        assert!(
            (got.l - prim.l).abs() <= 0.03,
            "accent did not anchor to the palette lightness: {:.3} (accent {:.3})",
            got.l,
            prim.l
        );
        assert!(
            (got.chroma - prim.chroma).abs() <= 0.03,
            "accent did not hold the palette chroma: {:.3} (accent {:.3})",
            got.chroma,
            prim.chroma
        );

        let legacy = recolor_with_assignments(&img, &clusters, &assignments, &theme, false);
        let old = rgb_to_oklch(&center_pixel(&legacy, 1, 24));
        let src = rgb_to_oklch(&Rgb([140, 190, 30]));
        assert!(
            (old.l - src.l).abs() <= 0.03,
            "legacy path should keep the source lightness: {:.3} (source {:.3})",
            old.l,
            src.l
        );
        assert!(
            (old.l - prim.l).abs() > 0.06,
            "legacy render was already on the accent; the test distinguishes nothing"
        );
    }

    #[test]
    fn accent_anchoring_carries_across_a_switch() {
        // The product path (Auto) on a same-mode switch: slots
        // assigned under Purple Haze, repainted with Gruvbox. The
        // lime holds the primary slot under both, so it anchors
        // to Gruvbox's primary outright — not to its Purple Haze
        // lightness relit in Gruvbox's hue.
        let img = block_image(&[[107, 63, 160], [52, 84, 58], [168, 224, 0]], 24);
        let clusters = extract_source_palette(&img);
        let assignments = assign_slots(&clusters, &purple_haze());
        let out = recolor_with_assignments_graded(
            &img,
            &clusters,
            &assignments,
            &gruvbox(),
            Regrade::Auto,
            false,
        );
        let got = rgb_to_oklch(&center_pixel(&out, 2, 24));
        let prim = rgb_to_oklch(&Rgb(gruvbox().primary));
        assert!(
            hue_dist(got.hue, prim.hue) <= 10.0,
            "switched accent off the target primary's hue: {:.0}° (primary {:.0}°)",
            got.hue.into_positive_degrees(),
            prim.hue.into_positive_degrees()
        );
        assert!(
            (got.l - prim.l).abs() <= 0.03,
            "switched accent did not anchor to the target primary: L {:.3} (primary {:.3})",
            got.l,
            prim.l
        );
    }

    /// Purple Haze as its colors.json reads once the template
    /// carries the secondary keys: the scheme's own secondary
    /// (#8A4FB0) and tertiary (#9D6CC6) families present.
    fn purple_haze_with_secondary() -> NoctaliaTheme {
        let mut theme = purple_haze();
        theme.secondary = Some([138, 79, 176]);
        theme.on_secondary = Some([240, 236, 255]);
        theme.tertiary = Some([157, 108, 198]);
        theme.on_tertiary = Some([245, 238, 255]);
        theme
    }

    #[test]
    fn secondary_family_takes_a_secondary_slot_and_anchors() {
        // The emblem's other accent family: a violet cluster
        // (L 0.388 C 0.104 H 301 — the filigree's bright strands)
        // beside the lime, the field and the silver. Under the
        // seven core slots it had nowhere to land but
        // surface_variant, and rendered at that slot's chroma
        // (C 0.058) — the theme's purple nowhere in the render,
        // while the lime anchored at full chroma: one accent
        // amplified, the other extinguished. With the scheme's
        // secondary carried, the cluster takes a secondary-family
        // slot and anchors to it outright, on the primary's terms.
        let clusters = vec![
            cluster(0.126, 0.021, 316.0, 0.60),
            cluster(0.388, 0.104, 301.0, 0.10),
            cluster(0.669, 0.136, 124.0, 0.10),
            cluster(0.734, 0.001, 300.0, 0.20),
        ];
        let theme = purple_haze_with_secondary();
        let assignments = assign_slots(&clusters, &theme);
        assert!(
            assignments[1] == "secondary" || assignments[1] == "tertiary",
            "violet cluster did not take a secondary-family slot: {}",
            assignments[1]
        );
        assert_eq!(assignments[2], "primary");

        let img = graphic_of(&clusters);
        let out = recolor_with_assignments_graded(
            &img,
            &clusters,
            &assignments,
            &theme,
            Regrade::Auto,
            false,
        );
        let slot_rgb = theme.slot_rgb(&assignments[1]).unwrap();
        let want = rgb_to_oklch(&Rgb(slot_rgb));
        let got = rgb_to_oklch(&center_pixel(&out, 1, 8));
        assert!(
            hue_dist(got.hue, want.hue) <= 8.0,
            "secondary hue off the palette color: {:.0}° (slot {:.0}°)",
            got.hue.into_positive_degrees(),
            want.hue.into_positive_degrees()
        );
        assert!(
            (got.l - want.l).abs() <= 0.03,
            "secondary did not anchor to the palette lightness: {:.3} (slot {:.3})",
            got.l,
            want.l
        );
        assert!(
            (got.chroma - want.chroma).abs() <= 0.03,
            "secondary did not hold the palette chroma: {:.3} (slot {:.3})",
            got.chroma,
            want.chroma
        );

        // Without the secondary carried, the same cluster falls
        // back to the structural slot it always took — the
        // seven-slot behavior is unchanged for themes whose
        // source omits the family.
        let legacy = assign_slots(&clusters, &purple_haze());
        assert_eq!(legacy[1], "surface_variant");
    }

    #[test]
    fn accent_slots_respect_hue_families() {
        // Gruvbox's shape: a yellow-green primary sitting high
        // (L 0.765) and a pink secondary sitting mid (L 0.597).
        // The emblem's mid-green cluster (L 0.392, H 124°) is
        // lightness-closer to the secondary but belongs to the
        // primary's hue family; the vivid violet (H 301°) belongs
        // to the secondary's. Lightness-led cost alone handed
        // the green to the pink slot and rendered it pink.
        let theme = NoctaliaTheme {
            primary: [184, 187, 38],
            on_primary: [40, 40, 40],
            secondary: Some([177, 98, 134]),
            on_secondary: Some([40, 40, 40]),
            tertiary: None,
            on_tertiary: None,
            surface: [40, 40, 40],
            on_surface: [251, 241, 199],
            surface_variant: [60, 56, 54],
            on_surface_variant: [235, 219, 178],
            error: [251, 73, 52],
        };
        let green = cluster(0.392, 0.064, 124.0, 0.037);
        let violet = cluster(0.388, 0.104, 301.0, 0.017);
        let slots = assign_slots(&[green, violet], &theme);
        assert_eq!(slots[0], "primary", "green took {}", slots[0]);
        assert_eq!(slots[1], "secondary", "violet took {}", slots[1]);
    }

    #[test]
    fn identity_anchor_defends_its_chroma_in_the_gradient_shell() {
        // A lime pixel in the accent's gradient shell — between
        // the inlay's center and the silver's, where the inlay
        // anchor leads (share ~0.56) but the silver family's
        // candidate, whose chroma vector points against the
        // lime's, cancels the average down to ~C 0.10 against
        // the candidate's 0.216. The defense floors the blended
        // chroma at the anchor's share of its candidate: the
        // pixel keeps the palette's saturation register in
        // proportion to the accent's governance of it. Under
        // Off there is no identity anchor and no defense.
        let clusters = vec![
            cluster(0.126, 0.021, 316.0, 0.55),
            cluster(0.669, 0.136, 124.0, 0.15),
            cluster(0.734, 0.001, 300.0, 0.30),
        ];
        let assignments: Vec<String> = ["surface", "primary", "on_surface"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let shell = oklch_to_rgb(&gamut_clamp(Oklch {
            l: 0.70,
            chroma: 0.07,
            hue: OklabHue::from_degrees(124.0),
        }));
        let mut colors: Vec<[u8; 3]> = clusters
            .iter()
            .map(|c| oklch_to_rgb(&gamut_clamp(Oklch::from_color(c.lab))).0)
            .collect();
        colors.push(shell.0);
        let img = block_image(&colors, 8);
        let theme = purple_haze();
        let prim = rgb_to_oklch(&Rgb(theme.primary));

        let auto = recolor_with_assignments_graded(
            &img,
            &clusters,
            &assignments,
            &theme,
            Regrade::Auto,
            false,
        );
        let got = rgb_to_oklch(&center_pixel(&auto, 3, 8));
        assert!(
            got.chroma >= 0.13,
            "shell pixel's chroma was cancelled: {:.3} (accent candidate ~{:.3})",
            got.chroma,
            prim.chroma
        );
        assert!(
            hue_dist(got.hue, prim.hue) <= 10.0,
            "shell pixel's hue left the accent family: {:.0}° (accent {:.0}°)",
            got.hue.into_positive_degrees(),
            prim.hue.into_positive_degrees()
        );

        let legacy = recolor_with_assignments(&img, &clusters, &assignments, &theme, false);
        let old = rgb_to_oklch(&center_pixel(&legacy, 3, 8));
        assert!(
            got.chroma > old.chroma + 0.01,
            "defense changed nothing: auto {:.3}, legacy {:.3}",
            got.chroma,
            old.chroma
        );
    }

    #[test]
    fn tinted_shadow_on_an_accent_slot_does_not_anchor() {
        // The Gruvbox-dark failure the chroma bar exists for: the
        // emblem's dark purple shadow (C 0.038 — a tinted neutral)
        // is forced onto the primary slot by the chroma-class
        // gate, Gruvbox offering no dark chromatic structural
        // slot. It is a structural tone in the picture, not an
        // accent: anchoring it painted it at the primary's full
        // lightness, and sitting within blend radius of the field
        // anchor it dragged the whole ground olive. The genuine
        // accent beside it (the inlay, C 0.119) anchors as
        // intended — the bar separates them.
        let shadow = PaletteColor {
            lab: Oklab {
                l: 0.153,
                a: 0.023,
                b: -0.030,
            },
            weight: 0.034,
        };
        let inlay = PaletteColor {
            lab: Oklab {
                l: 0.638,
                a: -0.066,
                b: 0.100,
            },
            weight: 0.002,
        };
        let clusters = vec![shadow, inlay];
        let assignments = vec!["primary".to_string(), "primary".to_string()];
        let theme = purple_haze();
        // The image is built from the cluster centers themselves,
        // so the kind measurement sees a graphic (every pixel on
        // a cluster color) as it would for a real emblem.
        let img = block_image(
            &[
                oklch_to_rgb(&gamut_clamp(Oklch::from_color(shadow.lab))).0,
                oklch_to_rgb(&gamut_clamp(Oklch::from_color(inlay.lab))).0,
            ],
            8,
        );
        let (plan, flipped) =
            regrade_plan(&img, &clusters, &assignments, &theme, Regrade::Auto, false);
        assert!(!flipped);
        assert_eq!(
            plan,
            vec![AnchorDirective::Relight, AnchorDirective::Outright]
        );
        let anchors = build_anchors(&clusters, &assignments, &theme, &plan, flipped, false);
        assert!(
            (anchors[0].tgt.l - shadow.lab.l).abs() <= 0.01,
            "tinted shadow did not keep the relight rule: target L {:.3} (source {:.3})",
            anchors[0].tgt.l,
            shadow.lab.l
        );
        let prim = rgb_to_oklch(&Rgb(theme.primary));
        assert!(
            (anchors[1].tgt.l - prim.l).abs() <= 0.01,
            "genuine accent did not anchor: target L {:.3} (accent {:.3})",
            anchors[1].tgt.l,
            prim.l
        );
    }

    #[test]
    fn accent_anchoring_leaves_photographs_alone() {
        // A photograph's clusters are not regions: within a mode
        // nothing in it anchors outright, so Auto must reproduce
        // the legacy render exactly.
        let grad = RgbImage::from_fn(256, 256, |x, y| {
            let t = x as f32 / 255.0;
            let s = y as f32 / 255.0;
            Rgb([
                (255.0 * t) as u8,
                (255.0 * s) as u8,
                (255.0 * (1.0 - t) * s) as u8,
            ])
        });
        let clusters = extract_source_palette(&grad);
        let theme = purple_haze();
        let assignments = assign_slots(&clusters, &theme);
        let auto = recolor_with_assignments_graded(
            &grad,
            &clusters,
            &assignments,
            &theme,
            Regrade::Auto,
            false,
        );
        let legacy = recolor_with_assignments(&grad, &clusters, &assignments, &theme, false);
        assert_eq!(auto, legacy);
    }

    #[test]
    fn flip_field_anchors_take_one_ground() {
        // Step 6's one-ground rule, at the anchor level: on a
        // flip, a surface anchor and a surface_variant anchor
        // both target the theme's surface color. Split grounds
        // are what mottled light renders — neighboring field
        // anchors landing on two different outright colors.
        let clusters = vec![
            PaletteColor {
                lab: Oklab {
                    l: 0.118,
                    a: 0.004,
                    b: -0.009,
                },
                weight: 0.6,
            },
            PaletteColor {
                lab: Oklab {
                    l: 0.212,
                    a: 0.033,
                    b: -0.020,
                },
                weight: 0.4,
            },
        ];
        let assignments = vec!["surface".to_string(), "surface_variant".to_string()];
        let theme = noctalia_light();
        let img = block_image(&[[11, 7, 13], [40, 30, 50]], 8);
        let (plan, flipped) =
            regrade_plan(&img, &clusters, &assignments, &theme, Regrade::Full, false);
        assert!(flipped && plan.iter().all(|&d| d == AnchorDirective::Outright));
        let anchors = build_anchors(&clusters, &assignments, &theme, &plan, flipped, false);
        let ground = rgb_to_oklab(&Rgb(theme.surface));
        for a in &anchors[..2] {
            assert!(
                oklab_dist2(&a.tgt, &ground).sqrt() <= 0.01,
                "field anchor did not take the one ground: {:?} vs {:?}",
                a.tgt,
                ground
            );
        }
    }

    #[test]
    fn flip_field_renders_as_one_ground() {
        // End to end on the switch path: two field shades that
        // hold surface and surface_variant under Purple Haze,
        // repainted into Gruvbox Light. Pre-fix they landed on
        // Gruvbox Light's two different field colors (ΔL ~0.06)
        // and the ground mottled; now both land on its surface.
        let img = block_image(&[[11, 7, 13], [36, 19, 48], [192, 192, 200]], 24);
        let clusters = extract_source_palette(&img);
        let assignments = assign_slots(&clusters, &purple_haze());
        let slot_of = |rgb: [u8; 3]| -> String {
            let lab = rgb_to_oklab(&Rgb(rgb));
            clusters
                .iter()
                .zip(&assignments)
                .min_by(|(a, _), (b, _)| {
                    oklab_dist2(&lab, &a.lab)
                        .partial_cmp(&oklab_dist2(&lab, &b.lab))
                        .unwrap()
                })
                .map(|(_, s)| s.clone())
                .unwrap()
        };
        assert_eq!(slot_of([11, 7, 13]), "surface");
        assert_eq!(slot_of([36, 19, 48]), "surface_variant");

        let theme = gruvbox_light();
        let out = recolor_with_assignments_graded(
            &img,
            &clusters,
            &assignments,
            &theme,
            Regrade::Auto,
            false,
        );
        let a = rgb_to_oklch(&center_pixel(&out, 0, 24));
        let b = rgb_to_oklch(&center_pixel(&out, 1, 24));
        let ground = rgb_to_oklch(&Rgb(theme.surface));
        assert!(
            (a.l - b.l).abs() <= 0.02,
            "field shades landed on two grounds: L {:.3} vs {:.3}",
            a.l,
            b.l
        );
        assert!(
            (a.l - ground.l).abs() <= 0.03 && (b.l - ground.l).abs() <= 0.03,
            "field did not land on the theme's ground: L {:.3}/{:.3} (surface {:.3})",
            a.l,
            b.l,
            ground.l
        );
    }

    /// Build a cluster from Oklch coordinates directly.
    fn cluster(l: f32, c: f32, h: f32, w: f32) -> PaletteColor {
        PaletteColor {
            lab: Oklab::from_color(Oklch {
                l,
                chroma: c,
                hue: OklabHue::from_degrees(h),
            }),
            weight: w,
        }
    }

    /// A graphic image whose every pixel sits on a cluster color
    /// (so the kind measurement reads Graphic), one block per
    /// cluster.
    fn graphic_of(clusters: &[PaletteColor]) -> RgbImage {
        let rgbs: Vec<[u8; 3]> = clusters
            .iter()
            .map(|c| oklch_to_rgb(&gamut_clamp(Oklch::from_color(c.lab))).0)
            .collect();
        block_image(&rgbs, 8)
    }

    #[test]
    fn light_flip_places_linework_relative_to_the_ground() {
        // The Gruvbox washout, at the anchor level: silver
        // linework assigned (under the outgoing dark theme) to
        // on_primary — a slot whose Gruvbox Light color IS the
        // ground (#fbf1c7, the text color on an olive primary).
        // The outright rule painted the linework with the ground
        // and the emblem bleached. The light path places it: its
        // target lightness is its source contrast against the
        // source ground, restated against the known light ground.
        let clusters = vec![
            cluster(0.158, 0.011, 294.0, 0.90),  // the field
            cluster(0.770, 0.002, 283.0, 0.003), // silver linework
            cluster(0.927, 0.002, 224.0, 0.001), // specular
            cluster(0.638, 0.119, 124.0, 0.002), // the lime accent
        ];
        let assignments = vec![
            "surface".to_string(),
            "on_primary".to_string(),
            "on_surface_variant".to_string(),
            "primary".to_string(),
        ];
        let theme = gruvbox_light();
        let img = graphic_of(&clusters);
        let (plan, flipped) =
            regrade_plan(&img, &clusters, &assignments, &theme, Regrade::Auto, false);
        assert!(flipped);
        assert_eq!(plan[0], AnchorDirective::Outright, "field is the ground");
        assert!(
            matches!(plan[1], AnchorDirective::Placed(_)),
            "silver on the trap slot was not placed: {:?}",
            plan[1]
        );
        let anchors = build_anchors(&clusters, &assignments, &theme, &plan, flipped, false);
        let ground = rgb_to_oklab(&Rgb(theme.surface)).l;
        let ink = rgb_to_oklab(&Rgb(theme.on_surface)).l;
        // Silver: source offset 0.612 of a 0.769 span, target span
        // 0.612 — placed ~0.47, far off the ground it used to
        // take outright (0.956).
        assert!(
            ground - anchors[1].tgt.l >= 0.40,
            "silver linework sits on the ground: L {:.3} (ground {:.3})",
            anchors[1].tgt.l,
            ground
        );
        assert!(
            (anchors[1].tgt.l - 0.469).abs() <= 0.04,
            "silver not placed by its source contrast: L {:.3}",
            anchors[1].tgt.l
        );
        // The widest source contrast (the specular) reaches the
        // theme's ink: the span maps onto the span.
        assert!(
            (anchors[2].tgt.l - ink).abs() <= 0.04,
            "widest contrast did not reach the ink: L {:.3} (ink {:.3})",
            anchors[2].tgt.l,
            ink
        );
        // The accent: Gruvbox Light's primary separates from the
        // ground by 0.30, less than the inlay's source-relative
        // requirement (0.48 of span, scaled: 0.38), so it is
        // placed at the required separation — darker than the
        // slot's own lightness, hue intact.
        assert!(
            matches!(plan[3], AnchorDirective::Placed(_)),
            "under-separated accent was not placed: {:?}",
            plan[3]
        );
        let prim = rgb_to_oklch(&Rgb(theme.primary));
        assert!(
            anchors[3].tgt.l < prim.l - 0.05 && anchors[3].tgt.l > ink,
            "accent not placed at its required separation: L {:.3} (slot {:.3})",
            anchors[3].tgt.l,
            prim.l
        );
        let placed_hue = Oklch::from_color(anchors[3].tgt).hue;
        assert!(
            hue_dist(placed_hue, prim.hue) <= 15.0,
            "placed accent lost the slot's hue: {:.0}° vs {:.0}°",
            placed_hue.into_positive_degrees(),
            prim.hue.into_positive_degrees()
        );
    }

    #[test]
    fn light_flip_accent_keeps_the_palette_color_when_it_outseparates() {
        // The other side of the accent rule: Noctalia Light's
        // primary sits 0.43 below its ground, more than the
        // inlay's source-relative requirement (0.36) — the
        // palette itself gives enough contrast, so the accent
        // keeps the palette's exact color (step 7's anchoring,
        // honored on the light path).
        let clusters = vec![
            cluster(0.158, 0.011, 294.0, 0.90),
            cluster(0.927, 0.002, 224.0, 0.001),
            cluster(0.638, 0.119, 124.0, 0.002),
        ];
        let assignments = vec![
            "surface".to_string(),
            "on_surface_variant".to_string(),
            "primary".to_string(),
        ];
        let theme = noctalia_light();
        let img = graphic_of(&clusters);
        let (plan, flipped) =
            regrade_plan(&img, &clusters, &assignments, &theme, Regrade::Auto, false);
        assert!(flipped);
        assert_eq!(
            plan[2],
            AnchorDirective::Outright,
            "accent whose palette color out-separates its requirement was placed"
        );
        let anchors = build_anchors(&clusters, &assignments, &theme, &plan, flipped, false);
        let prim = rgb_to_oklch(&Rgb(theme.primary));
        assert!(
            (anchors[2].tgt.l - prim.l).abs() <= 0.01,
            "accent did not keep the palette color: L {:.3} (slot {:.3})",
            anchors[2].tgt.l,
            prim.l
        );
    }

    #[test]
    fn light_flip_tinted_shadow_on_an_accent_slot_takes_no_accent_hue() {
        // The Gruvbox green wash: a tinted *shadow* cluster (the
        // emblem's purple shade, C 0.038 — no hue identity of its
        // own) sat on Gruvbox's primary under the dark anchor.
        // Placed on the light path it must take a structural
        // color at its placed lightness (≈ the ground — its
        // source offset from the field is ~0), not the primary's
        // saturated green at ink depth.
        let clusters = vec![
            cluster(0.158, 0.011, 294.0, 0.90),
            cluster(0.153, 0.038, 307.0, 0.034),
            cluster(0.927, 0.002, 224.0, 0.001),
        ];
        let assignments = vec![
            "surface".to_string(),
            "primary".to_string(),
            "on_surface_variant".to_string(),
        ];
        let theme = gruvbox_light();
        let img = graphic_of(&clusters);
        let (plan, flipped) =
            regrade_plan(&img, &clusters, &assignments, &theme, Regrade::Auto, false);
        assert!(flipped);
        let anchors = build_anchors(&clusters, &assignments, &theme, &plan, flipped, false);
        let t = Oklch::from_color(anchors[1].tgt);
        assert!(
            t.chroma <= 0.03,
            "tinted shadow took the accent's chroma: C {:.3}",
            t.chroma
        );
        assert!(
            t.l >= 0.90,
            "tinted shadow did not stay at the ground: L {:.3}",
            t.l
        );
    }

    #[test]
    fn light_flip_fine_detail_keeps_its_separation() {
        // The Purple Haze Light flourish failure, end to end: a
        // silver disc face and the finer, slightly darker
        // engraving on it — two neutral clusters a hair apart in
        // the source (ΔL 0.07) — must still read as two tones on
        // the light ground, at the scaled separation, not merge
        // into one near-ground wash.
        // A field-dominant layout (the field is ~7/8 of the
        // picture, as in any real wallpaper — with equal blocks
        // the weight-median would read the picture as light and
        // no flip would engage at all).
        let mut img = RgbImage::from_pixel(144, 96, Rgb([24, 22, 20]));
        for y in 24..72 {
            for x in 24..72 {
                img.put_pixel(x, y, Rgb([200, 200, 205]));
            }
            for x in 96..120 {
                img.put_pixel(x, y, Rgb([172, 172, 178]));
            }
        }
        let clusters = extract_source_palette(&img);
        // Assignments as the switch path carries them: derived
        // under the outgoing dark theme.
        let assignments = assign_slots(&clusters, &gruvbox());
        let theme = gruvbox_light();
        let out = recolor_with_assignments_graded(
            &img,
            &clusters,
            &assignments,
            &theme,
            Regrade::Auto,
            false,
        );
        let ground = rgb_to_oklch(&Rgb(theme.surface));
        let face = rgb_to_oklch(&out.get_pixel(48, 48));
        let flourish = rgb_to_oklch(&out.get_pixel(108, 48));
        assert!(
            ground.l - face.l >= 0.25 && ground.l - flourish.l >= 0.25,
            "disc detail sits on the ground: face L {:.3}, flourish L {:.3} (ground {:.3})",
            face.l,
            flourish.l,
            ground.l
        );
        assert!(
            flourish.l - face.l >= 0.035,
            "fine detail merged with its face: ΔL {:.3} (face {:.3}, flourish {:.3})",
            flourish.l - face.l,
            face.l,
            flourish.l
        );
    }

    #[test]
    fn light_flip_grounds_on_the_dominant_mass_not_the_field_slots() {
        // The emblem under Gruvbox's dark anchor: the dominant
        // cluster (the field, 64% of the picture) sits on
        // on_primary — a Line slot — and the only field-role
        // clusters are minor mid-tones. Reading the source ground
        // off the field slots would take a mid-tone as the
        // ground, invert the placement, and bleach the real field
        // to white above the new ground. The ground is the
        // dominant mass, whatever slot it holds.
        let clusters = vec![
            cluster(0.126, 0.021, 316.0, 0.636), // the field, on a Line slot
            cluster(0.512, 0.007, 314.0, 0.009), // minor field-role mid-tone
            cluster(0.829, 0.001, 284.0, 0.024), // silver
        ];
        let assignments = vec![
            "on_primary".to_string(),
            "surface_variant".to_string(),
            "on_surface_variant".to_string(),
        ];
        let theme = gruvbox_light();
        let img = graphic_of(&clusters);
        let (plan, flipped) =
            regrade_plan(&img, &clusters, &assignments, &theme, Regrade::Auto, false);
        assert!(flipped);
        let anchors = build_anchors(&clusters, &assignments, &theme, &plan, flipped, false);
        let ground = rgb_to_oklab(&Rgb(theme.surface)).l;
        assert!(
            (anchors[0].tgt.l - ground).abs() <= 0.02,
            "dominant mass did not land on the ground: L {:.3} (ground {:.3})",
            anchors[0].tgt.l,
            ground
        );
        assert!(
            ground - anchors[2].tgt.l >= 0.35,
            "silver lost its separation: L {:.3} (ground {:.3})",
            anchors[2].tgt.l,
            ground
        );
    }

    #[test]
    fn dark_flip_still_takes_slots_outright() {
        // The branch is the TARGET's mode: a flip into a dark
        // theme keeps the legacy outright rule verbatim — the
        // dark path is the reference behaviour and the light
        // path must not leak into it.
        let clusters = vec![
            cluster(0.90, 0.010, 294.0, 0.60),
            cluster(0.30, 0.005, 283.0, 0.40),
        ];
        let assignments = vec!["surface".to_string(), "on_surface".to_string()];
        let theme = gruvbox();
        let img = graphic_of(&clusters);
        let (plan, flipped) =
            regrade_plan(&img, &clusters, &assignments, &theme, Regrade::Auto, false);
        assert!(flipped);
        assert!(
            plan.iter().all(|&d| d == AnchorDirective::Outright),
            "dark flip left the outright rule: {:?}",
            plan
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
}
