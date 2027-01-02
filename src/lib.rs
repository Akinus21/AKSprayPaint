use serde::Deserialize;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoctaliaTheme {
    pub primary: [u8; 3],
    pub on_primary: [u8; 3],
    /// The scheme's second accent family, when the theme source
    /// carries it (mSecondary / mOnSecondary in colors.json). A
    /// scheme is a three-color structure — a background, an
    /// accent, and a secondary accent — and the secondary is a
    /// designed color of the theme (Purple Haze's purple against
    /// its lime). Templates written before the secondary keys
    /// existed omit them; the recolor then runs on the seven core
    /// slots exactly as it always did, and a picture's
    /// secondary-hue family falls back to the structural slots —
    /// which is precisely the wash this field exists to fix:
    /// with no secondary slot to land on, the emblem's violet
    /// filigree was relit through surface_variant and its depth
    /// was crushed to that slot's chroma.
    pub secondary: Option<[u8; 3]>,
    pub on_secondary: Option<[u8; 3]>,
    /// The scheme's third accent family (mTertiary /
    /// mOnTertiary), carried on the same terms as the secondary.
    pub tertiary: Option<[u8; 3]>,
    pub on_tertiary: Option<[u8; 3]>,
    pub surface: [u8; 3],
    pub on_surface: [u8; 3],
    pub surface_variant: [u8; 3],
    pub on_surface_variant: [u8; 3],
    pub error: [u8; 3],
}

impl NoctaliaTheme {
    /// The theme's colors as named scheme slots, in canonical order.
    /// The slot names are the mediation layer of the recolor: a
    /// picture color is assigned to a *slot* (a role in the scheme),
    /// and a theme switch repaints it with the incoming theme's color
    /// for the same slot — roles carry across the switch, raw colors
    /// do not.
    pub fn slots(&self) -> Vec<(&'static str, [u8; 3])> {
        let mut slots = vec![("primary", self.primary), ("on_primary", self.on_primary)];
        if let Some(rgb) = self.secondary {
            slots.push(("secondary", rgb));
        }
        if let Some(rgb) = self.on_secondary {
            slots.push(("on_secondary", rgb));
        }
        if let Some(rgb) = self.tertiary {
            slots.push(("tertiary", rgb));
        }
        if let Some(rgb) = self.on_tertiary {
            slots.push(("on_tertiary", rgb));
        }
        slots.extend([
            ("surface", self.surface),
            ("on_surface", self.on_surface),
            ("surface_variant", self.surface_variant),
            ("on_surface_variant", self.on_surface_variant),
            ("error", self.error),
        ]);
        slots
    }

    /// One slot's color by name.
    pub fn slot_rgb(&self, name: &str) -> Option<[u8; 3]> {
        self.slots()
            .into_iter()
            .find(|(n, _)| *n == name)
            .map(|(_, rgb)| rgb)
    }

    /// Rebuild a theme from named slot colors (e.g. a palette
    /// snapshot persisted by the slot-map state). Returns None if
    /// any *core* slot is missing; the secondary/tertiary families
    /// are optional in a snapshot just as they are in colors.json
    /// (a snapshot written before they were carried has none, and
    /// must still rebuild the theme it recorded).
    pub fn from_slots(slots: &[(&str, [u8; 3])]) -> Option<NoctaliaTheme> {
        let get = |name: &str| slots.iter().find(|(n, _)| *n == name).map(|(_, rgb)| *rgb);
        Some(NoctaliaTheme {
            primary: get("primary")?,
            on_primary: get("on_primary")?,
            secondary: get("secondary"),
            on_secondary: get("on_secondary"),
            tertiary: get("tertiary"),
            on_tertiary: get("on_tertiary"),
            surface: get("surface")?,
            on_surface: get("on_surface")?,
            surface_variant: get("surface_variant")?,
            on_surface_variant: get("on_surface_variant")?,
            error: get("error")?,
        })
    }
}

impl NoctaliaTheme {
    pub fn palette(&self) -> Vec<[u8; 3]> {
        vec![
            self.primary,
            self.on_primary,
            self.surface,
            self.on_surface,
            self.surface_variant,
            self.on_surface_variant,
        ]
    }

    pub fn bright_color(&self) -> [u8; 3] {
        self.on_surface_variant
    }

    pub fn light_surface_color(&self) -> [u8; 3] {
        self.on_primary
    }

    pub fn dark_surface_color(&self) -> [u8; 3] {
        self.primary
    }

    pub fn background_color(&self) -> [u8; 3] {
        self.surface_variant
    }
}

#[derive(Debug, Deserialize)]
struct RawColorsFlat {
    #[serde(rename = "mPrimary")]
    primary: Option<String>,
    #[serde(rename = "mOnPrimary")]
    on_primary: Option<String>,
    #[serde(rename = "mSecondary")]
    secondary: Option<String>,
    #[serde(rename = "mOnSecondary")]
    on_secondary: Option<String>,
    #[serde(rename = "mTertiary")]
    tertiary: Option<String>,
    #[serde(rename = "mOnTertiary")]
    on_tertiary: Option<String>,
    #[serde(rename = "mSurface")]
    surface: Option<String>,
    #[serde(rename = "mOnSurface")]
    on_surface: Option<String>,
    #[serde(rename = "mSurfaceVariant")]
    surface_variant: Option<String>,
    #[serde(rename = "mOnSurfaceVariant")]
    on_surface_variant: Option<String>,
    #[serde(rename = "mError")]
    error: Option<String>,
}

