//! Gel: the lit, translucent plastic of Aqua's buttons, pills and orbs.
//!
//! A gel button is drawn as light would cross it. A dark rim where the eye
//! looks through the most material; a saturated body that brightens towards
//! the bottom, where light that entered through the top has scattered inside
//! and leaves again (the caustic glow that made the buttons look filled with
//! liquid); a bright highlight over the top half, the window or sky mirrored
//! in the curved clear coat, ending in a hard edge where the surface turns
//! away; a thin light rim at the bottom edge; and a soft shadow on whatever
//! the button stands on.

use ui_kit_core::{Color, Point, Rect, Style, TextAlign};
use ui_kit_immediate::components::Label;
use ui_kit_immediate::{Response, TextOverflow, Ui};

use crate::color::{mix, white, with_alpha, Gel, SHADOW};
use crate::mesh::{arc_segments, circle, eased, ellipse, inset, rounded_rect, Mesh};

/// How a gel shape is lit and how it stands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GelLook {
    pub gel: Gel,
    /// Corner radius; anything over half the height makes a capsule.
    pub radius: f32,
    /// 0 to 1: the pointer is over it. Lifts the gel towards its glow.
    pub hover: f32,
    /// 0 to 1: it is held down. Sinks the gel and its highlight.
    pub press: f32,
    /// 0 to 1: a halo of the gel's glow around it, for the selected or
    /// focused control (a gamepad's cursor).
    pub glow: f32,
    /// The drop shadow's strength, 0 to 1.
    pub shadow: f32,
}

impl GelLook {
    pub fn new(gel: Gel, radius: f32) -> Self {
        Self {
            gel,
            radius,
            hover: 0.0,
            press: 0.0,
            glow: 0.0,
            shadow: 1.0,
        }
    }
}

/// Paint a gel shape over `rect`: shadow, halo, rim, body, glow and gloss.
pub fn paint_gel(ui: &mut Ui, rect: Rect, look: &GelLook) {
    if rect.width <= 1.0 || rect.height <= 1.0 {
        return;
    }
    let h = rect.height;
    let r = look.radius.min(rect.width.min(h) * 0.5).max(0.0);
    let press = look.press.clamp(0.0, 1.0);
    let gel = look.gel.lit(look.hover.clamp(0.0, 1.0) * 0.7 - press * 0.9);

    // The shadow falls below, closer and harder while pressed into the page.
    if look.shadow > 0.0 {
        let drop = (1.0 + h * 0.06) * (1.0 - 0.6 * press);
        let blur = (3.0 + h * 0.14) * (1.0 - 0.4 * press);
        ui.shadow_box(
            Rect::new(rect.x, rect.y + drop, rect.width, h),
            r,
            blur,
            with_alpha(SHADOW, SHADOW[3] * look.shadow * (1.0 - 0.3 * press)),
        );
    }
    if look.glow > 0.0 {
        let spread = 2.0 + h * 0.05;
        ui.shadow_box(
            Rect::new(
                rect.x - spread,
                rect.y - spread,
                rect.width + 2.0 * spread,
                h + 2.0 * spread,
            ),
            r + spread,
            6.0 + h * 0.25,
            with_alpha(
                mix(gel.light, [1.0; 4], 0.25),
                0.75 * look.glow.clamp(0.0, 1.0),
            ),
        );
    }
    gel_mesh(rect, r, &gel, press).draw(ui);
}

