//! Glossy headline text: the logo and the big callouts ("1st", "MISS!",
//! "FINISH").
//!
//! The renderer draws text in one flat colour with no outline, shadow or
//! glow, so the look builds them by drawing the same line many times. A
//! glow is the text drawn in a ring of offsets in a faint colour, which
//! sums to a soft halo; an outline is a tight ring at full strength; a
//! shadow is the text offset down-right. The face itself is drawn in thin
//! horizontal stripes, each clipped to its band of the letters and coloured
//! from a gradient: a real vertical gradient through the glyphs, so the
//! letters carry the same gel gloss as the buttons, white at the top with a
//! hard step to the deep colour below.

use ui_kit_core::{Color, Point, Rect, Style, TextAlign};
use ui_kit_immediate::{Area, FontFamily, TextOverflow, Ui};

use crate::color::{white, with_alpha, Gel, NAVY};
use crate::mesh::{band, moved, sample, Stop};

/// A glossy, outlined, glowing line of headline text.
#[derive(Clone, Debug)]
pub struct GlossyText<'a> {
    text: &'a str,
    size: f32,
    weight: u16,
    italic: bool,
    align: TextAlign,
    letter_spacing: f32,
    family: FontFamily,
    fill: Vec<Stop>,
    outline: Option<(Color, f32)>,
    glow: Option<(Color, f32)>,
    shadow: Option<(Color, Point)>,
}

impl<'a> GlossyText<'a> {
    /// White-to-aqua gloss with a navy outline, an aqua glow and a shadow.
    pub fn new(text: &'a str, size: f32) -> Self {
        Self {
            text,
            size,
            weight: 800,
            italic: false,
            align: TextAlign::Center,
            letter_spacing: 0.0,
            family: FontFamily::SansSerif,
            fill: Self::gel_stops(Gel::AQUA),
            outline: Some((NAVY, (size * 0.05).clamp(1.0, 4.0))),
            glow: Some((
                with_alpha(Gel::AQUA.light, 0.6),
                (size * 0.18).clamp(3.0, 18.0),
            )),
            shadow: Some((
                [0.0, 0.05, 0.15, 0.45],
                Point::new(size * 0.03 + 1.0, size * 0.05 + 1.0),
            )),
        }
    }

    /// The gloss a gel gives text, top of the capitals (0) to the baseline (1).
    pub fn gel_stops(gel: Gel) -> Vec<Stop> {
        vec![
            (0.0, [1.0; 4]),
            (0.42, crate::color::mix(gel.light, [1.0; 4], 0.45)),
            (0.5, gel.base),
            (0.82, crate::color::mix(gel.base, gel.light, 0.35)),
            (1.0, gel.light),
        ]
    }

    /// Fill with a gel's gloss.
    pub fn gel(mut self, gel: Gel) -> Self {
        self.fill = Self::gel_stops(gel);
        self
    }

    /// Fill with any vertical gradient, from the top of the capitals (0) to
    /// the baseline (1).
    pub fn fill(mut self, stops: &[Stop]) -> Self {
        self.fill = stops.to_vec();
        self
    }

    /// A flat fill.
    pub fn color(mut self, color: Color) -> Self {
        self.fill = vec![(0.0, color)];
        self
    }

    pub fn weight(mut self, weight: u16) -> Self {
        self.weight = weight;
        self
    }

    /// Slanted, as racing titles are.
    pub fn italic(mut self, italic: bool) -> Self {
        self.italic = italic;
        self
    }

    pub fn align(mut self, align: TextAlign) -> Self {
        self.align = align;
        self
    }

    /// Extra room between letters, in ems.
    pub fn letter_spacing(mut self, spacing: f32) -> Self {
        self.letter_spacing = spacing;
        self
    }

    pub fn family(mut self, family: FontFamily) -> Self {
        self.family = family;
        self
    }

    /// An outline `width` pixels wide, or none.
    pub fn outline(mut self, outline: Option<(Color, f32)>) -> Self {
        self.outline = outline;
        self
    }

    /// A halo of `radius` pixels, or none.
    pub fn glow(mut self, glow: Option<(Color, f32)>) -> Self {
        self.glow = glow;
        self
    }

    /// A shadow at `offset`, or none.
    pub fn shadow(mut self, shadow: Option<(Color, Point)>) -> Self {
        self.shadow = shadow;
        self
    }

