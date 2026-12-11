//! Room on screen that belongs to one thing.
//!
//! An [`Area`] can't be made from numbers, copied or cloned. A frame starts
//! with one, the page ([`Area::begin`], which begins the [`Ui`]'s frame);
//! every other is cut from it. So no two things are given the same room, and
//! nothing is given room outside what its parent had.
//!
//! What's drawn in an area stays in it: [`Area::show`] (and
//! [`Area::canvas`]) clip what the body draws to the area, so a component
//! that draws past its room is cut there rather than drawn over its
//! neighbour. A component placed by an area is cut from it, never handed a
//! rect made by hand; that's what keeps two of them apart.
//!
//! Cutting asks for room and may be refused: [`Area::take`] and
//! [`Area::split`] give `None` when what's asked for doesn't fit. What
//! happens then is decided where it's written -- leave it out, shorten it,
//! scroll it -- and drawing it over what's beside it is not one of the
//! choices.
//!
//! Floating things -- menus, popups, tooltips -- are the one place one thing
//! is drawn over another, and only on a layer above the page:
//! [`Area::float`] places one beside its anchor, inside the page, never
//! over the anchor and never over another float of the same frame, and
//! what's shown in it is drawn on [`Layer::OVERLAY`].

use crate::{
    Axis, Flex, HorizontalAlignment, Input, Insets, Layer, Placement, Size, Ui, VerticalAlignment,
};
use std::cell::RefCell;
use std::rc::Rc;
use ui_kit_core::Rect;

/// How much rounding may cost a cut before it's refused: given exactly
/// what it asks for, a cut must not fail on the last fraction of a pixel.
const SLACK: f32 = 0.5;

/// An edge of an [`Area`], to cut from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Top,
    Bottom,
    Left,
    Right,
}

impl Side {
    fn axis(self) -> Axis {
        match self {
            Side::Top | Side::Bottom => Axis::Vertical,
            Side::Left | Side::Right => Axis::Horizontal,
        }
    }
}

/// Room on screen that belongs to one thing. See the [module](self).
#[must_use = "an area is room given to something; drop it and the room is left empty"]
pub struct Area {
    rect: Rect,
    /// What of it can be seen: the view a scrolled area is shown through.
    /// Cut pieces keep their parent's.
    view: Option<Rect>,
    /// The layer a float is drawn on; `None` for the page's.
    layer: Option<Layer>,
    /// The frame it was cut from: its page, and the floats placed so far.
    frame: Rc<Frame>,
    /// How far past its edge what is drawn in it may be seen: the light it
    /// gives off and the shade it casts, never what it shows
    /// ([`Area::reaching`]). Pieces cut from it reach no further than
    /// their own edges unless given their own.
    reach: f32,
}

/// What every area of one frame shares.
#[derive(Debug)]
struct Frame {
    page: Rect,
    floats: RefCell<Vec<Rect>>,
    /// What [`Area::carve`] had to cut back, asked for and given.
    cut_back: RefCell<Vec<(Rect, Rect)>>,
}

impl std::fmt::Debug for Area {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Area")
            .field("rect", &self.rect)
            .field("view", &self.view)
            .field("layer", &self.layer)
            .finish()
    }
}

impl Area {
    /// Begins `ui`'s frame with `input`, and gives the page: the whole of
    /// `input.viewport` (none, without one), for everything the frame draws
    /// to be cut from. The one way to have an area that isn't cut from
    /// another.
    pub fn begin(ui: &mut Ui, input: Input) -> Area {
        let page = input.viewport.unwrap_or_default();
        ui.begin(input);
        Area::root(page)
    }

    /// The page of a frame a test [`Harness`](crate::Harness) has begun --
    /// it begins each frame itself -- at `viewport`, the harness's. For tests
    /// outside this crate (the `testing` feature); an application has
    /// [`Area::begin`].
    #[cfg(feature = "testing")]
    pub fn for_harness(viewport: Rect) -> Area {
        Area::root(viewport)
    }

    /// A page of its own, `rect`: for this crate's tests and for
    /// [`Area::begin`].
    pub(crate) fn root(rect: Rect) -> Self {
        let rect = rect.normalized();
        Self {
            rect,
            view: None,
            layer: None,
            frame: Rc::new(Frame {
                page: rect,
                floats: RefCell::new(Vec::new()),
                cut_back: RefCell::new(Vec::new()),
            }),
            reach: 0.0,
        }
    }

    /// A piece of this one at `rect`, kept inside it.
    fn piece(&self, rect: Rect) -> Area {
        Area {
            reach: 0.0,
            rect: within(rect, self.rect),
            view: self.view,
            layer: self.layer,
            frame: self.frame.clone(),
        }
    }

    /// What of it can be seen: all of it, unless it's scrolled content
    /// shown through a smaller view.
    pub fn visible(&self) -> Rect {
        let Some(view) = self.view else { return self.rect };
        let seen = self.rect.intersect(view);
        if seen.width > 0.0 && seen.height > 0.0 {
            seen
        } else {
            // Scrolled wholly out of its view: nothing of it is seen, and
            // that nothing is in the view, not off where it is scrolled to.
            Rect::new(seen.x.clamp(view.x, view.right()), seen.y.clamp(view.y, view.bottom()), 0.0, 0.0)
        }
    }

    /// Draws `body` in it, held inside it: whatever `body` draws past the
    /// area is cut at its edge. `body` is given where the area is. A float
    /// draws on its layer, over the page.
    pub fn show<R>(self, ui: &mut Ui, body: impl FnOnce(&mut Ui, Rect) -> R) -> R {
        self.draw(ui, body)
    }

