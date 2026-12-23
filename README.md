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

AKSprayPaint reads the active noctalia theme from `~/.config/noctalia/colors.json` and performs a *palette-to-palette* recolor in Oklab space. First it extracts the source image's own color scheme — its dominant colors, clustered in Oklab with their weights. Each source color is then assigned to one of the theme's named *slots* (primary, surface, error, …) by role: closeness is judged lightness/structure first, chroma second, hue as tiebreak; neutrals pair only with theme neutrals; and prominence must correspond — a minor slot such as error may only receive a genuinely minor picture color (under 1% of the image), never a dominant one. On a theme switch the assignment is made against the *outgoing* theme's slots (the CLI snapshots each applied palette, keyed to the wallpaper, and caches the resulting slot map), and the picture is repainted with the *incoming* theme's colors for the same slots — roles carry across the switch. The slot's theme color is relit to the source color's lightness, so the palette swap cannot re-grade the image. Every pixel is remapped through those anchors continuously: a region's base color becomes the theme color outright, while each pixel's offset from its region — its shading, texture, and gradient position — is preserved, and black and white stay pinned. The result is a genuine recolor (an image already in the theme's scheme comes back near-identical; a foreign scheme fully adopts the theme's hues) with smooth gradients, no banding, and gamut fitting by chroma reduction rather than RGB channel clipping. Recolored images are cached in `~/.cache/akspraypaint/` keyed by a hash of the theme content.

When applying a wallpaper, Noctalia itself (`noctalia msg wallpaper-set`) is tried first, then swww, swaybg, and feh.

In `watch` mode, the process monitors `~/.config/noctalia/` for changes to `colors.json` and automatically reapplies the theme.
