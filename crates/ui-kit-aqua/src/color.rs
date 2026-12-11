//! The colours: saturated sky and sea blues, the gel tints buttons are cast
//! in, and the palette and theme the stock widgets draw with.
//!
//! Aqua and Frutiger Aero read as "lit plastic and water": a colour is never
//! flat, it runs from a deep, saturated shade where the material is thick to
//! a light, slightly hue-shifted glow where light passes through it. A
//! [`Gel`] keeps those three shades together so every widget lights a tint
//! the same way.

use ui_kit_core::{Color, Material, Style};
use ui_kit_immediate::{Palette, TextOverflow, Theme};

/// A colour from `0xRRGGBB`.
pub const fn rgb(value: u32) -> Color {
    [
        ((value >> 16) & 255) as f32 / 255.0,
        ((value >> 8) & 255) as f32 / 255.0,
        (value & 255) as f32 / 255.0,
        1.0,
    ]
}

/// White at `alpha`: highlights, rims and glints are white light laid over
/// whatever colour is under them.
pub const fn white(alpha: f32) -> Color {
    [1.0, 1.0, 1.0, alpha]
}

/// `color` with its opacity replaced.
pub const fn with_alpha(color: Color, alpha: f32) -> Color {
    [color[0], color[1], color[2], alpha]
}

/// `color` with its opacity scaled by `factor`.
pub fn faded(color: Color, factor: f32) -> Color {
    [
        color[0],
        color[1],
        color[2],
        color[3] * factor.clamp(0.0, 1.0),
    ]
}

/// The colour `t` of the way from `a` to `b`, alpha included.
pub fn mix(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
        a[3] + (b[3] - a[3]) * t,
    ]
}

/// `color` towards white by `t`, keeping its alpha: light through a thin
/// layer of the material.
pub fn lighten(color: Color, t: f32) -> Color {
    with_alpha(mix(color, [1.0; 4], t), color[3])
}

/// `color` darkened to `factor` of its brightness, keeping its alpha: the
/// material seen through more of itself.
pub fn shade(color: Color, factor: f32) -> Color {
    [
        color[0] * factor,
        color[1] * factor,
        color[2] * factor,
        color[3],
    ]
}

/// Deep sky at the zenith.
pub const SKY_DEEP: Color = rgb(0x0b4fb3);
/// The sky's saturated middle.
pub const SKY: Color = rgb(0x2f97ef);
/// The pale haze at the horizon.
pub const HORIZON: Color = rgb(0xc9eeff);
/// Lagoon water over white sand.
pub const LAGOON: Color = rgb(0x19c6d6);
/// Deep water.
pub const DEEP_SEA: Color = rgb(0x0a6f9e);
/// The navy text and outlines are set in: dark, but still blue, as Aqua
/// never used pure black on its glossy surfaces.
pub const NAVY: Color = rgb(0x0b2a4f);
/// Secondary text.
pub const SLATE: Color = rgb(0x4d6a8c);
/// A shadow under lit plastic: navy, not black, so it reads as sky light
/// blocked rather than dirt.
pub const SHADOW: Color = [0.02, 0.10, 0.25, 0.35];

/// A tint of gel, lit: the three shades a glossy, translucent material shows.
///
/// `deep` is the rim and the thick middle, where light crosses the most
/// material; `base` is the body colour; `light` is the glow that collects at
/// the bottom of a gel lit from above (light enters through the top, is
/// scattered inside and leaves at the bottom: the caustic that made Aqua
/// buttons look like they were full of liquid). `text` is what reads on it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gel {
    pub deep: Color,
    pub base: Color,
    pub light: Color,
    pub text: Color,
}

