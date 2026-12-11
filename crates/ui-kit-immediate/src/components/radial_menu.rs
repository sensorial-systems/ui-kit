//! A radial (pie) menu: rings of options round a point, each option a
//! sector of its ring.
//!
//! Every ring is a whole circle shared out evenly among its options, the
//! first centred straight up (or at [`RadialMenu::start`]) and the rest
//! going clockwise: a ring of two is an upper and a lower half, a ring of
//! four is a top, a right, a bottom and a left quarter. The pointer picks
//! by angle, so all of a sector answers to it, not only its icon; and past
//! the outermost ring, up to [`RadialMenu::reach`], the outermost ring's
//! options still answer.
//!
//! The menu keeps no state: which rings it shows is the caller's, passed
//! every frame (a ring of groups, say, and the ring of the group opened by
//! a click on one). What happened comes back in a [`RadialMenuResponse`].
use super::charts::arc;
use super::theme::{faded, with_alpha};
use super::Label;
use crate::icon::Icon;
use crate::svg::Svg;
use crate::vector::circle;
use crate::{Area, CursorIcon, Insets, Response, Ui};
use std::f32::consts::{PI, TAU};
use ui_kit_core::{Point, Rect};

/// What an option of a [`RadialMenu`] is drawn with.
#[derive(Clone, Copy, Debug)]
pub enum RadialIcon<'a> {
    Icon(Icon),
    Svg(&'a Svg),
}

/// One option of a ring of a [`RadialMenu`].
#[derive(Clone, Copy, Debug)]
pub struct RadialItem<'a> {
    /// Its control's id: focus, keyboard activation and tests find it by
    /// this, at its icon.
    pub id: &'a str,
    pub label: &'a str,
    pub icon: Option<RadialIcon<'a>>,
    /// What its tooltip says, if anything.
    pub tip: Option<&'a str>,
    /// Lit with the accent: the tool in hand, the group open.
    pub selected: bool,
    /// Faded and inert unless set.
    pub enabled: bool,
}

impl<'a> RadialItem<'a> {
    pub fn new(id: &'a str, label: &'a str) -> Self {
        Self {
            id,
            label,
            icon: None,
            tip: None,
            selected: false,
            enabled: true,
        }
    }

    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(RadialIcon::Icon(icon));
        self
    }

    pub fn svg(mut self, svg: &'a Svg) -> Self {
        self.icon = Some(RadialIcon::Svg(svg));
        self
    }

    pub fn tip(mut self, tip: &'a str) -> Self {
        self.tip = Some(tip);
        self
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }
}

/// What a [`RadialMenu`] did this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RadialMenuResponse {
    /// The option under the pointer: its ring (0 the innermost) and its
    /// place in the ring.
    pub hovered: Option<(usize, usize)>,
    /// The option clicked, or activated from the keyboard.
    pub picked: Option<(usize, usize)>,
    /// The middle was clicked, or the pointer pressed beyond the menu's
    /// reach: the menu should close.
    pub dismissed: bool,
}

/// Rings of options round a point; see the [module](self).
#[derive(Clone, Debug)]
pub struct RadialMenu<'a> {
    id: &'a str,
    center: Point,
    rings: Vec<&'a [RadialItem<'a>]>,
    hole: f32,
    widths: Vec<f32>,
    gap: f32,
    start: f32,
    reach: f32,
    close: Option<(&'a str, &'a str)>,
    backdrop: bool,
}

/// How wide a ring is unless [`RadialMenu::ring_widths`] says otherwise:
/// the first, then every one after it.
const FIRST_WIDTH: f32 = 70.0;
const OUTER_WIDTH: f32 = 84.0;

impl<'a> RadialMenu<'a> {
    /// A menu round `center` with its `rings`, the innermost first. `id`
    /// names the menu's own control, which takes the pointer over all of it.
    pub fn new(id: &'a str, center: Point, rings: Vec<&'a [RadialItem<'a>]>) -> Self {
        Self {
            id,
            center,
            rings,
            hole: 40.0,
            widths: Vec::new(),
            gap: 4.0,
            start: -PI * 0.5,
            reach: 32.0,
            close: None,
            backdrop: true,
        }
    }

    /// The radius of the hole in the middle.
    pub fn hole(mut self, radius: f32) -> Self {
        self.hole = radius;
        self
    }

    /// Each ring's width, the innermost first; a ring past the end of
    /// `widths` takes its last.
    pub fn ring_widths(mut self, widths: &[f32]) -> Self {
        self.widths = widths.to_vec();
        self
    }

    /// The space between rings, and between the sectors of a ring.
    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = gap;
        self
    }

