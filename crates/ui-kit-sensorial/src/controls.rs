//! The look's own controls, moving by its springs: a pill that is white
//! and solid when it is the one thing to press and glass when it is not, a
//! link underlined in the spectrum, a glass card that lifts and lights up
//! under the pointer, and the wide-spaced capitals over a heading.
//!
//! They keep what moves them in a [`Springs`] the application owns and
//! steps once a frame, and return the [`Response`] for the application to
//! act on.

use ui_kit_core::{Point, Rect};
use ui_kit_immediate::{Area, CursorIcon, Insets, Response, Ui};

use crate::color::{faded, INK, PAPER, WHITE};
use crate::glass::GlassLook;
use crate::motion::{Springs, HOVER, PRESS};
use crate::paint::{self, arrow_down, arrow_out, arrow_right, spectral_line};
use crate::typography::{self, scale, Type};

/// Scale `rect` about its centre.
pub fn grow(rect: Rect, by: f32) -> Rect {
    let (dx, dy) = (
        rect.width * (1.0 - by) * 0.5,
        rect.height * (1.0 - by) * 0.5,
    );
    rect.inset_by(Insets::new(dx, dy, dx, dy))
}

/// `rect` moved `dy` down, its size kept.
fn lowered(rect: Rect, dy: f32) -> Rect {
    rect.inset_by(Insets::new(0.0, dy, 0.0, -dy))
}

/// How much a pill swells under the pointer: its shape at rest is this
/// much smaller than its room.
const SWELL: f32 = 0.03;

/// Where `pointer` is over `rect`, 0 to 1 each way.
pub fn pointer_in(pointer: Option<Point>, rect: Rect) -> Option<[f32; 2]> {
    let p = pointer?;
    Some([
        (p.x - rect.x) / rect.width.max(1.0),
        (p.y - rect.y) / rect.height.max(1.0),
    ])
}

/// How hovered `id` is, 0 to 1, springing as the look's things do; the
/// pointer turns into a hand over it.
pub fn hover(ui: &mut Ui, springs: &mut Springs, id: &str, response: Response) -> f32 {
    if response.hovered {
        ui.set_cursor(CursorIcon::Pointer);
    }
    springs.track(
        &format!("hover.{id}"),
        if response.hovered { 1.0 } else { 0.0 },
        HOVER,
    )
}

/// The pointer, unless it is a finger: glass lights up where a mouse is,
/// not where a finger was.
fn hovering(ui: &Ui) -> Option<Point> {
    let input = ui.input();
    input.pointer.filter(|_| input.touches.is_empty())
}

/// What a pill or link shows beside its label.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Glyph {
    #[default]
    None,
    /// On to somewhere.
    Right,
    /// Further down the page.
    Down,
    /// Out of the page, to another site.
    Out,
}

impl Glyph {
    fn paint(self, ui: &mut Ui, at: Point, size: f32, color: ui_kit_core::Color, nudge: f32) {
        let width = 1.7;
        match self {
            Glyph::None => {}
            Glyph::Right => arrow_right(ui, Point::new(at.x + nudge, at.y), size, color, width),
            Glyph::Down => arrow_down(ui, Point::new(at.x, at.y + nudge), size, color, width),
            Glyph::Out => arrow_out(
                ui,
                Point::new(at.x + nudge * 0.7, at.y - nudge * 0.7),
                size,
                color,
                width,
            ),
        }
    }
}

/// A pill with a label: white and solid when it is primary, glass when it
/// is not. It swells a little under the pointer and gives under a press.
#[derive(Clone, Copy, Debug)]
pub struct Pill<'a> {
    label: &'a str,
    primary: bool,
    glyph: Glyph,
    alpha: f32,
}

impl<'a> Pill<'a> {
    pub fn new(label: &'a str) -> Self {
        Self {
            label,
            primary: false,
            glyph: Glyph::None,
            alpha: 1.0,
        }
    }

    /// The one thing to press: solid white.
    pub fn primary(mut self, primary: bool) -> Self {
        self.primary = primary;
        self
    }

    pub fn glyph(mut self, glyph: Glyph) -> Self {
        self.glyph = glyph;
        self
    }

    /// How faded in it is, 0 to 1.
    pub fn alpha(mut self, alpha: f32) -> Self {
        self.alpha = alpha;
        self
    }

    /// How wide the pill is for its label; its room is [`Pill::reach`]
    /// wider.
    pub fn width(&self, ui: &Ui) -> f32 {
        let text = typography::text_width(ui, self.label, scale::BUTTON);
        text + if self.glyph == Glyph::None { 0.0 } else { 26.0 } + 48.0
    }

    /// The room round the pill its shadow falls in: a primary pill's
    /// shadow; none for glass. A pill given an area draws its shape
    /// inside this, and swells into the rest of it.
    pub fn reach(&self) -> Insets {
        if self.primary {
            Insets::new(24.0, 16.0, 24.0, 32.0)
        } else {
            Insets::ZERO
        }
    }

