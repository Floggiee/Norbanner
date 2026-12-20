//! Material You colours for the shell.
//!
//! A source colour (picked from the wallpaper, Windows' accent colour or a
//! fixed value) becomes a full Material 3 scheme: surfaces, containers and
//! the primary/secondary/tertiary roles with their "on" colours. Everything
//! the shell draws picks a role from [`Palette`], never a literal colour, so
//! changing the wallpaper recolours the whole shell.

use material_colors::{
    color::Rgb, dynamic_color::Variant as McVariant, image::extract_color, scheme::Scheme,
    theme::ThemeBuilder,
};
use serde::{Deserialize, Serialize};

/// A straight (non-premultiplied) RGBA colour, each channel in 0–1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Color {
    #[must_use]
    pub const fn rgba(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }

    #[must_use]
    pub fn from_u32(rgb: u32) -> Self {
        Self::rgba(
            ((rgb >> 16) & 0xff) as f32 / 255.0,
            ((rgb >> 8) & 0xff) as f32 / 255.0,
            (rgb & 0xff) as f32 / 255.0,
            1.0,
        )
    }

    fn from_rgb(rgb: Rgb) -> Self {
        Self::rgba(
            f32::from(rgb.red) / 255.0,
            f32::from(rgb.green) / 255.0,
            f32::from(rgb.blue) / 255.0,
            1.0,
        )
    }

    #[must_use]
    pub fn with_alpha(self, a: f32) -> Self {
        Self { a, ..self }
    }

    /// This colour let through: its own transparency times `amount`.
    #[must_use]
    pub fn fade(self, amount: f32) -> Self {
        Self {
            a: self.a * amount,
            ..self
        }
    }

    /// Mixes `amount` of `other` into this colour.
    #[must_use]
    pub fn mix(self, other: Self, amount: f32) -> Self {
        let l = |a: f32, b: f32| a + (b - a) * amount;
        Self::rgba(
            l(self.r, other.r),
            l(self.g, other.g),
            l(self.b, other.b),
            l(self.a, other.a),
        )
    }

    /// Material state layer: `layer` drawn over this colour at `opacity`.
    #[must_use]
    pub fn state(self, layer: Self, opacity: f32) -> Self {
        let a = self.a;
        self.mix(layer.with_alpha(a), opacity)
    }

    #[must_use]
    pub fn hex(self) -> String {
        let c = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        format!("{:02x}{:02x}{:02x}", c(self.r), c(self.g), c(self.b))
    }
}

/// The Material 3 colour roles the shell uses.
#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Palette {
    pub primary: Color,
    pub on_primary: Color,
    pub primary_container: Color,
    pub on_primary_container: Color,
    pub secondary: Color,
    pub on_secondary: Color,
    pub secondary_container: Color,
    pub on_secondary_container: Color,
    pub tertiary: Color,
    pub on_tertiary: Color,
    pub tertiary_container: Color,
    pub on_tertiary_container: Color,
    pub error: Color,
    pub on_error: Color,
    pub error_container: Color,
    pub on_error_container: Color,
    pub surface: Color,
    pub surface_dim: Color,
    pub surface_bright: Color,
    pub surface_container_lowest: Color,
    pub surface_container_low: Color,
    pub surface_container: Color,
    pub surface_container_high: Color,
    pub surface_container_highest: Color,
    pub on_surface: Color,
    pub on_surface_variant: Color,
    pub outline: Color,
    pub outline_variant: Color,
    pub inverse_surface: Color,
    pub inverse_on_surface: Color,
    pub inverse_primary: Color,
    pub shadow: Color,
    pub scrim: Color,
}

impl<'de> Deserialize<'de> for Color {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let hex = String::deserialize(d)?;
        u32::from_str_radix(hex.trim_start_matches('#'), 16)
            .map(Self::from_u32)
            .map_err(serde::de::Error::custom)
    }
}

type Schemes =
    std::collections::BTreeMap<String, std::collections::BTreeMap<String, serde_json::Value>>;
pub type SchemeOverrides =
    std::collections::BTreeMap<String, std::collections::BTreeMap<String, String>>;

fn schemes() -> &'static Schemes {
    static DATA: std::sync::OnceLock<Schemes> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::from_str(include_str!("../../../assets/material-schemes.json"))
            .unwrap_or_default()
    })
}

/// Match Stellaria's threshold for nearly achromatic wallpapers.
#[must_use]
pub fn achromatic(pixels: &[u32]) -> bool {
    use material_colors::hct::Hct;
    // Captured live wallpapers can contain millions of pixels.
    let stride = pixels.len().div_ceil(160 * 160).max(1);
    let sample = pixels.iter().step_by(stride);
    let count = sample.len();
    count > 0
        && sample
            .filter(|&&rgb| {
                let hct: Hct = Rgb::from_u32(rgb).into();
                hct.get_chroma() > 16.0
            })
            .take(count.div_ceil(100))
            .count()
            * 100
            < count
}

