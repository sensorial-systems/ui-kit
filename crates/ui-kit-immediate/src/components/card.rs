use super::theme::is_dark;
use crate::{Area, Insets, Ui};
use ui_kit_core::{Color, Material, Rect, Style};

/// A frosted card: a translucent, blurred surface with a soft shadow.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Card {
    glass: f32,
    radius: f32,
}

impl Default for Card {
    fn default() -> Self {
        Self {
            glass: 1.0,
            radius: 20.0,
        }
    }
}

impl Card {
    pub fn new() -> Self {
        Self::default()
    }

    /// How frosted the card is: 0 is flat, 1 the default, 2 very strong.
    pub fn glass(mut self, strength: f32) -> Self {
        self.glass = strength.max(0.0);
        self
    }

    pub fn radius(mut self, radius: f32) -> Self {
        self.radius = radius;
        self
    }

    /// The room round a card's surface its shadow falls in: a card given
    /// an area draws its shadow there and its surface inside this.
    pub const SHADOW: Insets = Insets::new(8.0, 5.0, 8.0, 11.0);

    /// Draws the card in `area`, its shadow round the edge ([`Card::SHADOW`])
    /// and its surface inside that, and gives back the surface, to cut what's
    /// on the card from.
    pub fn show(&self, ui: &mut Ui, area: Area) -> Area {
        let surface = area.rect().inset_by(Self::SHADOW);
        area.canvas(ui, |ui, _| self.paint(ui, surface));
        area.inset(Self::SHADOW)
    }

    /// The card at `rect`, inside the area being drawn.
    pub(crate) fn paint(&self, ui: &mut Ui, rect: Rect) {
        let p = ui.theme.palette;
        let dark = is_dark(&p);
        let shadow: Color = if dark {
            [0.0, 0.0, 0.0, 0.22]
        } else {
            [0.06, 0.09, 0.18, 0.05]
        };
        ui.shadow_box(
            rect.inset_by(Insets::new(0.0, 3.0, 0.0, -3.0)),
            self.radius,
            8.0,
            shadow,
        );
        let style = Style {
            fill: if dark {
                [0.10, 0.10, 0.12, 0.75]
            } else {
                [1.0, 1.0, 1.0, 0.40]
            },
            gradient_end: Some(if dark {
                [0.08, 0.12, 0.20, 0.8]
            } else {
                [0.82, 0.88, 1.0, (self.glass * 0.42).min(0.65)]
            }),
            stroke: p.border,
            radius: self.radius,
            material: Material::Glass {
                blur: self.glass * 18.0,
            },
            ..super::theme::base(ui)
        };
        ui.with_style(style, |ui| ui.panel(rect));
    }
}

/// A plain rounded box filling `area`: `fill`, with a border in `stroke`
/// unless it is transparent. A backdrop: what's on it is cut from `area`.
pub fn panel(ui: &mut Ui, area: &Area, fill: Color, stroke: Color, radius: f32) {
    area.canvas(ui, |ui, rect| fill_box(ui, rect, fill, stroke, radius));
}

/// [`panel`] at `rect`, inside the area being drawn: a mark.
pub(crate) fn fill_box(ui: &mut Ui, rect: Rect, fill: Color, stroke: Color, radius: f32) {
    let style = Style {
        fill,
        stroke,
        radius,
        stroke_width: if stroke[3] == 0.0 { 0.0 } else { 1.0 },
        ..super::theme::base(ui)
    };
    ui.with_style(style, |ui| ui.panel(rect));
}

/// A popup's surface, filling `area`: a card-coloured box with a border,
/// and its shadow inside the area's edge.
pub fn popup_surface(ui: &mut Ui, area: &Area, radius: f32) {
    area.canvas(ui, |ui, rect| paint_popup_surface(ui, rect, radius));
}

/// [`popup_surface`] at `rect`, inside the area being drawn: a mark.
pub(crate) fn paint_popup_surface(ui: &mut Ui, rect: Rect, radius: f32) {
    let p = ui.theme.palette;
    let shadow = if is_dark(&p) {
        [0.0, 0.0, 0.0, 0.25]
    } else {
        [0.06, 0.09, 0.18, 0.06]
    };
    ui.shadow_box(
        rect.inset_by(Insets::new(0.0, 3.0, 0.0, -3.0)),
        radius,
        8.0,
        shadow,
    );
    fill_box(ui, rect, p.surface, p.border, radius);
}
