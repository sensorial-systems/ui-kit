//! Room on screen that belongs to one thing.
//!
//! An [`Area`] can't be made from numbers, copied or cloned. A window's host
//! makes the one it draws in ([`Area::root`]); every other is cut from one.
//! So no two things are given the same room, and nothing is given room
//! outside what its parent had.
//!
//! Cutting asks for room and may be refused: [`Area::take`] and
//! [`Area::split`] give `None` when what's asked for doesn't fit. What
//! happens then is decided where it's written -- leave it out, shorten it,
//! scroll it -- and drawing it over what's beside it is not one of the
//! choices.
//!
//! Floating things -- menus, popups, tooltips -- are the one place one thing
//! is drawn over another, and only on a layer above the page:
//! [`Area::float`] places one beside its anchor, inside the screen, and
//! never over the anchor.

use crate::{Axis, Flex, HorizontalAlignment, Insets, Placement, Size, Ui, VerticalAlignment};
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
#[derive(Debug, PartialEq)]
#[must_use = "an area is room given to something; drop it and the room is left empty"]
pub struct Area {
    rect: Rect,
}

impl Area {
    /// The room a window (or a layer of it) draws in: made once, by the
    /// host, for the whole of it. Everything else is cut from this.
    pub fn root(rect: Rect) -> Self {
        Self {
            rect: rect.normalized(),
        }
    }

    /// Where it is, to read: what's drawn in it goes here.
    pub fn rect(&self) -> Rect {
        self.rect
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
        self.rect = rest;
        Area { rect: taken }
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
                .map(|rect| Area { rect })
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
            .map(|rect| Area { rect }.within(self.rect))
            .collect()
    }

    /// With `insets` left empty round it.
    pub fn inset(self, insets: Insets) -> Area {
        Area {
            rect: self.rect.inset_by(insets),
        }
        .within(self.rect)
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
        Area {
            rect: self.rect.align(width, height, horizontal, vertical),
        }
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

    /// Draws `body` held inside it: a canvas -- a chart, a curve, a graph --
    /// whose own marks may cross one another but never leave it.
    pub fn canvas<R>(&self, ui: &mut Ui, body: impl FnOnce(&mut Ui, Rect) -> R) -> R {
        let rect = self.rect;
        ui.with_clip(rect, |ui| body(ui, rect))
    }

    /// What a view holds when it scrolls along `axis`: `length` long that
    /// way (never shorter than the view) and as wide as the view across,
    /// starting `offset` before the view does -- `offset` kept between 0 and
    /// how far there is to scroll. Only what lies in the view is seen: draw
    /// the content under the view's [`Area::canvas`].
    pub fn scrolled(&self, axis: Axis, length: f32, offset: f32) -> Area {
        let view = self.rect;
        let length = length.max(self.length(axis));
        let offset = offset.clamp(0.0, length - self.length(axis));
        let rect = match axis {
            Axis::Horizontal => Rect::new(view.x - offset, view.y, length, view.height),
            Axis::Vertical => Rect::new(view.x, view.y - offset, view.width, length),
        };
        Area { rect }
    }

    /// Room for something floating `width` by `height` beside `anchor` --
    /// a menu under its button, a submenu beside its row -- on `placement`'s
    /// side, or the other if that has more room for it; `gap` away from the
    /// anchor, inside the screen, and never over the anchor. Shorter (or
    /// narrower) than asked for when the screen hasn't room for it: what's
    /// in it then scrolls. Draw in it on a layer above the page
    /// ([`Ui::with_layer`] with [`crate::Layer::OVERLAY`]).
    pub fn float(
        ui: &Ui,
        anchor: Rect,
        width: f32,
        height: f32,
        placement: Placement,
        gap: f32,
    ) -> Area {
        let screen = ui.input().viewport.unwrap_or_else(|| {
            Rect::new(
                f32::MIN / 4.0,
                f32::MIN / 4.0,
                f32::MAX / 2.0,
                f32::MAX / 2.0,
            )
        });
        Area {
            rect: float_rect(
                screen,
                anchor,
                width.max(0.0),
                height.max(0.0),
                placement,
                gap.max(0.0),
            ),
        }
    }

    /// Kept inside `bounds`: a cut never reaches out of what it was cut from.
    fn within(self, bounds: Rect) -> Area {
        let x = self.rect.x.clamp(bounds.x, bounds.right());
        let y = self.rect.y.clamp(bounds.y, bounds.bottom());
        let right = self.rect.right().clamp(x, bounds.right());
        let bottom = self.rect.bottom().clamp(y, bounds.bottom());
        Area {
            rect: Rect::new(x, y, right - x, bottom - y),
        }
    }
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

/// Where [`Area::float`] puts it.
fn float_rect(
    screen: Rect,
    anchor: Rect,
    width: f32,
    height: f32,
    placement: Placement,
    gap: f32,
) -> Rect {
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
    on_screen(match side {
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
    })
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
        a.right() <= b.x + 0.01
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

    fn ui(screen: Rect) -> Ui {
        let mut ui = Ui::default();
        ui.begin(Input {
            viewport: Some(screen),
            ..Default::default()
        });
        ui
    }

    #[test]
    fn a_float_never_covers_its_anchor_and_stays_on_screen() {
        let screen = Rect::new(0.0, 0.0, 400.0, 300.0);
        let ui = ui(screen);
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
                    let float = Area::float(&ui, anchor, w, h, placement, 4.0).rect();
                    assert!(inside(float, screen), "{anchor:?} {placement:?}: {float:?}");
                    assert!(apart(float, anchor), "{anchor:?} {placement:?}: {float:?}");
                }
            }
        }
    }

    #[test]
    fn a_dropdown_near_the_bottom_opens_upwards_shortened_to_the_room() {
        let ui = ui(Rect::new(0.0, 0.0, 400.0, 300.0));
        let button = Rect::new(20.0, 250.0, 100.0, 30.0);
        let menu = Area::float(&ui, button, 160.0, 400.0, Placement::Below, 4.0).rect();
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
}
