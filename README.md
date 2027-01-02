# AKSprayPaint

Recolors the current wallpaper to match the [noctalia](https://github.com/Akinus21/noctalia-shell) theme.

## Installation

```bash
cargo install --git https://github.com/Akinus21/AKSprayPaint
```

Or via Homebrew:

```bash
brew install Akinus21/tap/akspraypaint
```

## Usage

```bash
# Recolor the current wallpaper (one-shot)
akspraypaint run

# Recolor with a specific wallpaper path
akspraypaint run --wallpaper ~/Pictures/wallpaper.png

# Watch for noctalia theme changes and automatically recolor
akspraypaint watch

# Recolor a specific image and set it as wallpaper
akspraypaint set ~/Pictures/cat.png

# Mode-flip re-grading control (default: auto)
akspraypaint run --regrade full    # force full re-grade on a mode flip
akspraypaint run --regrade field   # re-grade field slots only
akspraypaint run --regrade off     # never re-grade (legacy behavior)

# Show current status
akspraypaint status

# Clear cached recolored images
akspraypaint clean
```

**Note:** Wallpaper auto-detection supports swww, hyprpaper, swaybg, GNOME, and Noctalia Shell. If detection fails, use `--wallpaper` to specify the path manually.

## How It Works

AKSprayPaint reads the active noctalia theme from `~/.config/noctalia/colors.json` and performs a *palette-to-palette* recolor in Oklab space. First it extracts the source image's own color scheme — its dominant colors, clustered in Oklab with their weights. Each source color is then assigned to one of the theme's named *slots* (primary, surface, error, …) by role: closeness is judged lightness/structure first, chroma second, hue as tiebreak; neutrals pair only with theme neutrals; and prominence must correspond — a minor slot such as error may only receive a genuinely minor picture color (under 1% of the image), never a dominant one. When the theme carries secondary/tertiary colors, they take part as accent slots in their own right: a picture color whose hue belongs to the secondary's family is assigned to it and anchored at its real depth, rather than washing into the surface register — and the accent slots are hue-disciplined, so a chromatic color that belongs to one accent's family is not handed to another accent merely because its lightness sits closer. An anchored accent's saturation is also defended in the per-pixel blend, whose averaging against the near-opposite structural hues would otherwise cancel it in the accent's own gradient shell. On a theme switch the assignment is made against the *outgoing* theme's slots (the CLI snapshots each applied palette, keyed to the wallpaper, and caches the resulting slot map), and the picture is repainted with the *incoming* theme's colors for the same slots — roles carry across the switch. The slot's theme color is relit to the source color's lightness, so the palette swap cannot re-grade the image *within a mode* — a dark wallpaper recolored into another dark theme stays dark, as it should. When the incoming theme's *mode* flips against the wallpaper's own (a dark wallpaper under a light theme), preserving lightness is exactly wrong — the accents would adopt the light palette while the picture itself stayed dark — so a mode flip re-grades: designated anchors take their slot's theme color outright, lightness included, and each pixel's shading offset is carried across compressed toward the extreme the anchor moved to, never expanded or reflected. A graphic/emblem image re-grades in full; a photograph (the distinction is measured from how tightly the image's pixels sit on its extracted cluster colors, not guessed) is left ungraded under `auto` — a photo's cluster centers thread through its subjects, so even a field-only lift bleeds the new ground across faces; `field` (field slots only) and `full` remain available as explicit choices for a photo whose owner wants the lift anyway. `--regrade auto|full|field|off` controls this; the watch/daemon path uses `auto`. Assignment mirrors too: when the anchor theme's mode disagrees with the picture's, the pairing cost mirrors cluster lightness around the anchor's ground–ink axis, so the picture's field pairs with the theme's field slot by role instead of with whichever ink slot shares its lightness. Every pixel is remapped through those anchors continuously: a region's base color becomes the theme color outright, while each pixel's offset from its region — its shading, texture, and gradient position — is preserved, and black and white stay pinned. On a re-grade the pins drop and the offsets are suppressed in proportion to how far each anchor's lightness moved: the extremes are carried by the picture's own extreme clusters in their own roles (a vignette tail follows the field, a specular tail follows the ink), and texture designed for the old ground arrives muted on the new one instead of reading as dirt. Mirrored pairing likewise relaxes its chroma forcing across a flip: a tinted neutral (chroma below 0.06) pairs by role rather than being forced onto a saturated slot it has no hue identity to claim. The result is a genuine recolor (an image already in the theme's scheme comes back near-identical; a foreign scheme fully adopts the theme's hues) with smooth gradients, no banding, and gamut fitting by chroma reduction rather than RGB channel clipping. Recolored images are cached in `~/.cache/akspraypaint/` keyed by a hash of the theme content.

When applying a wallpaper, Noctalia itself (`noctalia msg wallpaper-set`) is tried first, then swww, swaybg, and feh.

Two refinements govern how the anchors take their targets. *Accents anchor to the palette:* an accent slot (the primary/error families) is an identity color whose lightness is part of what it is, so for a graphic image a genuinely chromatic accent cluster (chroma at or above 0.06 — a color with a hue identity of its own, not a tinted neutral) takes its slot's theme color outright in any mode, lightness included, with pixel shading carried across compressed toward the headroom; structural colors keep the relight rule, and photographs anchor nothing within a mode. Without this, an accent drawn at the source's own tonal position rendered at that position with the palette accent's chroma spread over it — Purple Haze's vivid lime inlay came out a pale sage instead of #A8E000. And *a re-grade has one ground:* on a mode flip, field-role anchors (surface and surface_variant alike) take the theme's canonical surface color, since a picture's ground split across both slots lets neighboring field anchors land on two different outright colors whose blend geography mottles the new ground — invisible among dark targets, glaring on a light one; the field clusters' tonal separation survives as shading, not as two grounds.

In `watch` mode, the process monitors `~/.config/noctalia/` for changes to `colors.json` and automatically reapplies the theme.