    /// The angle, in radians clockwise from the right, every ring's first
    /// option is centred on. Straight up unless set.
    pub fn start(mut self, angle: f32) -> Self {
        self.start = angle;
        self
    }

    /// How far past the outermost ring the pointer still picks from it; a
    /// press beyond dismisses the menu.
    pub fn reach(mut self, reach: f32) -> Self {
        self.reach = reach;
        self
    }

    /// Make the middle a close button: its control's `id`, and its tooltip.
    pub fn close(mut self, id: &'a str, tip: &'a str) -> Self {
        self.close = Some((id, tip));
        self
    }

    /// Whether a faint disc is drawn behind the rings (it is unless told).
    pub fn backdrop(mut self, backdrop: bool) -> Self {
        self.backdrop = backdrop;
        self
    }

    fn width(&self, ring: usize) -> f32 {
        let default = if ring == 0 { FIRST_WIDTH } else { OUTER_WIDTH };
        self.widths
            .get(ring)
            .or(self.widths.last())
            .copied()
            .unwrap_or(default)
    }

    /// Each ring's inner and outer radius.
    fn bands(&self) -> Vec<(f32, f32)> {
        let mut inner = self.hole + self.gap;
        (0..self.rings.len())
            .map(|r| {
                let band = (inner, inner + self.width(r));
                inner = band.1 + self.gap;
                band
            })
            .collect()
    }

    /// The radius the menu draws out to.
    pub fn radius(&self) -> f32 {
        self.bands().last().map_or(self.hole, |b| b.1)
    }

    /// Which sector of a ring of `count` the angle `angle` falls in.
    fn sector(&self, angle: f32, count: usize) -> usize {
        let step = TAU / count as f32;
        let along = (angle - self.start + step * 0.5).rem_euclid(TAU);
        ((along / step) as usize).min(count - 1)
    }

    /// The option at `pointer`, if any.
    fn hit(&self, pointer: Point, bands: &[(f32, f32)]) -> Option<(usize, usize)> {
        let (dx, dy) = (pointer.x - self.center.x, pointer.y - self.center.y);
        let distance = dx.hypot(dy);
        let last = bands.len().checked_sub(1)?;
        let ring = bands.iter().position(|&(inner, outer)| {
            distance >= inner - self.gap * 0.5 && distance < outer + self.gap * 0.5
        });
        let ring = match ring {
            Some(r) => r,
            None if distance >= bands[last].1 && distance <= bands[last].1 + self.reach => last,
            None => return None,
        };
        let items = self.rings[ring];
        if items.is_empty() {
            return None;
        }
        let k = self.sector(dy.atan2(dx), items.len());
        items[k].enabled.then_some((ring, k))
    }

    /// Draws the menu round its centre, held inside `area`: the room it's
    /// given to pop up over (a float, or the part of the page it covers).
    pub fn show(&self, ui: &mut Ui, area: Area) -> RadialMenuResponse {
        area.show(ui, |ui, _| self.paint(ui))
    }