    /// Draws `body` held inside it, as [`Area::show`] does, and keeps it: a
    /// canvas -- a chart, a curve, a graph -- whose own marks may cross one
    /// another but never leave it, or a backdrop under the pieces cut from
    /// it after.
    pub fn canvas<R>(&self, ui: &mut Ui, body: impl FnOnce(&mut Ui, Rect) -> R) -> R {
        self.draw(ui, body)
    }

    fn draw<R>(&self, ui: &mut Ui, body: impl FnOnce(&mut Ui, Rect) -> R) -> R {
        let (rect, mut clip) = (self.rect, self.visible());
        if self.reach > 0.0 {
            // Its light and shade fall past its edge, but never off the
            // page, nor out of the view it is scrolled in.
            let r = self.reach;
            let reached = Rect::new(clip.x - r, clip.y - r, clip.width + 2.0 * r, clip.height + 2.0 * r);
            clip = reached.intersect(self.view.unwrap_or(self.frame.page));
        }
        match self.layer {
            // A float is over everything, whatever clips where it was asked
            // for: only its own room cuts it.
            Some(layer) => ui.with_layer(layer, |ui| {
                ui.unclipped(|ui| ui.with_clip(clip, |ui| body(ui, rect)))
            }),
            None => ui.with_clip(clip, |ui| body(ui, rect)),
        }
    }

    /// Where it is, to read: what's drawn in it goes here.
    pub fn rect(&self) -> Rect {
        self.rect
    }

    /// The same room, but what is drawn in it may be seen `reach` past its
    /// edge (never off the page): for what lights up or shades what is round
    /// it -- a lit control's glow, a panel's drop shadow -- where its room is
    /// set by a layout and its light falls on the gap and the neighbours, as
    /// light does. Its room, and what is cut from it, are unchanged: what it
    /// shows is still kept to it (the audit finds what is not).
    pub fn reaching(mut self, reach: f32) -> Area {
        self.reach = reach.max(0.0);
        self
    }

    pub fn width(&self) -> f32 {
        self.rect.width
    }

    pub fn height(&self) -> f32 {
        self.rect.height
    }

    /// How long it is along `axis`.
    pub fn length(&self, axis: Axis) -> f32 {
        match axis {
            Axis::Horizontal => self.rect.width,
            Axis::Vertical => self.rect.height,
        }
    }

    /// `length` off `side`, `gap` left between it and what remains; `None`,
    /// and nothing taken, when there isn't that much.
    pub fn take(&mut self, side: Side, length: f32, gap: f32) -> Option<Area> {
        if length > self.length(side.axis()) + SLACK {
            return None;
        }
        Some(self.take_at_most(side, length, gap))
    }

    /// `length` off `side`, or what there is if that's less.
    pub fn take_at_most(&mut self, side: Side, length: f32, gap: f32) -> Area {
        let length = length.max(0.0);
        let (taken, rest) = match side {
            Side::Top => self.rect.split_top(length, gap),
            Side::Left => self.rect.split_left(length, gap),
            Side::Bottom => {
                let (rest, taken) = self.rect.split_bottom(length, gap);
                (taken, rest)
            }
            Side::Right => {
                let (rest, taken) = self.rect.split_right(length, gap);
                (taken, rest)
            }
        };
        let taken = self.piece(taken);
        self.rect = rest;
        taken
    }

    /// Leaves `amount` empty at `side`.
    pub fn skip(&mut self, side: Side, amount: f32) {
        drop(self.take_at_most(side, amount, 0.0));
    }

    /// Cut along `axis` into pieces as `sizes` say, `gap` apart, solved by
    /// [`Flex`]; `None` when the fixed sizes, the fills' minimums and the
    /// gaps need more than there is.
    pub fn split(self, axis: Axis, sizes: &[Size], gap: f32) -> Option<Vec<Area>> {
        let flex = match axis {
            Axis::Horizontal => Flex::row(gap),
            Axis::Vertical => Flex::column(gap),
        };
        if flex.measure(sizes) > self.length(axis) + SLACK {
            return None;
        }
        Some(
            flex.place(self.rect, sizes)
                .into_iter()
                .map(|rect| self.piece(rect))
                .collect(),
        )
    }

    /// [`Area::split`] into a known number of pieces, to take apart with a
    /// pattern: `let [icon, text] = area.split_n(Axis::Horizontal, [..], 8.0)?`.
    pub fn split_n<const N: usize>(
        self,
        axis: Axis,
        sizes: [Size; N],
        gap: f32,
    ) -> Option<[Area; N]> {
        let pieces = self.split(axis, &sizes, gap)?;
        pieces.try_into().ok()
    }

    /// `count` equal pieces along `axis`, `gap` apart: always there, if
    /// thin when there's little room.
    pub fn even(self, axis: Axis, count: usize, gap: f32) -> Vec<Area> {
        let sizes = vec![Size::FILL; count.max(1)];
        let flex = match axis {
            Axis::Horizontal => Flex::row(gap),
            Axis::Vertical => Flex::column(gap),
        };
        flex.place(self.rect, &sizes)
            .into_iter()
            .map(|rect| self.piece(rect))
            .collect()
    }