/// The gel's mesh: rim, body, glow, bevel and gloss.
pub fn gel_mesh(rect: Rect, radius: f32, gel: &Gel, press: f32) -> Mesh {
    let h = rect.height;
    let r = radius.min(rect.width.min(h) * 0.5).max(0.0);
    let segments = arc_segments(r);
    let mut mesh = Mesh::new();
    let outline = rounded_rect(rect, [r; 4], segments);
    // The rim: the deep shade, a little lighter at the bottom where the
    // glow inside shows through it.
    mesh.vertical(
        &outline,
        rect.y,
        rect.bottom(),
        &[(0.0, gel.deep), (1.0, mix(gel.deep, gel.base, 0.45))],
    );
    let rim = (h * 0.035).clamp(1.0, 2.0);
    let body_rect = inset(rect, rim);
    let body_r = (r - rim).max(0.0);
    let body = rounded_rect(body_rect, [body_r; 4], segments);
    // The body: deep and saturated under the highlight, the pure colour at
    // the middle, the glow at the bottom.
    mesh.vertical(
        &body,
        body_rect.y,
        body_rect.bottom(),
        &[
            (0.0, mix(gel.base, gel.deep, 0.35)),
            (0.5, mix(gel.base, gel.deep, 0.12)),
            (0.78, gel.base),
            (1.0, mix(gel.base, gel.light, 0.75)),
        ],
    );
    // The caustic: an ellipse of glow resting on the bottom edge.
    let mut glow = Mesh::new();
    let center = Point::new(
        body_rect.x + body_rect.width * 0.5,
        body_rect.bottom() + h * 0.08,
    );
    glow.radial(
        center,
        [body_rect.width * 0.48, h * 0.62],
        0.0,
        &eased(
            with_alpha(gel.light, 0.95 - 0.4 * press),
            with_alpha(gel.light, 0.0),
            6,
        ),
    );
    mesh.append(glow.clipped(&body));
    // A light bevel round the inside of the rim, brightest along the
    // bottom: the edge of the coat catching the glow from inside.
    let bevel = (h * 0.05).clamp(1.0, 2.5);
    let inner = rounded_rect(
        inset(body_rect, bevel),
        [(body_r - bevel).max(0.0); 4],
        segments,
    );
    let top = body_rect.y;
    mesh.band(&body, &inner, |p| {
        let f = ((p.y - top) / body_rect.height).clamp(0.0, 1.0);
        let bottom = ((f - 0.55) / 0.45).clamp(0.0, 1.0);
        with_alpha(gel.light, 0.75 * bottom * bottom)
    });
    // The gloss: the sky in the clear coat over the top half, bright at the
    // top and fading to a hard edge where the coat turns away.
    let ix = (r * 0.38).max(rim + 1.5).min(body_rect.width * 0.2);
    let gh = (h * 0.47 - rim).max(1.0);
    let gloss_rect = Rect::new(
        body_rect.x + ix,
        body_rect.y + rim * 0.5 + 0.5,
        body_rect.width - 2.0 * ix,
        gh,
    );
    let gr = (body_r - ix * 0.55).clamp(0.0, gh * 0.5);
    let gloss = rounded_rect(gloss_rect, [gr, gr, gr * 0.7, gr * 0.7], arc_segments(gr));
    let strength = 1.0 - 0.45 * press;
    mesh.vertical(
        &gloss,
        gloss_rect.y,
        gloss_rect.bottom(),
        &[
            (0.0, white(0.95 * strength)),
            (0.55, white(0.55 * strength)),
            (1.0, white(0.16 * strength)),
        ],
    );
    mesh
}

/// The label's style on a gel.
fn gel_text_style(ui: &Ui, size: f32, color: Color) -> Style {
    Style {
        foreground: color,
        font_size: size,
        font_weight: 700,
        text_padding: 0.0,
        text_align: TextAlign::Center,
        overflow: TextOverflow::Ellipsis,
        ..ui.theme.text.clone()
    }
}

/// Text on a gel: engraved under a dark shadow so white reads on light gel.
fn gel_text(ui: &mut Ui, rect: Rect, text: &str, size: f32, gel: &Gel) {
    if text.is_empty() {
        return;
    }
    let shadow_color = if gel.text[0] + gel.text[1] + gel.text[2] > 1.5 {
        with_alpha(gel.deep, 0.75)
    } else {
        white(0.55)
    };
    let shadow = Rect::new(rect.x, rect.y + 1.0, rect.width, rect.height);
    let style = gel_text_style(ui, size, shadow_color);
    ui.with_style(style, |ui| ui.label(shadow, text));
    let style = gel_text_style(ui, size, gel.text);
    ui.with_style(style, |ui| ui.label(rect, text));
}

/// A glossy gel push button.
///
/// ```ignore
/// if GelButton::new("RACE").gel(Gel::LIME).selected(cursor == 0).show(ui, "race", rect).clicked { .. }
/// ```
#[derive(Clone, Copy, Debug)]
pub struct GelButton<'a> {
    label: &'a str,
    gel: Gel,
    radius: Option<f32>,
    font_size: Option<f32>,
    selected: bool,
    enabled: bool,
}

impl<'a> GelButton<'a> {
    pub fn new(label: &'a str) -> Self {
        Self {
            label,
            gel: Gel::AQUA,
            radius: None,
            font_size: None,
            selected: false,
            enabled: true,
        }
    }

    pub fn gel(mut self, gel: Gel) -> Self {
        self.gel = gel;
        self
    }

    /// Corner radius; a capsule by default.
    pub fn radius(mut self, radius: f32) -> Self {
        self.radius = Some(radius);
        self
    }

    pub fn font_size(mut self, size: f32) -> Self {
        self.font_size = Some(size);
        self
    }

    /// Ringed in the gel's glow: the menu cursor is on it.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Draw it in `rect` and say what the pointer did to it.
    pub fn show(&self, ui: &mut Ui, id: &str, rect: Rect) -> Response {
        let response = if self.enabled {
            ui.interact(id, rect)
        } else {
            Response::default()
        };
        let hover = ui.animate_bool(&format!("{id}/hover"), response.hovered, 0.12);
        let press = ui.animate_bool(&format!("{id}/press"), response.active, 0.06);
        // A disabled button takes no focus; a stale focus must not light it.
        let focused = self.enabled && ui.focused(id);
        let glow = ui.animate_bool(&format!("{id}/glow"), self.selected || focused, 0.18);
        let gel = if self.enabled {
            self.gel
        } else {
            self.gel.disabled()
        };
        let look = GelLook {
            radius: self.radius.unwrap_or(rect.height),
            hover,
            press,
            glow,
            ..GelLook::new(gel, 0.0)
        };
        paint_gel(ui, rect, &look);
        let size = self
            .font_size
            .unwrap_or((rect.height * 0.4).clamp(11.0, 30.0));
        let text_rect = Rect::new(rect.x, rect.y + press, rect.width, rect.height);
        gel_text(ui, text_rect, self.label, size, &gel);
        response
    }
}