impl Palette {
    fn from_scheme(s: &Scheme) -> Self {
        let c = Color::from_rgb;
        Self {
            primary: c(s.primary),
            on_primary: c(s.on_primary),
            primary_container: c(s.primary_container),
            on_primary_container: c(s.on_primary_container),
            secondary: c(s.secondary),
            on_secondary: c(s.on_secondary),
            secondary_container: c(s.secondary_container),
            on_secondary_container: c(s.on_secondary_container),
            tertiary: c(s.tertiary),
            on_tertiary: c(s.on_tertiary),
            tertiary_container: c(s.tertiary_container),
            on_tertiary_container: c(s.on_tertiary_container),
            error: c(s.error),
            on_error: c(s.on_error),
            error_container: c(s.error_container),
            on_error_container: c(s.on_error_container),
            surface: c(s.surface),
            surface_dim: c(s.surface_dim),
            surface_bright: c(s.surface_bright),
            surface_container_lowest: c(s.surface_container_lowest),
            surface_container_low: c(s.surface_container_low),
            surface_container: c(s.surface_container),
            surface_container_high: c(s.surface_container_high),
            surface_container_highest: c(s.surface_container_highest),
            on_surface: c(s.on_surface),
            on_surface_variant: c(s.on_surface_variant),
            outline: c(s.outline),
            outline_variant: c(s.outline_variant),
            inverse_surface: c(s.inverse_surface),
            inverse_on_surface: c(s.inverse_on_surface),
            inverse_primary: c(s.inverse_primary),
            shadow: c(s.shadow),
            scrim: c(s.scrim),
        }
    }
}

impl Palette {
    /// The same scheme for liquid glass: cards and wells become thin light
    /// over the pane instead of solid colours, and the ink gets crisper.
    #[must_use]
    pub fn liquid(self, dark: bool) -> Self {
        let white = Color::rgba(1.0, 1.0, 1.0, 1.0);
        let light = white.mix(self.primary, if dark { 0.10 } else { 0.04 });
        let steps = if dark {
            [0.04, 0.06, 0.09, 0.13, 0.17]
        } else {
            [0.18, 0.24, 0.32, 0.42, 0.52]
        };
        let ink = if dark {
            white
        } else {
            Color::rgba(0.0, 0.0, 0.0, 1.0)
        };
        let on_surface = self.on_surface.mix(ink, 0.6);
        Self {
            surface_container_lowest: light.with_alpha(steps[0]),
            surface_container_low: light.with_alpha(steps[1]),
            surface_container: light.with_alpha(steps[2]),
            surface_container_high: light.with_alpha(steps[3]),
            surface_container_highest: light.with_alpha(steps[4]),
            on_surface,
            on_surface_variant: self.on_surface_variant.mix(on_surface, 0.55),
            outline_variant: on_surface.with_alpha(0.2),
            ..self
        }
    }
}

/// How the scheme spreads the source colour over the roles.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Variant {
    #[default]
    TonalSpot,
    Vibrant,
    Expressive,
    Neutral,
    Monochrome,
    Fidelity,
    Content,
    Rainbow,
    FruitSalad,
}

impl Variant {
    pub const ALL: [Self; 9] = [
        Self::TonalSpot,
        Self::Vibrant,
        Self::Expressive,
        Self::Neutral,
        Self::Monochrome,
        Self::Fidelity,
        Self::Content,
        Self::Rainbow,
        Self::FruitSalad,
    ];

    const fn material(self) -> McVariant {
        match self {
            Self::TonalSpot => McVariant::TonalSpot,
            Self::Vibrant => McVariant::Vibrant,
            Self::Expressive => McVariant::Expressive,
            Self::Neutral => McVariant::Neutral,
            Self::Monochrome => McVariant::Monochrome,
            Self::Fidelity => McVariant::Fidelity,
            Self::Content => McVariant::Content,
            Self::Rainbow => McVariant::Rainbow,
            Self::FruitSalad => McVariant::FruitSalad,
        }
    }

    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::TonalSpot => "tonalSpot",
            Self::Vibrant => "vibrant",
            Self::Expressive => "expressive",
            Self::Neutral => "neutral",
            Self::Monochrome => "monochrome",
            Self::Fidelity => "fidelity",
            Self::Content => "content",
            Self::Rainbow => "rainbow",
            Self::FruitSalad => "fruitSalad",
        }
    }
}

