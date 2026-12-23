use serde::Deserialize;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoctaliaTheme {
    pub primary: [u8; 3],
    pub on_primary: [u8; 3],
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
        vec![
            ("primary", self.primary),
            ("on_primary", self.on_primary),
            ("surface", self.surface),
            ("on_surface", self.on_surface),
            ("surface_variant", self.surface_variant),
            ("on_surface_variant", self.on_surface_variant),
            ("error", self.error),
        ]
    }

    /// One slot's color by name.
    pub fn slot_rgb(&self, name: &str) -> Option<[u8; 3]> {
        self.slots()
            .into_iter()
            .find(|(n, _)| *n == name)
            .map(|(_, rgb)| rgb)
    }

    /// Rebuild a theme from named slot colors (e.g. a palette
    /// snapshot persisted by the slot-map state). Returns None if any
    /// slot is missing.
    pub fn from_slots(slots: &[(&str, [u8; 3])]) -> Option<NoctaliaTheme> {
        let get = |name: &str| slots.iter().find(|(n, _)| *n == name).map(|(_, rgb)| *rgb);
        Some(NoctaliaTheme {
            primary: get("primary")?,
            on_primary: get("on_primary")?,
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
    Some(NoctaliaTheme {
        primary: parse_hex_color(raw.primary.as_deref()?)?,
        on_primary: parse_hex_color(raw.on_primary.as_deref()?)?,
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