    /// Draw it in `area`: its shadow round the edge ([`Pill::reach`]), the
    /// pill inside that.
    pub fn show(&self, ui: &mut Ui, springs: &mut Springs, id: &str, area: Area) -> Response {
        if self.alpha <= 0.01 {
            return Response::default();
        }
        let reach = self.reach();
        area.show(ui, |ui, rect| {
            let room = rect.inset_by(reach);
            self.paint(ui, springs, id, grow(room, 1.0 / (1.0 + SWELL)))
        })
    }

    /// The pill at rest at `rect`, inside the area being drawn.
    fn paint(&self, ui: &mut Ui, springs: &mut Springs, id: &str, rect: Rect) -> Response {
        let alpha = self.alpha;
        let response = ui.interact(id, rect);
        let hover = hover(ui, springs, id, response);
        let press = springs.track(
            &format!("press.{id}"),
            if response.active { 1.0 } else { 0.0 },
            PRESS,
        );
        let shape = grow(rect, 1.0 + SWELL * hover - 0.04 * press);
        let radius = shape.height * 0.5;
        let kind = scale::BUTTON
            .color(if self.primary { INK } else { WHITE })
            .alpha(alpha);
        if self.primary {
            paint::shadow(ui, lowered(shape, 8.0), radius, 24.0, 0.35 * alpha);
            paint::fill(ui, shape, radius, faded(PAPER, alpha));
            if hover > 0.01 {
                // A band of the spectrum passing under the surface.
                spectral_line(
                    ui,
                    Point::new(shape.x + radius * 0.6, shape.y + shape.height - 1.5),
                    shape.width - radius * 1.2,
                    0.9 * hover * alpha,
                    1.5,
                );
            }
        } else {
            GlassLook::control(hover)
                .highlight_at(pointer_in(ui.input().pointer, shape))
                .opacity(alpha)
                .paint_at(ui, shape, radius);
        }
        let icon = if self.glyph == Glyph::None { 0.0 } else { 16.0 };
        let gap = if self.glyph == Glyph::None { 0.0 } else { 10.0 };
        let text_w = typography::text_width(ui, self.label, kind);
        let start = shape.x + (shape.width - text_w - gap - icon) * 0.5;
        typography::set(
            ui,
            shape.inset_by(Insets::new(
                start - shape.x,
                0.0,
                shape.right() - start - text_w - 4.0,
                0.0,
            )),
            self.label,
            kind,
        );
        let icon_at = Point::new(start + text_w + gap, shape.y + (shape.height - icon) * 0.5);
        self.glyph.paint(ui, icon_at, icon, kind.color, 3.0 * hover);
        response
    }
}

/// A link in text that lights up under the pointer, underlined in the
/// spectrum while it is, or while it is the `current` one.
#[derive(Clone, Copy, Debug)]
pub struct Link<'a> {
    label: &'a str,
    kind: Type,
    current: bool,
}

impl<'a> Link<'a> {
    pub fn new(label: &'a str) -> Self {
        Self {
            label,
            kind: scale::LINK,
            current: false,
        }
    }

    pub fn kind(mut self, kind: Type) -> Self {
        self.kind = kind;
        self
    }

    /// Where the page is now: lit and underlined.
    pub fn current(mut self, current: bool) -> Self {
        self.current = current;
        self
    }

    pub fn width(&self, ui: &Ui) -> f32 {
        typography::text_width(ui, self.label, self.kind)
    }

    /// The room round its text that takes the pointer, and holds its
    /// underline.
    pub const PAD: Insets = Insets::new(6.0, 4.0, 6.0, 4.0);

    /// How big an area it wants: its text and [`Link::PAD`] round it.
    pub fn size(&self, ui: &Ui) -> [f32; 2] {
        [
            self.width(ui) + Self::PAD.horizontal(),
            self.kind.line_height().max(20.0) + Self::PAD.vertical(),
        ]
    }

    /// Show it in `area`, its text [`Link::PAD`] inside it.
    pub fn show(&self, ui: &mut Ui, springs: &mut Springs, id: &str, area: Area) -> Response {
        area.show(ui, |ui, rect| self.paint(ui, springs, id, rect))
    }

    fn paint(&self, ui: &mut Ui, springs: &mut Springs, id: &str, rect: Rect) -> Response {
        let kind = self.kind;
        let width = self.width(ui);
        let height = kind.line_height().max(20.0);
        let text_at = rect.inset_by(Self::PAD);
        let at = Point::new(text_at.x, text_at.y);
        let response = ui.interact(id, rect);
        let hover = hover(ui, springs, id, response);
        let base = kind.color[3];
        let lit = if self.current {
            1.0
        } else {
            base + (1.0 - base) * hover
        };
        let shown = Type {
            color: [kind.color[0], kind.color[1], kind.color[2], lit],
            ..kind
        };
        typography::set(
            ui,
            text_at.inset_by(Insets::new(0.0, 0.0, -2.0, text_at.height - height)),
            self.label,
            shown,
        );
        let underline = if self.current { 1.0 } else { hover };
        if underline > 0.01 && base > 0.01 {
            spectral_line(
                ui,
                Point::new(at.x + width * 0.5 * (1.0 - underline), at.y + height + 1.0),
                width * underline,
                0.9 * base.max(0.5),
                1.2,
            );
        }
        response
    }
}