/// A resolved colour theme.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Theme {
    pub source: Color,
    pub dark: bool,
    pub variant: Variant,
    pub palette: Palette,
}

impl Theme {
    #[must_use]
    pub fn resolve(
        source: u32,
        dark: bool,
        variant: Variant,
        scheme: &str,
        monochrome: bool,
        overrides: Option<&SchemeOverrides>,
    ) -> Self {
        if !scheme.is_empty()
            && let Some(modes) = schemes().get(scheme)
        {
            let mode = if dark { "dark" } else { "light" };
            if let Some((key, preset)) = modes
                .get_key_value(mode)
                .or_else(|| modes.first_key_value())
            {
                // Use the actual mode, including presets supplied in just one mode.
                let mut roles = std::borrow::Cow::Borrowed(preset);
                if let Some(edits) = overrides.and_then(|map| map.get(&format!("{scheme}/{key}"))) {
                    for (role, colour) in edits {
                        if preset.get(role).is_some()
                            && colour.len() == 7
                            && colour.starts_with('#')
                            && colour[1..].bytes().all(|b| b.is_ascii_hexdigit())
                        {
                            roles.to_mut()[role] = serde_json::Value::String(colour.clone());
                        }
                    }
                }
                let Ok(palette) = Palette::deserialize(roles.as_ref()) else {
                    return Self::from_source(source, dark, variant);
                };
                return Self {
                    source: palette.primary,
                    dark: key == "dark",
                    variant,
                    palette,
                };
            }
        }
        Self::from_source(
            source,
            dark,
            if monochrome {
                Variant::Monochrome
            } else {
                variant
            },
        )
    }

    /// Builds the scheme for `source` (0xRRGGBB).
    #[must_use]
    pub fn from_source(source: u32, dark: bool, variant: Variant) -> Self {
        let theme = ThemeBuilder::with_source(Rgb::from_u32(source))
            .variant(variant.material())
            .build();
        let scheme = if dark {
            &theme.schemes.dark
        } else {
            &theme.schemes.light
        };
        Self {
            source: Color::from_u32(source),
            dark,
            variant,
            palette: Palette::from_scheme(scheme),
        }
    }
}

impl Default for Theme {
    fn default() -> Self {
        // Caelestia's signature blue, used until a wallpaper is read.
        Self::from_source(DEFAULT_SOURCE, true, Variant::TonalSpot)
    }
}

pub const DEFAULT_SOURCE: u32 = 0x9c_cb_fb;

/// The most suitable source colour among `pixels` (0xRRGGBB each).
/// Downscale the image to about 128×128 first: quantising takes time in
/// proportion to the pixel count.
#[must_use]
pub fn source_from_pixels(pixels: &[u32]) -> Option<u32> {
    if pixels.is_empty() {
        return None;
    }
    // A picture that is mostly pale (a wallpaper with a white sky) would
    // give a washed-out scheme: when enough pixels carry colour, pick
    // among those, as Material You scores colours by how much they stand
    // out and not only by how many pixels they take.
    let colourful: Vec<u32> = pixels.iter().copied().filter(|&p| chroma(p) > 38).collect();
    let pick: &[u32] = if colourful.len() * 10 >= pixels.len() {
        &colourful
    } else {
        pixels
    };
    let rgb: Vec<Rgb> = pick.iter().map(|&p| Rgb::from_u32(p)).collect();
    Some(extract_color(&rgb).as_u32())
}

/// How far a 0xRRGGBB colour is from grey, in 0-255 steps.
fn chroma(p: u32) -> u32 {
    let (r, g, b) = ((p >> 16) & 0xff, (p >> 8) & 0xff, p & 0xff);
    r.max(g).max(b) - r.min(g).min(b)
}

#[cfg(test)]
mod tests {
    #[test]
    fn material_catalog_resolves_all_modes() {
        assert_eq!(schemes().len(), 24);
        for (name, modes) in schemes() {
            for dark in [true, false] {
                let t = Theme::resolve(0, dark, Variant::Neutral, name, true, None);
                let key = if t.dark { "dark" } else { "light" };
                assert_eq!(Some(t.palette), Palette::deserialize(&modes[key]).ok());
                assert!(t.dark == dark || modes.len() == 1);
            }
        }
        assert_eq!(
            Theme::resolve(0, true, Variant::Neutral, "nord/medium", false, None)
                .palette
                .primary
                .hex(),
            "88c0d0"
        );
    }