#[derive(Debug, Deserialize)]
struct RawColorsV5 {
    dark: Option<RawColorsFlat>,
    light: Option<RawColorsFlat>,
}

fn parse_hex_color(hex: &str) -> Option<[u8; 3]> {
    let hex = hex.strip_prefix('#')?;
    let (r, g, b) = match hex.len() {
        6 => {
            let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
            let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
            let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
            (r, g, b)
        }
        8 => {
            let _a = u8::from_str_radix(&hex[0..2], 16).ok()?;
            let r = u8::from_str_radix(&hex[2..4], 16).ok()?;
            let g = u8::from_str_radix(&hex[4..6], 16).ok()?;
            let b = u8::from_str_radix(&hex[6..8], 16).ok()?;
            (r, g, b)
        }
        _ => return None,
    };
    Some([r, g, b])
}

fn colors_from_raw(raw: &RawColorsFlat) -> Option<NoctaliaTheme> {
    // The secondary/tertiary families are incorporated when the
    // source carries them; each key stands on its own (a present
    // but malformed value degrades to absent rather than failing
    // the whole theme — the core slots remain the contract).
    let optional = |v: &Option<String>| v.as_deref().and_then(parse_hex_color);
    Some(NoctaliaTheme {
        primary: parse_hex_color(raw.primary.as_deref()?)?,
        on_primary: parse_hex_color(raw.on_primary.as_deref()?)?,
        secondary: optional(&raw.secondary),
        on_secondary: optional(&raw.on_secondary),
        tertiary: optional(&raw.tertiary),
        on_tertiary: optional(&raw.on_tertiary),
        surface: parse_hex_color(raw.surface.as_deref()?)?,
        on_surface: parse_hex_color(raw.on_surface.as_deref()?)?,
        surface_variant: parse_hex_color(raw.surface_variant.as_deref()?)?,
        on_surface_variant: parse_hex_color(raw.on_surface_variant.as_deref()?)?,
        error: parse_hex_color(raw.error.as_deref()?)?,
    })
}

pub fn parse_theme(content: &str) -> Option<NoctaliaTheme> {
    if let Ok(v5) = serde_json::from_str::<RawColorsV5>(content) {
        if let Some(ref dark) = v5.dark {
            if let Some(theme) = colors_from_raw(dark) {
                return Some(theme);
            }
        }
        if let Some(ref light) = v5.light {
            if let Some(theme) = colors_from_raw(light) {
                return Some(theme);
            }
        }
    }

    if let Ok(flat) = serde_json::from_str::<RawColorsFlat>(content) {
        return colors_from_raw(&flat);
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    const CORE: &str = "{\"mPrimary\":\"#a8e000\",\"mOnPrimary\":\"#0c0e00\",\
        \"mSurface\":\"#0b070d\",\"mOnSurface\":\"#ad9bbb\",\
        \"mSurfaceVariant\":\"#241330\",\"mOnSurfaceVariant\":\"#9878c0\",\
        \"mError\":\"#ff3c4e\"}";

    const FULL: &str = "{\"mPrimary\":\"#a8e000\",\"mOnPrimary\":\"#0c0e00\",\
        \"mSecondary\":\"#8a4fb0\",\"mOnSecondary\":\"#f0ecff\",\
        \"mTertiary\":\"#9d6cc6\",\"mOnTertiary\":\"#f5eeff\",\
        \"mSurface\":\"#0b070d\",\"mOnSurface\":\"#ad9bbb\",\
        \"mSurfaceVariant\":\"#241330\",\"mOnSurfaceVariant\":\"#9878c0\",\
        \"mError\":\"#ff3c4e\"}";

    #[test]
    fn secondary_family_is_incorporated_when_present() {
        let theme = parse_theme(FULL).expect("full theme parses");
        assert_eq!(theme.secondary, Some([138, 79, 176]));
        assert_eq!(theme.on_secondary, Some([240, 236, 255]));
        assert_eq!(theme.tertiary, Some([157, 108, 198]));
        assert_eq!(theme.on_tertiary, Some([245, 238, 255]));
        let names: Vec<&str> = theme.slots().into_iter().map(|(n, _)| n).collect();
        assert_eq!(
            names,
            [
                "primary",
                "on_primary",
                "secondary",
                "on_secondary",
                "tertiary",
                "on_tertiary",
                "surface",
                "on_surface",
                "surface_variant",
                "on_surface_variant",
                "error"
            ]
        );
        assert_eq!(theme.slot_rgb("secondary"), Some([138, 79, 176]));
    }

    #[test]
    fn theme_without_secondary_keys_is_the_seven_core_slots() {
        // A colors.json written before the secondary keys
        // existed: the theme is the seven core slots, exactly
        // as it always was — no slot appears, no behavior moves.
        let theme = parse_theme(CORE).expect("core theme parses");
        assert_eq!(theme.secondary, None);
        assert_eq!(theme.tertiary, None);
        assert_eq!(theme.slots().len(), 7);
        assert_eq!(theme.slot_rgb("secondary"), None);
    }

    #[test]
    fn from_slots_round_trips_with_and_without_the_secondary_family() {
        for content in [CORE, FULL] {
            let theme = parse_theme(content).expect("theme parses");
            let slots = theme.slots();
            let refs: Vec<(&str, [u8; 3])> = slots.iter().map(|(n, rgb)| (*n, *rgb)).collect();
            let rebuilt = NoctaliaTheme::from_slots(&refs).expect("slots rebuild");
            assert_eq!(rebuilt, theme);
        }
    }
}
