//! Glass panes: Frutiger Aero's frosted, sky-tinted glass.
//!
//! The pane blurs what is behind it (the renderer's `Material::Glass`), tints
//! it towards a pale aqua that deepens towards the bottom, as a slab of glass
//! does where the eye looks through more of it at a grazing angle, and lays
//! the sky's reflection over its top: a sheen bright at the top edge fading
//! out a third of the way down. A thin dark outline separates it from the
//! scene and a white rim, bright on top, catches the light along the edge.

use ui_kit_core::{Color, Material, Rect, Style};
use ui_kit_immediate::{Area, Insets, Ui};

use crate::color::{mix, white, with_alpha, SHADOW};
use crate::mesh::{arc_segments, inset, moved, rounded_rect, Mesh};

/// A pane of tinted, frosted glass.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlassPanel {
    radius: f32,
    tint: Color,
    blur: f32,
    sheen: f32,
    shadow: f32,
}

impl Default for GlassPanel {
    fn default() -> Self {
        Self {
            radius: 16.0,
            tint: [0.62, 0.88, 1.0, 0.32],
            blur: 12.0,
            sheen: 1.0,
            shadow: 1.0,
        }
    }
}

impl GlassPanel {
    pub fn new() -> Self {
        Self::default()
    }

    /// A darker, bluer pane for text over a bright scene: the HUD's.
    pub fn dark() -> Self {
        Self {
            tint: [0.03, 0.2, 0.45, 0.45],
            ..Self::default()
        }
    }

    pub fn radius(mut self, radius: f32) -> Self {
        self.radius = radius;
        self
    }

    /// The colour the glass tints what is behind it, and how strongly
    /// (its alpha).
    pub fn tint(mut self, tint: Color) -> Self {
        self.tint = tint;
        self
    }

    /// How far the glass blurs what is behind it, in pixels; 0 for clear
    /// glass that costs no blur pass.
    pub fn blur(mut self, blur: f32) -> Self {
        self.blur = blur;
        self
    }

    /// The reflected sky over the top, 0 to 1.
    pub fn sheen(mut self, sheen: f32) -> Self {
        self.sheen = sheen;
        self
    }

    /// The drop shadow's strength, 0 to 1.
    pub fn shadow(mut self, shadow: f32) -> Self {
        self.shadow = shadow;
        self
    }

    /// The room round a pane its shadow falls in: a pane given an area
    /// draws its shadow there and the glass inside this.
    pub const SHADOW: Insets = Insets::new(18.0, 12.0, 18.0, 24.0);

    /// Draws the pane in `area`, its shadow round the edge
    /// ([`GlassPanel::SHADOW`]) and the glass inside that, and gives back
    /// the glass, to cut what's on it from.
    pub fn show(&self, ui: &mut Ui, area: Area) -> Area {
        area.canvas(ui, |ui, rect| self.paint(ui, rect.inset_by(Self::SHADOW)));
        area.inset(Self::SHADOW)
    }

    /// The pane at `rect`, inside the area being drawn.
    fn paint(&self, ui: &mut Ui, rect: Rect) {
        if rect.width <= 2.0 || rect.height <= 2.0 {
            return;
        }
        let r = self.radius.min(rect.width.min(rect.height) * 0.5).max(0.0);
        if self.shadow > 0.0 {
            ui.shadow_box(
                moved(rect, 0.0, 6.0),
                r,
                18.0,
                with_alpha(SHADOW, SHADOW[3] * 0.85 * self.shadow),
            );
        }
        // The frosted backdrop. The tint is laid on by the mesh, as a
        // gradient; the pane only blurs.
        if self.blur > 0.0 {
            let style = Style {
                fill: [1.0, 1.0, 1.0, 0.0],
                gradient_end: None,
                stroke: [0.0; 4],
                stroke_width: 0.0,
                radius: r,
                corner_radii: None,
                material: Material::Glass { blur: self.blur },
                ..ui.style.clone()
            };
            ui.with_style(style, |ui| ui.panel(rect));
        }
        self.mesh(rect, r).draw(ui);
    }

    /// The pane's tint, sheen, outline and rim.
    fn mesh(&self, rect: Rect, r: f32) -> Mesh {
        let segments = arc_segments(r);
        let mut mesh = Mesh::new();
        let outline = rounded_rect(rect, [r; 4], segments);
        let edge = rounded_rect(inset(rect, 1.0), [(r - 1.0).max(0.0); 4], segments);
        let rim = rounded_rect(inset(rect, 2.2), [(r - 2.2).max(0.0); 4], segments);
        let tint = self.tint;
        let deeper = with_alpha(
            mix(tint, [0.0, 0.25, 0.55, 1.0], 0.25),
            (tint[3] * 1.45).min(1.0),
        );
        mesh.vertical(
            &edge,
            rect.y,
            rect.bottom(),
            &[(0.0, with_alpha(tint, tint[3] * 0.8)), (1.0, deeper)],
        );
        // The sky reflected in the top: a sheen fading out, ending in a
        // soft edge a third of the way down.
        if self.sheen > 0.0 {
            let depth = (rect.height * 0.42).min(140.0);
            let s = self.sheen;
            let sheen_rect = inset(rect, 2.0);
            let sheen = rounded_rect(sheen_rect, [(r - 2.0).max(0.0); 4], segments);
            mesh.vertical(
                &sheen,
                sheen_rect.y,
                sheen_rect.y + depth,
                &[
                    (0.0, white(0.42 * s)),
                    (0.35, white(0.2 * s)),
                    (0.92, white(0.06 * s)),
                    (1.0, white(0.0)),
                ],
            );
        }
        // The dark outline, against the scene.
        mesh.band(&outline, &edge, |_| [0.02, 0.15, 0.35, 0.4]);
        // The white rim: bright along the top, faint down the sides.
        let (top, height) = (rect.y, rect.height);
        mesh.band(&edge, &rim, |p| {
            let f = ((p.y - top) / height).clamp(0.0, 1.0);
            white(0.25 + 0.65 * (1.0 - f).powi(3) + 0.15 * f.powi(4))
        });
        mesh
    }
}

/// A pane of pale aqua frosted glass in `area`; gives back the glass.
pub fn glass_panel(ui: &mut Ui, area: Area) -> Area {
    GlassPanel::new().show(ui, area)
}
