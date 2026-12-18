//! Design tokens: the Material 3 scale of corner radii, spacing, type sizes
//! and component sizes the shell is laid out with, in logical pixels, after
//! the user's scale factors from `appearance`.

use norbanner_config::Config;

#[derive(Clone, Copy, Debug)]
pub struct Steps {
    pub extra_small: f32,
    pub small: f32,
    pub medium: f32,
    pub large: f32,
    pub large_increased: f32,
    pub extra_large: f32,
}

impl Steps {
    fn scaled(by: f32) -> Self {
        Self {
            extra_small: 4.0 * by,
            small: 8.0 * by,
            medium: 12.0 * by,
            large: 16.0 * by,
            large_increased: 20.0 * by,
            extra_large: 28.0 * by,
        }
    }
}

/// Type sizes in DIPs (Qt points × 4/3, as the original design is in points).
#[derive(Clone, Copy, Debug)]
pub struct FontSizes {
    pub small: f32,
    pub smaller: f32,
    pub normal: f32,
    pub large: f32,
    pub extra_large: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct IconSizes {
    pub small: f32,
    pub medium: f32,
    pub large: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Tokens {
    pub material: bool,
    pub rounding: Steps,
    pub spacing: Steps,
    pub padding: Steps,
    pub font: FontSizes,
    pub icon: IconSizes,
    pub full: f32,
    // Components.
    pub bar_inner: f32,
    pub drawer_icon_base: f32,
    pub dash_date_width: f32,
    pub dash_media_width: f32,
    pub dash_cover: f32,
    pub dash_progress: f32,
    /// Baseline for panel geometry, independent of the volume overlay.
    pub panel_unit: f32,
    /// Legacy popups use bar thickness as their base. Material uses a fixed logical size.
    pub panel_base: f32,
    pub osd_slider_width: f32,
    pub osd_slider_height: f32,
    pub session_button: f32,
}

/// How much to shrink the design on a screen Windows scales by `scale`.
///
/// Windows' scale makes text readable from a laptop's distance, but scaled
/// fully the shell's chrome takes a large share of a small screen. Up to
/// 125 % the design is used as is; beyond, it grows only part of the way
/// (150 % → about 1.25× the 100 % size), never below 70 %.
#[must_use]
pub fn density(scale: f32) -> f32 {
    (1.25 / scale.max(0.5)).clamp(0.7, 1.0)
}

impl Tokens {
    pub fn bar_width(&self, border: f32) -> f32 {
        self.bar_inner + self.padding.small.max(border) * 2.0
    }

    #[must_use]
    pub fn new(config: &Config) -> Self {
        Self::with_density(config, 1.0)
    }

    /// Tokens for a screen Windows scales by `scale`.
    #[must_use]
    pub fn for_scale(config: &Config, scale: f32) -> Self {
        Self::with_density(config, density(scale))
    }

    /// The dashboard's tokens: the screen's, times the user's size for it.
    #[must_use]
    pub fn for_dashboard(config: &Config, scale: f32) -> Self {
        Self::with_density(config, density(scale) * config.dashboard.scale)
    }

    #[must_use]
    pub fn with_density(config: &Config, d: f32) -> Self {
        let a = &config.appearance;
        let material = a.material();
        let font = a.font.size.scale * 4.0 / 3.0 * d;
        let mut rounding = Steps::scaled(a.rounding.scale * d);
        let mut spacing = Steps::scaled(a.spacing.scale * d);
        if material {
            rounding.extra_large = 25.0 * a.rounding.scale * d;
            spacing.medium = 10.0 * a.spacing.scale * d;
        }
        Self {
            material,
            rounding,
            spacing,
            padding: Steps::scaled(a.padding.scale * d),
            font: FontSizes {
                small: 11.0 * font,
                smaller: 12.0 * font,
                normal: 13.0 * font,
                large: 18.0 * font,
                extra_large: 28.0 * font,
            },
            icon: IconSizes {
                small: 18.0 * font,
                medium: 20.0 * font,
                large: 24.0 * font,
            },
            full: 10_000.0,
            bar_inner: config.bar.thickness * d,
            drawer_icon_base: 44.0 * config.bar.drawer_icon_scale * d,
            dash_date_width: 110.0 * d,
            dash_media_width: 200.0 * d,
            dash_cover: 150.0 * d,
            dash_progress: 6.0 * d,
            panel_unit: 14.0 * d,
            panel_base: if material { 44.0 } else { config.bar.thickness } * d,
            osd_slider_width: if material { 34.0 } else { 14.0 } * d,
            osd_slider_height: if material { 180.0 } else { 120.0 } * d,
            session_button: 80.0 * d,
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn material_bar_dimensions_follow_the_same_density_as_content() {
        let mut config = Config::default();
        config.bar.thickness = 70.0;
        config.border.thickness = 0.0;
        config.appearance.font.size.scale = 1.09;
        config.appearance.rounding.scale = 1.2;
        config.appearance.spacing.scale = 1.25;
        config.appearance.padding.scale = 1.5;
        let original = config.clone();
        config.appearance.design = norbanner_config::Design::MaterialYou;
        let config = config.for_shell();
        assert_eq!(config.border.thickness, 0.0);
        for scale in [1.0, 1.25, 1.5, 2.0] {
            let t = Tokens::for_scale(&config, scale);
            let base = Tokens::for_scale(&original, scale);
            assert_eq!(t.bar_width(0.0), base.bar_width(0.0));
            assert_eq!(t.font.normal, base.font.normal);
            assert_eq!(t.icon.small, base.icon.small);
            assert!((t.rounding.extra_large - 30.0 * density(scale)).abs() < 0.001);
            assert!((t.spacing.medium - 12.5 * density(scale)).abs() < 0.001);
            assert_eq!(t.panel_base, 44.0 * density(scale));
            assert_eq!(base.panel_base, base.bar_inner);
            assert_eq!(t.panel_unit, base.panel_unit);
            assert!(t.osd_slider_width > base.osd_slider_width);
        }
    }

    use super::*;

    #[test]
    fn drawer_icons_share_the_material_default_and_ignore_bar_thickness() {
        let mut config = Config::default();
        for design in [
            norbanner_config::Design::default(),
            norbanner_config::Design::MaterialYou,
        ] {
            config.appearance.design = design;
            for thickness in [32., 70., 96.] {
                config.bar.thickness = thickness;
                for scale in [0.75, 1., 1.5] {
                    config.bar.drawer_icon_scale = scale;
                    for dpi in [1., 1.25, 1.5, 2.] {
                        let t = Tokens::for_scale(&config, dpi);
                        assert_eq!(t.drawer_icon_base, 44. * scale * density(dpi));
                        assert_eq!(t.bar_inner, thickness * density(dpi));
                    }
                }
            }
        }
    }

    #[test]
    fn high_dpi_screens_grow_only_part_of_the_way() {
        assert_eq!(density(1.0), 1.0);
        assert_eq!(density(1.25), 1.0);
        assert!((density(1.5) * 1.5 - 1.25).abs() < 1e-4);
        assert_eq!(density(3.0), 0.7);
    }
}
