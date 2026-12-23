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

# Show current status
akspraypaint status

# Clear cached recolored images
akspraypaint clean
```

**Note:** Wallpaper auto-detection supports swww, hyprpaper, swaybg, GNOME, and Noctalia Shell. If detection fails, use `--wallpaper` to specify the path manually.

## How It Works

AKSprayPaint reads the active noctalia theme from `~/.config/noctalia/colors.json`, extracts the source image's palette anchors (via matugen), and applies a *relative* color transfer in Oklch space: each pixel's lightness is carried through untouched — so the image's tonal structure, shadow detail, and brightness relationships survive — while its hue is rotated and its chroma scaled by the anchors' blended deltas toward the theme palette. The transfer is smooth (no per-anchor snapping, so gradients stay gradients), near-identity for images already in the theme's palette, and gamut-clamped by chroma reduction rather than RGB channel clipping. Recolored images are cached in `~/.cache/akspraypaint/` keyed by a hash of the theme content.

When applying a wallpaper, Noctalia itself (`noctalia msg wallpaper-set`) is tried first, then swww, swaybg, and feh.

In `watch` mode, the process monitors `~/.config/noctalia/` for changes to `colors.json` and automatically reapplies the theme.