    #[test]
    fn overrides_follow_the_preset_and_resolved_mode() {
        let overrides = SchemeOverrides::from([
            (
                "caelestia/default/light".into(),
                [
                    ("primary".into(), "#012345".into()),
                    ("surface".into(), "invalid".into()),
                ]
                .into(),
            ),
            (
                "nord/medium/dark".into(),
                [("onSurface".into(), "#abcdef".into())].into(),
            ),
        ]);
        let resolve =
            |scheme, dark, edits| Theme::resolve(0, dark, Variant::Neutral, scheme, false, edits);
        let id = "caelestia/default";
        let light = resolve(id, false, Some(&overrides));
        assert_eq!(light.palette.primary.hex(), "012345");
        assert_eq!(light.source, light.palette.primary);
        assert_eq!(
            light.palette.surface,
            resolve(id, false, None).palette.surface
        );
        assert_eq!(resolve(id, true, Some(&overrides)), resolve(id, true, None));
        assert_ne!(
            resolve(id, false, None).palette.primary,
            light.palette.primary
        );
        assert_eq!(
            resolve("nord/medium", false, Some(&overrides))
                .palette
                .on_surface
                .hex(),
            "abcdef"
        );
        assert_eq!(resolve("", true, Some(&overrides)), resolve("", true, None));
    }

    #[test]
    fn smart_scheme_threshold() {
        let mut pixels = [0x888888; 101];
        pixels[0] = 0xff0000;
        assert!(achromatic(&pixels));
        assert!(!achromatic(&pixels[..100]));
        assert!(!achromatic(&[]));
    }

    #[test]
    fn reference_dynamic_colors() {
        // Stellaria's Material Color Utilities output for its fallback seed.
        let expected = [
            ("d4bbfc", "69548d", "211f24", "f2ecf4"),
            ("d4bbff", "7b00fd", "221e28", "f4ebfa"),
            ("76d7c6", "006b5e", "231e25", "f6eaf5"),
            ("ccc3d5", "625c6b", "201f21", "f1edee"),
            ("ffffff", "000000", "1f1f1f", "eeeeee"),
            ("d4bbff", "653da7", "211e25", "f3ebf5"),
            ("d4bbff", "653da7", "211e25", "f3ebf5"),
            ("d4bbff", "6c4ea2", "1f1f1f", "eeeeee"),
            ("9ecaff", "0061a3", "221e28", "f4ebfa"),
        ];
        for (v, (dp, lp, dc, lc)) in Variant::ALL.into_iter().zip(expected) {
            for (dark, primary, container) in [(true, dp, dc), (false, lp, lc)] {
                let p = Theme::resolve(0x7e57c2, dark, v, "", false, None).palette;
                assert_eq!(p.primary.hex(), primary, "{v:?}");
                assert_eq!(p.surface_container.hex(), container, "{v:?}");
            }
        }
    }

    use super::*;

    #[test]
    fn dark_scheme_has_dark_surface_and_light_text() {
        let theme = Theme::from_source(0x4285f4, true, Variant::TonalSpot);
        let p = theme.palette;
        assert!(p.surface.r + p.surface.g + p.surface.b < 0.6);
        assert!(p.on_surface.r + p.on_surface.g + p.on_surface.b > 2.0);
    }

    #[test]
    fn liquid_cards_let_the_glass_through() {
        for dark in [true, false] {
            let p = Theme::from_source(0x4285f4, dark, Variant::TonalSpot)
                .palette
                .liquid(dark);
            assert!(p.surface_container_highest.a < 0.6);
            // The surface itself stays solid: the shell tells dark from
            // light by it.
            assert!((p.surface.a - 1.0).abs() < f32::EPSILON);
        }
    }

    #[test]
    fn light_scheme_is_light() {
        let theme = Theme::from_source(0x4285f4, false, Variant::Vibrant);
        let p = theme.palette;
        assert!(p.surface.r + p.surface.g + p.surface.b > 2.4);
    }

    #[test]
    fn picks_dominant_colour() {
        let mut pixels = vec![0x20_40_d0u32; 900];
        pixels.extend(std::iter::repeat_n(0xff_ff_ffu32, 100));
        let source = source_from_pixels(&pixels).unwrap_or_default();
        let blue = source & 0xff;
        let red = source >> 16;
        assert!(blue > red, "{source:06x}");
    }

    #[test]
    fn a_pale_picture_keeps_its_colour() {
        // Mostly pale, with a real colour in a tenth of it (a wallpaper
        // with a white sky and pink blossoms).
        let mut pixels = vec![0xff_ff_ffu32; 900];
        pixels.extend(std::iter::repeat_n(0xe0_70_a0u32, 100));
        let source = source_from_pixels(&pixels).unwrap_or_default();
        let (red, green) = (source >> 16, (source >> 8) & 0xff);
        assert!(red > green, "{source:06x}");
    }
}