/// An Aqua-blue gel button: [`GelButton`] with its defaults.
pub fn gel_button(ui: &mut Ui, id: &str, rect: Rect, label: &str) -> Response {
    GelButton::new(label).show(ui, id, rect)
}

/// A gel capsule holding a short text: a tag, a position badge, a lap
/// counter. Not interactive.
#[derive(Clone, Copy, Debug)]
pub struct Pill<'a> {
    text: &'a str,
    gel: Gel,
    font_size: Option<f32>,
    glow: f32,
}

impl<'a> Pill<'a> {
    pub fn new(text: &'a str) -> Self {
        Self {
            text,
            gel: Gel::AQUA,
            font_size: None,
            glow: 0.0,
        }
    }

    pub fn gel(mut self, gel: Gel) -> Self {
        self.gel = gel;
        self
    }

    pub fn font_size(mut self, size: f32) -> Self {
        self.font_size = Some(size);
        self
    }

    /// A halo of the gel's glow, 0 to 1.
    pub fn glow(mut self, glow: f32) -> Self {
        self.glow = glow;
        self
    }

    /// The width the pill wants for its text at `height`.
    pub fn width(&self, ui: &Ui, height: f32) -> f32 {
        let size = self.font_size.unwrap_or((height * 0.5).clamp(10.0, 28.0));
        Label::new().size(size).weight(700).width(ui, self.text) + height
    }

    pub fn show(&self, ui: &mut Ui, rect: Rect) {
        let look = GelLook {
            glow: self.glow,
            shadow: 0.8,
            ..GelLook::new(self.gel, rect.height)
        };
        paint_gel(ui, rect, &look);
        let size = self
            .font_size
            .unwrap_or((rect.height * 0.5).clamp(10.0, 28.0));
        gel_text(ui, rect, self.text, size, &self.gel);
    }
}

/// A gel pill with `text`.
pub fn pill(ui: &mut Ui, rect: Rect, text: &str, gel: Gel) {
    Pill::new(text).gel(gel).show(ui, rect);
}

/// The clear, dark glass an unlit orb is made of: a socket waiting for its
/// gel.
const SOCKET: Gel = Gel {
    deep: [0.02, 0.12, 0.28, 0.75],
    base: [0.08, 0.26, 0.48, 0.45],
    light: [0.55, 0.9, 1.0, 0.45],
    text: [1.0; 4],
};

/// A glossy gel sphere around `center`: lit 1 glows in `gel`, lit 0 is an
/// empty glass socket, and anything between fades from one to the other.
/// Power pips, the dial's hub, status lights.
pub fn orb(ui: &mut Ui, center: Point, radius: f32, gel: Gel, lit: f32) {
    let lit = lit.clamp(0.0, 1.0);
    let mixed = Gel {
        deep: mix(SOCKET.deep, gel.deep, lit),
        base: mix(SOCKET.base, gel.base, lit),
        light: mix(SOCKET.light, gel.light, lit),
        text: gel.text,
    };
    let box_at = |grow: f32, dy: f32| {
        Rect::new(
            center.x - radius - grow,
            center.y - radius - grow + dy,
            2.0 * (radius + grow),
            2.0 * (radius + grow),
        )
    };
    ui.shadow_box(box_at(0.0, radius * 0.18), radius, radius * 0.45, SHADOW);
    if lit > 0.0 {
        ui.shadow_box(
            box_at(radius * 0.15, 0.0),
            radius * 1.15,
            radius * 0.9,
            with_alpha(gel.light, 0.75 * lit),
        );
    }
    orb_mesh(center, radius, &mixed).draw(ui);
}

/// A gel sphere's mesh.
pub fn orb_mesh(center: Point, radius: f32, gel: &Gel) -> Mesh {
    let mut mesh = Mesh::new();
    mesh.fill(&circle(center, radius), gel.deep);
    let rim = (radius * 0.07).clamp(0.75, 2.0);
    let body = circle(center, radius - rim);
    // Light enters at the top and glows out of the bottom.
    let mut glow = Mesh::new();
    glow.radial(
        Point::new(center.x, center.y + radius * 0.55),
        [radius * 1.5, radius * 1.5],
        0.0,
        &[(0.0, gel.light), (0.45, gel.base), (1.0, gel.deep)],
    );
    mesh.append(glow.clipped(&body));
    // The window in the coat: an ellipse on the top half.
    let gloss_center = Point::new(center.x, center.y - radius * 0.42);
    let gloss = ellipse(gloss_center, [radius * 0.64, radius * 0.44], 0.0, 32);
    mesh.vertical(
        &gloss,
        gloss_center.y - radius * 0.44,
        gloss_center.y + radius * 0.44,
        &[(0.0, white(0.92)), (1.0, white(0.08))],
    );
    mesh
}