    fn paint(&self, ui: &mut Ui) -> RadialMenuResponse {
        let p = ui.theme.palette;
        let bands = self.bands();
        let radius = self.radius();
        let c = self.center;
        let mut response = RadialMenuResponse::default();

        // The menu's own control, over all of it and its reach: it takes the
        // press, so what is under the menu does not.
        let outer = radius + self.reach;
        let whole = Rect::new(c.x - outer, c.y - outer, outer * 2.0, outer * 2.0);
        let menu = ui.interact(self.id, whole);
        let pointer = ui.input().pointer.map(|q| Point::new(q.x, q.y));
        let over = pointer.filter(|_| menu.hovered || menu.active);
        let distance = over.map(|q| (q.x - c.x).hypot(q.y - c.y));
        let hit = over.and_then(|q| self.hit(q, &bands));
        let in_hole = distance.is_some_and(|d| d < self.hole);
        let press_away = ui.pressed()
            && pointer.is_some_and(|q| (q.x - c.x).hypot(q.y - c.y) > outer);
        response.hovered = hit;
        if menu.clicked {
            if let Some(h) = hit {
                response.picked = Some(h);
            } else if in_hole && self.close.is_some() {
                response.dismissed = true;
            }
        }
        response.dismissed |= press_away;

        if self.backdrop {
            circle(ui, c, radius + self.gap, with_alpha(p.background, 0.82));
        }

        for (r, (items, &(inner, outer))) in self.rings.iter().zip(&bands).enumerate() {
            if items.is_empty() {
                continue;
            }
            let step = TAU / items.len() as f32;
            let middle_radius = (inner + outer) * 0.5;
            for (k, item) in items.iter().enumerate() {
                let mid = self.start + k as f32 * step;
                // The gap between sectors is as wide at the inner edge as at
                // the outer: half of it off each side, as an angle.
                let half_gap = if items.len() > 1 { self.gap * 0.5 / inner.max(1.0) } else { 0.0 };
                let (from, to) = (mid - step * 0.5 + half_gap, mid + step * 0.5 - half_gap);
                let hovered = hit == Some((r, k));
                let pressed = hovered && menu.active;
                let fill = if !item.enabled {
                    faded(p.surface, 0.6)
                } else if item.selected {
                    with_alpha(p.accent, if pressed { 0.42 } else if hovered { 0.34 } else { 0.22 })
                } else if pressed {
                    p.border
                } else if hovered {
                    p.raised
                } else {
                    with_alpha(p.surface, 0.92)
                };
                arc(ui, c, outer, outer - inner, from, to, fill);
                if item.selected {
                    // A rim of the accent along its outer edge.
                    arc(ui, c, outer, 2.5, from, to, with_alpha(p.accent, 0.85));
                } else if hovered && item.enabled {
                    arc(ui, c, outer, 2.5, from, to, with_alpha(p.text, 0.35));
                }

                // Its icon and label, at the middle of the sector.
                let at = Point::new(c.x + mid.cos() * middle_radius, c.y + mid.sin() * middle_radius);
                let color = if !item.enabled {
                    faded(p.muted, 0.5)
                } else if item.selected {
                    p.accent
                } else {
                    p.text
                };
                let size = ((outer - inner) * 0.34).clamp(14.0, 26.0);
                let label_height = 12.0;
                let has_label = !item.label.is_empty();
                let icon_y = if has_label { at.y - (size + label_height) * 0.5 + size * 0.5 } else { at.y };
                let icon_rect = Rect::new(at.x - size * 0.5, icon_y - size * 0.5, size, size);
                // The option's own control, at its icon: focus and the keyboard
                // reach it, and it is where a test clicks it. The pointer is
                // the menu's (claimed first), which picks by angle.
                let own = if item.enabled {
                    let target = icon_rect.inset_by(Insets::all(-6.0));
                    let own = ui.interact(item.id, target);
                    if let Some(tip) = item.tip {
                        ui.tooltip(item.id, tip);
                    }
                    own
                } else {
                    Response::default()
                };
                if own.clicked && !menu.clicked {
                    response.picked = Some((r, k));
                }
                match item.icon {
                    Some(RadialIcon::Icon(icon)) => icon.paint(ui, icon_rect, color),
                    Some(RadialIcon::Svg(svg)) => svg.paint_tinted(ui, icon_rect, color),
                    None => {}
                }
                if has_label {
                    // As wide as the sector is across at its middle, less a margin.
                    let chord = 2.0 * middle_radius * ((step * 0.5).min(PI * 0.5)).sin();
                    let width = (chord - 10.0).clamp(24.0, 120.0);
                    let y = if item.icon.is_some() { icon_rect.bottom() + 2.0 } else { at.y - label_height * 0.5 };
                    Label::new()
                        .size(10.0)
                        .weight(600)
                        .color(faded(color, 0.9))
                        .centered()
                        .ellipsis()
                        .paint(ui, Rect::new(at.x - width * 0.5, y, width, label_height), item.label);
                }
            }
        }

        // The middle: a close button, if asked for.
        if let Some((id, tip)) = self.close {
            let hovered = in_hole && hit.is_none();
            let fill = if hovered && menu.active {
                p.border
            } else if hovered {
                p.raised
            } else {
                with_alpha(p.surface, 0.92)
            };
            circle(ui, c, self.hole - 2.0, fill);
            let size = (self.hole * 0.6).clamp(12.0, 22.0);
            let icon_rect = Rect::new(c.x - size * 0.5, c.y - size * 0.5, size, size);
            let own = ui.interact(id, icon_rect.inset_by(Insets::all(-6.0)));
            ui.tooltip(id, tip);
            if own.clicked && !menu.clicked {
                response.dismissed = true;
            }
            Icon::Close.paint(ui, icon_rect, if hovered { p.text } else { p.muted });
        }

        if hit.is_some() || (in_hole && self.close.is_some()) {
            ui.set_cursor(CursorIcon::Pointer);
        }
        response
    }
}