impl Gel {
    /// The Aqua blue.
    pub const AQUA: Self = Self::new(rgb(0x0a3f9a), rgb(0x1f80ea), rgb(0x8ee8ff));
    /// Turquoise, the lagoon's colour.
    pub const TURQUOISE: Self = Self::new(rgb(0x045a6b), rgb(0x0fb5c9), rgb(0x9cfff1));
    /// Lime: go, boost, full power.
    pub const LIME: Self = Self::new(rgb(0x1d6406), rgb(0x46b819), rgb(0xd9ff7f));
    /// Sunshine yellow.
    pub const SUNSHINE: Self = Self::with_text(rgb(0x8a5a00), rgb(0xf2b600), rgb(0xfff5a0), NAVY);
    /// Orange: warnings, the needle.
    pub const ORANGE: Self = Self::new(rgb(0x983400), rgb(0xff7a10), rgb(0xffd56b));
    /// Cherry red: misses and danger.
    pub const CHERRY: Self = Self::new(rgb(0x760910), rgb(0xdc2229), rgb(0xff9d84));
    /// Grape.
    pub const GRAPE: Self = Self::new(rgb(0x3b0f6e), rgb(0x8740d4), rgb(0xe3a9ff));
    /// Graphite: the neutral, secondary button.
    pub const GRAPHITE: Self = Self::with_text(rgb(0x3c4652), rgb(0x9aa7b4), rgb(0xf4f8fb), NAVY);
    /// Clear: a pale, nearly white gel, the Aqua default push button.
    pub const PEARL: Self = Self::with_text(rgb(0x6f8fb3), rgb(0xd5e3f1), rgb(0xffffff), NAVY);

    /// A gel from its three shades, with white text.
    pub const fn new(deep: Color, base: Color, light: Color) -> Self {
        Self::with_text(deep, base, light, [1.0; 4])
    }

    pub const fn with_text(deep: Color, base: Color, light: Color, text: Color) -> Self {
        Self {
            deep,
            base,
            light,
            text,
        }
    }

    /// A gel of any colour: its deep shade darkened, its glow lightened.
    pub fn from_color(color: Color) -> Self {
        let luminance = 0.2126 * color[0] + 0.7152 * color[1] + 0.0722 * color[2];
        Self {
            deep: shade(color, 0.42),
            base: color,
            light: lighten(color, 0.6),
            text: if luminance > 0.62 { NAVY } else { [1.0; 4] },
        }
    }

    /// The gel lit harder (`amount` > 0) or dimmer (< 0): hovering lifts it
    /// towards its glow, pressing sinks it towards its deep shade.
    pub fn lit(self, amount: f32) -> Self {
        if amount >= 0.0 {
            let t = amount.min(1.0);
            Self {
                deep: mix(self.deep, self.base, t * 0.35),
                base: mix(self.base, self.light, t * 0.3),
                light: lighten(self.light, t * 0.4),
                text: self.text,
            }
        } else {
            let t = (-amount).min(1.0);
            Self {
                deep: shade(self.deep, 1.0 - 0.3 * t),
                base: mix(self.base, self.deep, t * 0.35),
                light: mix(self.light, self.base, t * 0.35),
                text: self.text,
            }
        }
    }

    /// The gel washed out, for a control that cannot be used.
    pub fn disabled(self) -> Self {
        let grey = |c: Color| {
            let l = 0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2];
            mix(c, [l, l, l, c[3]], 0.8)
        };
        Self {
            deep: grey(self.deep),
            base: grey(self.base),
            light: grey(self.light),
            text: with_alpha(self.text, 0.6),
        }
    }
}

/// The Aqua palette: a pale sky page, white glass surfaces, navy text and
/// the Aqua blue accent.
pub fn palette() -> Palette {
    Palette {
        background: rgb(0xdff2ff),
        surface: white(0.62),
        raised: white(0.82),
        border: rgb(0x8db5de),
        text: NAVY,
        muted: SLATE,
        accent: Gel::AQUA.base,
        danger: Gel::CHERRY.base,
        scrim: [0.02, 0.12, 0.3, 0.35],
        shadow: SHADOW,
    }
}