    /// Pieces at `rects`, worked out by the caller -- a game's controls,
    /// placed for the screen's shape and sliding in and out -- given as
    /// room only as far as they keep inside this one and off each other:
    /// each is kept inside it, then cut back off the pieces before it, to
    /// the most of it that's clear of them. So they're apart however the
    /// rects were worked out; where one had to be cut back, the frame
    /// keeps it ([`Area::cut_backs`]) for a test to find. A piece with
    /// nothing left is empty, and draws nothing.
    pub fn carve<const N: usize>(self, rects: [Rect; N]) -> [Area; N] {
        let mut given: Vec<Rect> = Vec::with_capacity(N);
        for asked in rects {
            let asked = within(asked.normalized(), self.rect);
            let mut room = asked;
            // Each cut makes it smaller, so there are at most as many as
            // there are pieces before it.
            for _ in 0..=given.len() {
                let Some(other) = given.iter().copied().find(|o| cross(room, *o)) else {
                    break;
                };
                room = clear_part(room, other);
            }
            if room != asked {
                self.frame.cut_back.borrow_mut().push((asked, room));
            }
            given.push(room);
        }
        let mut pieces = given.into_iter();
        std::array::from_fn(|_| {
            let rect = pieces.next().unwrap_or_default();
            Area {
                reach: 0.0,
                rect,
                view: self.view,
                layer: self.layer,
                frame: self.frame.clone(),
            }
        })
    }

    /// What [`Area::carve`] has had to cut back so far this frame: where
    /// each piece was asked for, and what it was given. None, where what
    /// was asked for kept apart.
    pub fn cut_backs(&self) -> Vec<(Rect, Rect)> {
        self.frame.cut_back.borrow().clone()
    }

    /// The same room on `layer`, over the page: a dialog, a sheet or a menu
    /// that covers the screen (or the part of it this area is) and takes
    /// the pointer from what's under it. Covering is what it's for, so it
    /// may only be on a dialog's layer or higher ([`Layer::MODAL`]): it is
    /// put there if asked for lower.
    pub fn cover(&self, layer: Layer) -> Area {
        Area {
            reach: 0.0,
            rect: self.rect,
            view: self.view,
            // Never under what it covers: a sheet over a sheet is over it.
            layer: Some(layer.max(Layer::MODAL).max(self.layer.unwrap_or(Layer::BASE))),
            frame: self.frame.clone(),
        }
    }

    /// With `insets` left empty round it.
    pub fn inset(self, insets: Insets) -> Area {
        self.piece(self.rect.inset_by(insets))
    }

    /// With `amount` left empty all round it.
    pub fn pad(self, amount: f32) -> Area {
        self.inset(Insets::all(amount))
    }

    /// A piece `width` by `height` placed in it as the alignments say;
    /// `None` when it's larger than this one.
    pub fn place(
        self,
        width: f32,
        height: f32,
        horizontal: HorizontalAlignment,
        vertical: VerticalAlignment,
    ) -> Option<Area> {
        if width > self.rect.width + SLACK || height > self.rect.height + SLACK {
            return None;
        }
        Some(self.place_at_most(width, height, horizontal, vertical))
    }

    /// A piece `width` by `height` placed in it as the alignments say, cut
    /// down to it if larger.
    pub fn place_at_most(
        self,
        width: f32,
        height: f32,
        horizontal: HorizontalAlignment,
        vertical: VerticalAlignment,
    ) -> Area {
        self.piece(self.rect.align(width, height, horizontal, vertical))
    }

    /// A piece `width` by `height` in the middle; `None` when it's larger.
    pub fn centered(self, width: f32, height: f32) -> Option<Area> {
        self.place(
            width,
            height,
            HorizontalAlignment::Center,
            VerticalAlignment::Center,
        )
    }

    /// Its full width, `height` tall, in the middle of it; cut down if taller.
    pub fn middle_band(self, height: f32) -> Area {
        let width = self.rect.width;
        self.place_at_most(
            width,
            height,
            HorizontalAlignment::Left,
            VerticalAlignment::Center,
        )
    }

    /// What a view holds when it scrolls along `axis`: `length` long that
    /// way (never shorter than the view) and as wide as the view across,
    /// starting `offset` before the view does -- `offset` kept between 0 and
    /// how far there is to scroll. Only what lies in the view is seen: the
    /// content, and everything cut from it, is shown through the view.
    pub fn scrolled(&self, axis: Axis, length: f32, offset: f32) -> Area {
        let view = self.rect;
        let length = length.max(self.length(axis));
        let offset = offset.clamp(0.0, length - self.length(axis));
        let rect = match axis {
            Axis::Horizontal => Rect::new(view.x - offset, view.y, length, view.height),
            Axis::Vertical => Rect::new(view.x, view.y - offset, view.width, length),
        };
        Area {
            reach: 0.0,
            rect,
            view: Some(self.visible()),
            layer: self.layer,
            frame: self.frame.clone(),
        }
    }

    /// Room for something floating `width` by `height` beside `anchor` --
    /// a menu under its button, a submenu beside its row -- on `placement`'s
    /// side, or another if that has more room for it; `gap` away from the
    /// anchor, inside the page, never over the anchor and never over a
    /// float placed earlier in the frame. Shorter (or narrower) than asked
    /// for when the page hasn't room for it: what's in it then scrolls.
    /// What's shown in it is drawn on [`Layer::OVERLAY`], over the page.
    pub fn float(
        &self,
        anchor: Rect,
        width: f32,
        height: f32,
        placement: Placement,
        gap: f32,
    ) -> Area {
        self.float_on(Layer::OVERLAY, anchor, width, height, placement, gap)
    }