    fn style(&self, ui: &Ui, color: Color) -> Style {
        Style {
            foreground: color,
            font_size: self.size,
            font_weight: self.weight,
            italic: self.italic,
            letter_spacing: self.letter_spacing,
            font_family: self.family.clone(),
            text_padding: 0.0,
            text_align: self.align,
            overflow: TextOverflow::Clip,
            line_height: None,
            ..ui.theme.text.clone()
        }
    }

    fn line(&self, ui: &mut Ui, rect: Rect, color: Color) {
        if color[3] <= 0.0 {
            return;
        }
        let style = self.style(ui, color);
        ui.with_style(style, |ui| ui.label(rect, self.text));
    }

    /// Draw it centred on its capitals in `area` (which should be at least
    /// `1.4 × size` tall, and wider than the text by its glow, so the
    /// descenders and the effects are not cut at its edge).
    pub fn show(&self, ui: &mut Ui, area: Area) {
        if self.text.is_empty() {
            return;
        }
        area.show(ui, |ui, rect| self.paint(ui, rect));
    }

    /// The text centred in `rect`, inside the area being drawn.
    fn paint(&self, ui: &mut Ui, rect: Rect) {
        let at = |dx: f32, dy: f32| moved(rect, dx, dy);
        // A halo: two rings of faint copies. Each copy adds a little, so
        // the alpha per copy is what makes the total come out at the
        // colour's own.
        if let Some((color, radius)) = self.glow {
            let rings = [(radius, 16usize), (radius * 0.55, 12)];
            let copies: usize = rings.iter().map(|r| r.1).sum();
            let each = 1.0 - (1.0 - color[3].min(0.98)).powf(1.0 / copies as f32 * 2.2);
            for (r, n) in rings {
                for i in 0..n {
                    let a = i as f32 / n as f32 * std::f32::consts::TAU;
                    self.line(ui, at(a.cos() * r, a.sin() * r), with_alpha(color, each));
                }
            }
        }
        if let Some((color, offset)) = self.shadow {
            let width = self.outline.map_or(0.0, |o| o.1);
            // Three copies spreading away from the text soften its edge.
            for spread in [0.0, 0.5, 1.0] {
                self.line(
                    ui,
                    at(offset.x + width + spread, offset.y + width + spread),
                    with_alpha(color, color[3] * 0.55),
                );
            }
        }
        if let Some((color, width)) = self.outline {
            let n = if width > 2.0 { 16 } else { 12 };
            for i in 0..n {
                let a = i as f32 / n as f32 * std::f32::consts::TAU;
                self.line(ui, at(a.cos() * width, a.sin() * width), color);
            }
        }
        // The face, stripe by stripe. The renderer centres a line on its
        // capitals: their top is half a cap height above the rect's middle.
        let cap = (self.size * 0.714).round();
        let cap_top = (rect.y + (rect.height - cap) * 0.5).round();
        if self.fill.len() < 2 {
            self.line(ui, rect, self.fill.first().map_or(white(1.0), |s| s.1));
            return;
        }
        // Stripes a pixel or two high over the capitals, with the gradient's
        // ends held above and below them (ascenders, descenders).
        let stripes = ((cap / 2.0).ceil() as usize).clamp(6, 40);
        let step = cap / stripes as f32;
        let mut edges: Vec<f32> = (0..=stripes)
            .map(|i| (cap_top + i as f32 * step).round())
            .collect();
        edges.dedup();
        let extra = self.size * 0.6;
        let mut bands = vec![(rect.y - extra, edges[0], 0.0)];
        for pair in edges.windows(2) {
            let mid = ((pair[0] + pair[1]) * 0.5 - cap_top) / cap;
            bands.push((pair[0], pair[1], mid));
        }
        bands.push((edges[edges.len() - 1], rect.bottom() + extra, 1.0));
        for (top, bottom, t) in bands {
            if bottom <= top {
                continue;
            }
            let color = sample(&self.fill, t);
            let clip = band(rect, top, bottom, extra);
            ui.with_clip(clip, |ui| self.line(ui, rect, color));
        }
    }
}

/// A glossy aqua headline of `size` pixels, centred in `area`.
pub fn glossy_text(ui: &mut Ui, area: Area, text: &str, size: f32) {
    GlossyText::new(text, size).show(ui, area);
}