/// A glass card that lifts towards the pointer and lights up where it is,
/// over a soft shadow.
#[derive(Clone, Copy, Debug)]
pub struct GlassCard {
    radius: f32,
    alpha: f32,
    strong: bool,
    speed: f32,
    pointer: Option<Option<Point>>,
}

/// A card as [`GlassCard::show`] drew it.
#[derive(Debug)]
pub struct Shown {
    /// The card, lifted: what's on it is cut from this.
    pub area: Area,
    pub response: Response,
    /// How hovered it is, 0 to 1: for what is on it to light up with it.
    pub hover: f32,
}

impl GlassCard {
    pub fn new(radius: f32) -> Self {
        Self {
            radius,
            alpha: 1.0,
            strong: false,
            speed: 0.0,
            pointer: None,
        }
    }

    /// How faded in it is, 0 to 1.
    pub fn alpha(mut self, alpha: f32) -> Self {
        self.alpha = alpha;
        self
    }

    /// A card that leads: lifted higher, with a wider rim and shadow.
    pub fn strong(mut self, strong: bool) -> Self {
        self.strong = strong;
        self
    }

    /// How fast the page under it moves, in CSS pixels a second: glass
    /// bends further while it does.
    pub fn moving(mut self, velocity: f32) -> Self {
        self.speed = (velocity.abs() / 2500.0).min(1.0);
        self
    }

    /// Where the pointer that lights it is, in place of the frame's own
    /// (`None` for none, as after a finger lifted).
    pub fn pointer(mut self, pointer: Option<Point>) -> Self {
        self.pointer = Some(pointer);
        self
    }

    /// How far its shadow blurs.
    fn blur(&self) -> f32 {
        if self.strong {
            48.0
        } else {
            36.0
        }
    }

    /// The room round the card its shadow falls in, and it lifts into: a
    /// card given an area draws its shadow there and the card inside this.
    pub fn reach(&self) -> Insets {
        // The shadow is the card drawn in 12 at the sides and 24 down,
        // 18 shorter, and blurred.
        let blur = self.blur();
        Insets::new(blur - 12.0, blur - 24.0, blur - 12.0, blur + 6.0)
    }

    /// Draw it in `area`: its shadow round the edge ([`GlassCard::reach`]),
    /// the card inside that, lifted as the pointer comes; what's on it is
    /// cut from [`Shown::area`].
    pub fn show(&self, ui: &mut Ui, springs: &mut Springs, id: &str, area: Area) -> Shown {
        let a = self.alpha;
        let reach = self.reach();
        let rest = area.rect().inset_by(reach);
        let response = ui.interact(id, rest);
        let hover = hover(ui, springs, id, response) * a;
        let lift = if self.strong { 6.0 } else { 4.0 } * hover;
        let lifted = Insets::new(
            reach.left,
            reach.top - lift,
            reach.right,
            reach.bottom + lift,
        );
        let pointer = self.pointer.unwrap_or_else(|| hovering(ui));
        area.canvas(ui, |ui, _| {
            paint::shadow(
                ui,
                rest.inset_by(Insets::new(12.0, 24.0, 12.0, -6.0)),
                self.radius,
                self.blur(),
                (0.32 + 0.15 * hover) * a,
            );
            let rect = lowered(rest, -lift);
            let mut look = GlassLook::card(hover).moving(self.speed);
            if self.strong {
                look = look.strong();
            }
            look.highlight_at(pointer_in(pointer, rect))
                .opacity(a)
                .paint_at(ui, rect, self.radius);
        });
        Shown {
            area: area.inset(lifted),
            response,
            hover,
        }
    }
}

/// Wide-spaced capitals with a stroke of the spectrum before them -- and
/// after them too, when `centered` in `area` -- drawn in as `a` goes 0 to 1,
/// on a line of `area` 16 tall from its top.
pub fn eyebrow(ui: &mut Ui, area: Area, label: &str, a: f32, centered: bool) {
    area.show(ui, |ui, rect| {
        let (x, y) = (rect.x, rect.y);
        let line_len = 28.0 * a;
        let kind = scale::EYEBROW;
        let w = typography::text_width(ui, label, kind);
        let line = |start: f32| {
            rect.inset_by(Insets::new(
                start - x,
                0.0,
                rect.right() - start - w - 4.0,
                rect.height - 16.0,
            ))
        };
        if centered {
            let start = x + (rect.width - w) * 0.5;
            spectral_line(
                ui,
                Point::new(start - 14.0 - line_len, y + 8.0),
                line_len,
                a,
                1.5,
            );
            typography::set(ui, line(start), label, kind.alpha(a));
            spectral_line(ui, Point::new(start + w + 14.0, y + 8.0), line_len, a, 1.5);
        } else {
            spectral_line(ui, Point::new(x, y + 8.0), line_len, a, 1.5);
            typography::set(ui, line(x + 42.0), label, kind.alpha(a));
        }
    });
}