    /// [`Area::float`], drawn on `layer` (a tooltip's, say).
    pub fn float_on(
        &self,
        layer: Layer,
        anchor: Rect,
        width: f32,
        height: f32,
        placement: Placement,
        gap: f32,
    ) -> Area {
        let page = self.frame.page;
        let mut floats = self.frame.floats.borrow_mut();
        let rect = place_float(
            page,
            anchor,
            &floats,
            width.max(0.0),
            height.max(0.0),
            placement,
            gap.max(0.0),
        );
        floats.push(rect);
        Area {
            reach: 0.0,
            rect,
            view: None,
            layer: Some(layer),
            frame: self.frame.clone(),
        }
    }

}

/// `rect` kept inside `bounds`: a cut never reaches out of what it was cut
/// from.
fn within(rect: Rect, bounds: Rect) -> Rect {
    let x = rect.x.clamp(bounds.x, bounds.right());
    let y = rect.y.clamp(bounds.y, bounds.bottom());
    let right = rect.right().clamp(x, bounds.right());
    let bottom = rect.bottom().clamp(y, bounds.bottom());
    Rect::new(x, y, right - x, bottom - y)
}

/// Things down a column, each as tall as it says it is at the column's
/// width, with room left above it. What's measured is what's drawn:
/// [`Column::height`] adds the items up for whoever gives the column its
/// room, and [`Column::show`] cuts each from that room in turn. An item
/// with no room left for it is left out, with those after it.
#[derive(Default)]
#[must_use]
pub struct Column<'a> {
    items: Vec<ColumnItem<'a>>,
}

type Draw<'a> = Box<dyn FnOnce(&mut Ui, Area) + 'a>;

struct ColumnItem<'a> {
    above: f32,
    height: f32,
    draw: Draw<'a>,
}

impl<'a> Column<'a> {
    pub fn new() -> Self {
        Self::default()
    }

    /// An item `height` tall, `above` under the one before it, drawn by
    /// `draw` in the room it's given.
    pub fn push(&mut self, above: f32, height: f32, draw: impl FnOnce(&mut Ui, Area) + 'a) {
        self.items.push(ColumnItem {
            above: above.max(0.0),
            height: height.max(0.0),
            draw: Box::new(draw),
        });
    }

    /// Room left empty above the next item.
    pub fn space(&mut self, amount: f32) {
        self.push(amount, 0.0, |_, _| {});
    }

    /// How tall it all is.
    pub fn height(&self) -> f32 {
        self.items.iter().map(|i| i.above + i.height).sum()
    }

    /// Draws the items down `area`, as many as it has room for.
    pub fn show(self, ui: &mut Ui, mut area: Area) {
        for item in self.items {
            if area.height() + SLACK < item.above + item.height {
                break;
            }
            area.skip(Side::Top, item.above);
            let place = area.take_at_most(Side::Top, item.height, 0.0);
            (item.draw)(ui, place);
        }
    }
}

trait Normalized {
    fn normalized(self) -> Self;
}

impl Normalized for Rect {
    /// No negative width or height, and nothing not a number.
    fn normalized(self) -> Rect {
        let finite = |v: f32| if v.is_finite() { v } else { 0.0 };
        Rect::new(
            finite(self.x),
            finite(self.y),
            finite(self.width).max(0.0),
            finite(self.height).max(0.0),
        )
    }
}

/// Where [`Area::float`] puts it: on `placement`'s side of `anchor` (or the
/// other, if that has more room for it), unless a float already placed is
/// in its way; then the other side, then the two across, the first with
/// nothing in its way; if each has, the one with the most room once cut
/// back off what's in its way. So it never covers the anchor or another
/// float, whatever is asked.
fn place_float(
    page: Rect,
    anchor: Rect,
    floats: &[Rect],
    width: f32,
    height: f32,
    placement: Placement,
    gap: f32,
) -> Rect {
    let sides = match placement {
        Placement::Below => [Placement::Below, Placement::Above, Placement::Right, Placement::Left],
        Placement::Above => [Placement::Above, Placement::Below, Placement::Right, Placement::Left],
        Placement::Right => [Placement::Right, Placement::Left, Placement::Below, Placement::Above],
        Placement::Left => [Placement::Left, Placement::Right, Placement::Below, Placement::Above],
    };
    let mut best: Option<Rect> = None;
    for side in sides {
        let (placed, side) = float_rect(page, anchor, width, height, side, gap);
        let rect = clear_of(placed, side, anchor, floats);
        if rect == placed {
            return rect;
        }
        let size = |r: Rect| r.width * r.height;
        if best.is_none_or(|b| size(rect) > size(b)) {
            best = Some(rect);
        }
    }
    best.unwrap_or_default()
}

/// The most of `room` clear of `other`: of what's left of it beside
/// `other` on each side, the largest.
fn clear_part(room: Rect, other: Rect) -> Rect {
    let parts = [
        Rect::new(room.x, room.y, (other.x - room.x).max(0.0), room.height),
        Rect::new(other.right(), room.y, (room.right() - other.right()).max(0.0), room.height),
        Rect::new(room.x, room.y, room.width, (other.y - room.y).max(0.0)),
        Rect::new(room.x, other.bottom(), room.width, (room.bottom() - other.bottom()).max(0.0)),
    ];
    parts
        .into_iter()
        .map(|part| within(part, room))
        .max_by(|a, b| (a.width * a.height).total_cmp(&(b.width * b.height)))
        .unwrap_or_default()
}

/// Whether `a` and `b` share more than an edge.
fn cross(a: Rect, b: Rect) -> bool {
    a.x < b.right() && b.x < a.right() && a.y < b.bottom() && b.y < a.bottom()
}