/// The theme the stock widgets draw with under the Aqua look: frosted white
/// glass panes and popups, capsule buttons, the primary one Aqua blue with a
/// glossy fall-off, pale-yellow tooltips as Mac OS X had them, and bold navy
/// headings.
///
/// The stock renderer has only a diagonal two-colour gradient
/// (`Style::gradient_end`), so these are a close approximation; the look's
/// own widgets ([`gel_button`](crate::gel_button) and the rest) draw the full
/// gel with vector meshes.
pub fn theme() -> Theme {
    let p = palette();
    let mut theme = Theme::from_palette(p);
    let pill = 999.0;
    let glass = |style: &mut Style, blur: f32, fill: Color, radius: f32| {
        style.material = Material::Glass { blur };
        style.fill = fill;
        style.gradient_end = None;
        style.stroke = white(0.85);
        style.stroke_width = 1.0;
        style.radius = radius;
    };
    glass(&mut theme.panel, 14.0, [0.86, 0.95, 1.0, 0.55], 16.0);
    glass(&mut theme.card, 12.0, [0.92, 0.97, 1.0, 0.68], 14.0);
    glass(&mut theme.popup, 16.0, [0.95, 0.98, 1.0, 0.86], 10.0);
    theme.heading.font_size = 17.0;
    theme.heading.font_weight = 700;
    theme.text.font_size = 14.0;
    theme.field = Style {
        fill: [1.0; 4],
        gradient_end: Some(rgb(0xeef5fc)),
        stroke: rgb(0x7fa6cf),
        radius: 7.0,
        ..theme.field
    };
    theme.tooltip = Style {
        fill: rgb(0xfffbd2),
        stroke: rgb(0xc9bb73),
        foreground: NAVY,
        radius: 6.0,
        overflow: TextOverflow::Wrap,
        ..theme.tooltip
    };
    theme.row_selected.fill = with_alpha(Gel::AQUA.base, 0.85);
    theme.row_selected.foreground = [1.0; 4];
    let button = |style: &mut Style, gel: Gel| {
        style.fill = gel.base;
        style.gradient_end = Some(gel.light);
        style.stroke = gel.deep;
        style.stroke_width = 1.0;
        style.foreground = gel.text;
        style.font_weight = 600;
        style.radius = pill;
        style.material = Material::Solid;
    };
    button(&mut theme.primary, Gel::AQUA);
    button(&mut theme.normal, Gel::PEARL);
    button(&mut theme.selected, Gel::TURQUOISE);
    button(&mut theme.danger, Gel::CHERRY);
    theme.ghost.radius = pill;
    theme.ghost.foreground = NAVY;
    theme
}

/// The style the raw `Ui` controls (`ui.button`, `checkbox`, `slider`,
/// `progress`, `text_input`) draw with, which they take from `ui.style`
/// rather than the theme: a white field with a pale fall-off, a blue-grey
/// edge, navy text and the Aqua blue accent. Set `ui.style = aqua::style()`
/// alongside `ui.theme = aqua::theme()`.
pub fn style() -> Style {
    let theme = theme();
    Style {
        fill: white(0.92),
        gradient_end: Some(rgb(0xdbe9f7)),
        stroke: rgb(0x8db5de),
        stroke_width: 1.0,
        radius: 9.0,
        material: Material::Solid,
        foreground: NAVY,
        accent: Gel::AQUA.base,
        font_size: 14.0,
        font_weight: 500,
        text_padding: 12.0,
        text_align: ui_kit_core::TextAlign::Left,
        ..theme.normal
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gels_light_and_sink() {
        let gel = Gel::AQUA;
        let up = gel.lit(1.0);
        let down = gel.lit(-1.0);
        let sum = |c: Color| c[0] + c[1] + c[2];
        assert!(sum(up.base) > sum(gel.base));
        assert!(sum(down.base) < sum(gel.base));
        assert_eq!(gel.lit(0.0), gel);
    }

    #[test]
    fn the_theme_is_light_glass_with_capsule_buttons() {
        let theme = theme();
        assert!(matches!(theme.panel.material, Material::Glass { .. }));
        assert_eq!(theme.primary.fill, Gel::AQUA.base);
        assert!(theme.primary.radius > 100.0);
        assert_eq!(theme.palette.text, NAVY);
    }
}