/// `rect`, which grows away from its anchor on `side`, cut back from its
/// far end until nothing of `anchor` and `floats` is in it; with no room,
/// if something reaches back to where it starts.
fn clear_of(mut rect: Rect, side: Placement, anchor: Rect, floats: &[Rect]) -> Rect {
    // Each cut shrinks it, so as many passes as there are things in its way.
    for _ in 0..=floats.len() {
        let Some(o) = std::iter::once(&anchor)
            .chain(floats)
            .copied()
            .find(|o| cross(rect, *o))
        else {
            return rect;
        };
        rect = match side {
            Placement::Below => Rect {
                height: (o.y - rect.y).max(0.0),
                ..rect
            },
            Placement::Above => {
                let bottom = rect.bottom();
                let y = o.bottom().min(bottom);
                Rect::new(rect.x, y, rect.width, bottom - y)
            }
            Placement::Right => Rect {
                width: (o.x - rect.x).max(0.0),
                ..rect
            },
            Placement::Left => {
                let right = rect.right();
                let x = o.right().min(right);
                Rect::new(x, rect.y, right - x, rect.height)
            }
        };
    }
    rect
}

/// Where [`Area::float`] would put it, `placement`'s side or the other,
/// with nothing but the anchor in its way.
fn float_rect(
    screen: Rect,
    anchor: Rect,
    width: f32,
    height: f32,
    placement: Placement,
    gap: f32,
) -> (Rect, Placement) {
    // The room on each side of the anchor, inside the screen.
    let below = screen.bottom() - (anchor.bottom() + gap);
    let above = anchor.y - gap - screen.y;
    let right = screen.right() - (anchor.right() + gap);
    let left = anchor.x - gap - screen.x;
    // The preferred side, unless it hasn't room and the other has more.
    let (first, second, along) = match placement {
        Placement::Below => (below, above, height),
        Placement::Above => (above, below, height),
        Placement::Right => (right, left, width),
        Placement::Left => (left, right, width),
    };
    let flip = first < along && second > first;
    let side = match (placement, flip) {
        (Placement::Below, false) | (Placement::Above, true) => Placement::Below,
        (Placement::Above, false) | (Placement::Below, true) => Placement::Above,
        (Placement::Right, false) | (Placement::Left, true) => Placement::Right,
        (Placement::Left, false) | (Placement::Right, true) => Placement::Left,
    };
    let room = if flip { second } else { first }.max(0.0);
    // Slid along the anchor's edge to stay on screen.
    let slide = |start: f32, length: f32, lo: f32, hi: f32| {
        let length = length.min((hi - lo).max(0.0));
        (start.min(hi - length).max(lo), length)
    };
    // With no room on either side it's left with none, on the screen's edge.
    let on_screen = |rect: Rect| Rect {
        x: rect
            .x
            .clamp(screen.x, (screen.right() - rect.width).max(screen.x)),
        y: rect
            .y
            .clamp(screen.y, (screen.bottom() - rect.height).max(screen.y)),
        ..rect
    };
    let rect = on_screen(match side {
        Placement::Below | Placement::Above => {
            let (x, width) = slide(anchor.x, width, screen.x, screen.right());
            let height = height.min(room);
            let y = if side == Placement::Below {
                anchor.bottom() + gap
            } else {
                anchor.y - gap - height
            };
            Rect::new(x, y, width, height)
        }
        Placement::Right | Placement::Left => {
            let (y, height) = slide(anchor.y, height, screen.y, screen.bottom());
            let width = width.min(room);
            let x = if side == Placement::Right {
                anchor.right() + gap
            } else {
                anchor.x - gap - width
            };
            Rect::new(x, y, width, height)
        }
    });
    (rect, side)
}

/// Items of their own widths side by side, run on to the next line where a
/// line hasn't room for the next -- tags, chips, a row of buttons -- rather
/// than squeezed out at its end. An item wider than a line has a line of
/// its own, as wide as the line.
#[derive(Clone, Copy, Debug)]
pub struct Flow<'w> {
    widths: &'w [f32],
    line: f32,
    gap: f32,
    line_gap: f32,
}

impl<'w> Flow<'w> {
    /// Items `widths` wide on lines `line` tall, `gap` apart either way.
    pub fn new(widths: &'w [f32], line: f32, gap: f32) -> Self {
        Self {
            widths,
            line,
            gap,
            line_gap: gap,
        }
    }

    /// How far apart the lines are, if not `gap`.
    pub fn line_gap(mut self, gap: f32) -> Self {
        self.line_gap = gap;
        self
    }

    /// How many items each line holds, `width` wide.
    fn lines(&self, width: f32) -> Vec<usize> {
        let mut lines = Vec::new();
        let (mut count, mut used) = (0, 0.0);
        for &item in self.widths {
            let needed = if count == 0 {
                item
            } else {
                used + self.gap + item
            };
            if count > 0 && needed > width + SLACK {
                lines.push(count);
                (count, used) = (1, item);
            } else {
                count += 1;
                used = needed;
            }
        }
        if count > 0 {
            lines.push(count);
        }
        lines
    }

    /// How tall the items are `width` wide.
    pub fn height(&self, width: f32) -> f32 {
        let lines = self.lines(width).len().max(1) as f32;
        lines * self.line + (lines - 1.0) * self.line_gap
    }

    /// Each item's room in `rect`, line by line from its top.
    pub fn place(&self, rect: Rect) -> Vec<Rect> {
        let mut rooms = Vec::with_capacity(self.widths.len());
        let mut rest = rect;
        let mut items = self.widths.iter();
        for count in self.lines(rect.width) {
            let (mut line, below) = rest.split_top(self.line, self.line_gap);
            rest = below;
            for &width in items.by_ref().take(count) {
                let (room, after) = line.split_left(width, self.gap);
                rooms.push(room);
                line = after;
            }
        }
        rooms
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Input;

    fn inside(inner: Rect, outer: Rect) -> bool {
        inner.x >= outer.x - 0.01
            && inner.y >= outer.y - 0.01
            && inner.right() <= outer.right() + 0.01
            && inner.bottom() <= outer.bottom() + 0.01
    }

    fn apart(a: Rect, b: Rect) -> bool {
        // Room with nothing in it covers nothing.
        a.width <= 0.0 || a.height <= 0.0 || b.width <= 0.0 || b.height <= 0.0
            || a.right() <= b.x + 0.01
            || b.right() <= a.x + 0.01
            || a.bottom() <= b.y + 0.01
            || b.bottom() <= a.y + 0.01
    }

    #[test]
    fn cuts_are_apart_and_inside_what_they_were_cut_from() {
        let whole = Rect::new(10.0, 20.0, 300.0, 200.0);
        let mut area = Area::root(whole);
        let top = area.take(Side::Top, 40.0, 8.0).unwrap();
        let left = area.take(Side::Left, 60.0, 8.0).unwrap();
        let bottom = area.take(Side::Bottom, 30.0, 8.0).unwrap();
        let right = area.take(Side::Right, 50.0, 8.0).unwrap();
        let pieces = [
            top.rect(),
            left.rect(),
            bottom.rect(),
            right.rect(),
            area.rect(),
        ];
        for (i, a) in pieces.iter().enumerate() {
            assert!(inside(*a, whole), "{a:?}");
            for b in &pieces[i + 1..] {
                assert!(apart(*a, *b), "{a:?} and {b:?}");
            }
        }
    }

    #[test]
    fn a_cut_with_no_room_for_it_is_refused_and_takes_nothing() {
        let mut area = Area::root(Rect::new(0.0, 0.0, 100.0, 50.0));
        assert!(area.take(Side::Top, 60.0, 0.0).is_none());
        assert_eq!(area.rect(), Rect::new(0.0, 0.0, 100.0, 50.0));
        // Given exactly what it asks for, it isn't refused for rounding.
        assert!(area.take(Side::Top, 50.2, 0.0).is_some());
        assert_eq!(area.take_at_most(Side::Left, 500.0, 0.0).width(), 100.0);
    }

    #[test]
    fn a_split_that_does_not_fit_is_refused() {
        let area = || Area::root(Rect::new(0.0, 0.0, 100.0, 20.0));
        let sizes = [Size::Fixed(60.0), Size::Fixed(50.0)];
        assert!(area().split(Axis::Horizontal, &sizes, 0.0).is_none());
        let [a, b] = area()
            .split_n(Axis::Horizontal, [Size::Fixed(30.0), Size::FILL], 10.0)
            .unwrap();
        assert_eq!(a.rect(), Rect::new(0.0, 0.0, 30.0, 20.0));
        assert_eq!(b.rect(), Rect::new(40.0, 0.0, 60.0, 20.0));
    }

    #[test]
    fn insets_and_placing_stay_inside() {
        let whole = Rect::new(0.0, 0.0, 40.0, 40.0);
        assert!(inside(Area::root(whole).pad(30.0).rect(), whole));
        assert!(Area::root(whole).centered(50.0, 10.0).is_none());
        let middle = Area::root(whole).centered(20.0, 10.0).unwrap();
        assert_eq!(middle.rect(), Rect::new(10.0, 15.0, 20.0, 10.0));
        for piece in Area::root(whole).even(Axis::Horizontal, 7, 10.0) {
            assert!(inside(piece.rect(), whole));
        }
    }

    fn page(ui: &mut Ui, screen: Rect) -> Area {
        Area::begin(
            ui,
            Input {
                viewport: Some(screen),
                ..Default::default()
            },
        )
    }

    #[test]
    fn a_float_never_covers_its_anchor_and_stays_on_screen() {
        let screen = Rect::new(0.0, 0.0, 400.0, 300.0);
        let anchors = [
            Rect::new(10.0, 10.0, 80.0, 24.0),
            Rect::new(300.0, 260.0, 80.0, 24.0),
            Rect::new(150.0, 140.0, 100.0, 24.0),
            Rect::new(0.0, 0.0, 400.0, 300.0),
        ];
        let placements = [
            Placement::Below,
            Placement::Above,
            Placement::Right,
            Placement::Left,
        ];
        for anchor in anchors {
            for placement in placements {
                for (w, h) in [(120.0, 80.0), (500.0, 500.0), (0.0, 0.0)] {
                    // Each on a page of its own: no other float in its way.
                    let page = Area::root(screen);
                    let float = page.float(anchor, w, h, placement, 4.0).rect();
                    assert!(inside(float, screen), "{anchor:?} {placement:?}: {float:?}");
                    assert!(apart(float, anchor), "{anchor:?} {placement:?}: {float:?}");
                }
            }
        }
    }

    #[test]
    fn a_dropdown_near_the_bottom_opens_upwards_shortened_to_the_room() {
        let page = Area::root(Rect::new(0.0, 0.0, 400.0, 300.0));
        let button = Rect::new(20.0, 250.0, 100.0, 30.0);
        let menu = page.float(button, 160.0, 400.0, Placement::Below, 4.0).rect();
        assert_eq!(menu, Rect::new(20.0, 0.0, 160.0, 246.0));
    }

    #[test]
    fn scrolled_content_starts_before_its_view_and_no_further_than_its_end() {
        let view = Area::root(Rect::new(10.0, 0.0, 100.0, 50.0));
        let content = view.scrolled(Axis::Horizontal, 300.0, 40.0).rect();
        assert_eq!(content, Rect::new(-30.0, 0.0, 300.0, 50.0));
        let end = view.scrolled(Axis::Horizontal, 300.0, 900.0).rect();
        assert_eq!(end.right(), view.rect().right());
        let short = view.scrolled(Axis::Horizontal, 60.0, 40.0).rect();
        assert_eq!(short, view.rect());
    }

    #[test]
    fn a_flow_runs_on_to_the_next_line_rather_than_squeeze() {
        let widths = [100.0, 100.0, 100.0];
        let flow = Flow::new(&widths, 30.0, 10.0);
        assert_eq!(flow.height(400.0), 30.0);
        assert_eq!(flow.height(250.0), 70.0);
        let rooms = flow.place(Rect::new(0.0, 0.0, 250.0, 70.0));
        assert_eq!(rooms[1], Rect::new(110.0, 0.0, 100.0, 30.0));
        assert_eq!(rooms[2], Rect::new(0.0, 40.0, 100.0, 30.0));
        // Wider than the line: a line of its own, as wide as the line.
        let wide = [300.0, 50.0];
        let rooms = Flow::new(&wide, 30.0, 10.0).place(Rect::new(0.0, 0.0, 200.0, 70.0));
        assert_eq!(rooms[0].width, 200.0);
        assert_eq!(rooms[1].y, 40.0);
    }

    #[test]
    fn floats_of_a_frame_never_cover_one_another() {
        let screen = Rect::new(0.0, 0.0, 400.0, 300.0);
        let mut ui = Ui::default();
        // Menus, submenus and tooltips asked for all over the page, each as
        // big as it likes: none may cover another, nor its own anchor.
        let mut seed = 7u32;
        let mut next = || {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            (seed >> 8) as f32 / (1u32 << 24) as f32
        };
        for _ in 0..40 {
            let page = page(&mut ui, screen);
            let mut placed: Vec<(Rect, Rect)> = Vec::new();
            for _ in 0..8 {
                let anchor = Rect::new(next() * 380.0, next() * 280.0, 10.0 + next() * 60.0, 10.0 + next() * 30.0);
                let placement = [Placement::Below, Placement::Above, Placement::Right, Placement::Left]
                    [(next() * 4.0) as usize % 4];
                let float = page
                    .float(anchor, 20.0 + next() * 300.0, 20.0 + next() * 300.0, placement, 4.0)
                    .rect();
                assert!(inside(float, screen), "{float:?}");
                assert!(apart(float, anchor), "{float:?} over its anchor {anchor:?}");
                for (other, _) in &placed {
                    assert!(apart(float, *other), "{float:?} over {other:?}");
                }
                placed.push((float, anchor));
            }
        }
    }

    #[test]
    fn a_submenu_opens_beside_its_menu_not_over_it() {
        let mut ui = Ui::default();
        let page = page(&mut ui, Rect::new(0.0, 0.0, 400.0, 300.0));
        let menu = page
            .float(Rect::new(10.0, 10.0, 80.0, 24.0), 160.0, 200.0, Placement::Below, 4.0)
            .rect();
        // Its row is in the menu, so the menu is in the way to its right
        // only past the row: the submenu goes beside the menu.
        let row = Rect::new(menu.x, menu.y + 40.0, menu.width, 30.0);
        let sub = page.float(row, 140.0, 120.0, Placement::Right, 0.0).rect();
        assert!(apart(sub, menu), "{sub:?} over {menu:?}");
        assert_eq!(sub.x, menu.right());
    }

    #[test]
    fn what_is_drawn_in_an_area_is_cut_at_its_edge() {
        let mut ui = Ui::default();
        let mut page = page(&mut ui, Rect::new(0.0, 0.0, 200.0, 100.0));
        let left = page.take(Side::Left, 80.0, 10.0).unwrap();
        let right_room = page.rect();
        left.show(&mut ui, |ui, rect| {
            // Past its room, over where the right one is.
            ui.panel(Rect::new(rect.x, rect.y, 300.0, 40.0));
        });
        page.show(&mut ui, |ui, rect| ui.panel(rect));
        let commands = ui.end().to_vec();
        let first = commands[0].clip.unwrap();
        assert!(first.right() <= 80.0 + 0.01, "{first:?}");
        assert!(apart(first, right_room));
    }

    #[test]
    fn a_reaching_area_lets_its_light_out_but_keeps_its_room() {
        let mut ui = Ui::default();
        let page = page(&mut ui, Rect::new(0.0, 0.0, 300.0, 200.0));
        let [lamp, other] = page.carve([Rect::new(10.0, 10.0, 100.0, 50.0), Rect::new(130.0, 10.0, 100.0, 50.0)]);
        let lamp = lamp.reaching(16.0);
        assert_eq!(lamp.rect(), Rect::new(10.0, 10.0, 100.0, 50.0));
        lamp.show(&mut ui, |ui, r| ui.panel(Rect::new(r.x - 30.0, r.y - 30.0, r.width + 60.0, r.height + 60.0)));
        other.show(&mut ui, |ui, r| ui.panel(r));
        let commands = ui.end().to_vec();
        let clips: Vec<Rect> = commands.iter().filter_map(|c| c.clip).collect();
        // Seen 16 past its edge, but not off the page (its top and left).
        assert_eq!(clips[0], Rect::new(0.0, 0.0, 126.0, 76.0));
        assert_eq!(clips[1], Rect::new(130.0, 10.0, 100.0, 50.0));
    }

    #[test]
    fn content_scrolled_out_of_view_is_seen_as_nothing_inside_it() {
        let view = Rect::new(0.0, 0.0, 100.0, 100.0);
        let gone = Area { rect: Rect::new(0.0, 300.0, 100.0, 40.0), view: Some(view), ..Area::root(view) };
        let seen = gone.visible();
        assert_eq!((seen.width, seen.height), (0.0, 0.0));
        assert!(seen.x >= view.x && seen.x <= view.right() && seen.y >= view.y && seen.y <= view.bottom());
    }

    #[test]
    fn scrolled_content_is_seen_only_through_its_view() {
        let mut ui = Ui::default();
        let mut page = page(&mut ui, Rect::new(0.0, 0.0, 300.0, 200.0));
        let view = page.take(Side::Top, 50.0, 0.0).unwrap();
        let mut content = view.scrolled(Axis::Horizontal, 900.0, 100.0);
        let far = content.take(Side::Right, 100.0, 0.0).unwrap();
        // Scrolled out of the view: there, but not seen.
        assert!(far.rect().x > 300.0);
        assert_eq!(far.visible().width, 0.0);
        far.show(&mut ui, |ui, rect| ui.panel(rect));
        let clip = ui.end()[0].clip.unwrap();
        assert!(clip.width <= 0.01 || clip.x >= 300.0, "{clip:?}");
    }

    #[test]
    fn a_float_is_drawn_over_the_page_whatever_clips_where_it_was_asked_for() {
        let mut ui = Ui::default();
        let mut page = page(&mut ui, Rect::new(0.0, 0.0, 300.0, 200.0));
        let button = page.take(Side::Top, 30.0, 0.0).unwrap();
        button.canvas(&mut ui, |ui, rect| {
            let menu = button.float(rect, 120.0, 100.0, Placement::Below, 4.0);
            menu.show(ui, |ui, rect| ui.panel(rect));
        });
        let commands = ui.end().to_vec();
        let menu = commands.iter().find(|c| c.layer == Layer::OVERLAY).unwrap();
        assert_eq!(menu.clip.unwrap().height, 100.0);
    }

    #[test]
    fn carved_pieces_are_apart_and_inside_however_they_were_asked_for() {
        let whole = Rect::new(0.0, 0.0, 400.0, 300.0);
        let page = Area::root(whole);
        let [a, b, c, gone] = page.carve([
            Rect::new(-50.0, 10.0, 150.0, 280.0),
            Rect::new(80.0, 10.0, 100.0, 100.0),
            Rect::new(300.0, 200.0, 200.0, 200.0),
            Rect::new(0.0, 20.0, 50.0, 50.0),
        ]);
        let rooms = [a.rect(), b.rect(), c.rect(), gone.rect()];
        for (i, r) in rooms.iter().enumerate() {
            assert!(inside(*r, whole), "{r:?}");
            for o in &rooms[i + 1..] {
                assert!(apart(*r, *o), "{r:?} and {o:?}");
            }
        }
        // Kept inside the page: not a cut back. Over the first: cut back
        // to what's beside it.
        assert_eq!(a.rect(), Rect::new(0.0, 10.0, 100.0, 280.0));
        assert_eq!(b.rect(), Rect::new(100.0, 10.0, 80.0, 100.0));
        assert_eq!(gone.rect().width * gone.rect().height, 0.0);
        let cut = a.cut_backs();
        assert_eq!(cut.len(), 2, "{cut:?}");
    }

    #[test]
    fn pieces_that_keep_apart_are_given_what_they_asked_for() {
        let page = Area::root(Rect::new(0.0, 0.0, 400.0, 300.0));
        let asked = [Rect::new(0.0, 0.0, 100.0, 300.0), Rect::new(100.0, 0.0, 300.0, 40.0)];
        let [a, b] = page.carve(asked);
        assert_eq!([a.rect(), b.rect()], asked);
        assert!(a.cut_backs().is_empty());
    }

    #[test]
    fn a_cover_of_a_cover_is_never_under_it() {
        let mut ui = Ui::default();
        let page = page(&mut ui, Rect::new(0.0, 0.0, 300.0, 200.0));
        let sheet = page.cover(Layer(Layer::MODAL.0 + 20));
        let veil = sheet.cover(Layer::MODAL);
        sheet.show(&mut ui, |ui, r| ui.panel(r));
        veil.show(&mut ui, |ui, r| ui.panel(r));
        let commands = ui.end().to_vec();
        assert!(commands[1].layer >= commands[0].layer, "{:?} under {:?}", commands[1].layer, commands[0].layer);
    }

    #[test]
    fn a_cover_is_over_the_page_on_a_dialog_layer_at_least() {
        let mut ui = Ui::default();
        let page = page(&mut ui, Rect::new(0.0, 0.0, 300.0, 200.0));
        let sheet = page.cover(Layer::BASE);
        page.show(&mut ui, |ui, rect| ui.panel(rect));
        sheet.show(&mut ui, |ui, rect| ui.panel(rect));
        let commands = ui.end().to_vec();
        assert_eq!(commands.last().unwrap().layer, Layer::MODAL);
    }
}
