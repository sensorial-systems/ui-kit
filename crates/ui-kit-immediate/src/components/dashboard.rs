//! The pieces of a page of figures: a flat [`Surface`] to set things on,
//! a change told as a [`Delta`] pill, [`Stat`]s laid in a [`StatGrid`],
//! the pages above this one as [`Breadcrumbs`], a [`TabBar`] that scrolls
//! when its tabs don't fit, a [`Segmented`] choice of a few options, a
//! [`LinkList`] whose rows lead somewhere, and a [`PropertyList`].

use super::card::fill_box;
use super::theme::{is_dark, rgb, with_alpha};
use super::Label;
use crate::icon::Icon;
use crate::{vector, Area, Axis, CursorIcon, Insets, Response, Side, Size, Ui};
use ui_kit_core::{Color, Point, Rect, TextAlign};

/// A flat card: white on a light page (the page's surface on a dark one),
/// with a hairline border and a faint shadow. Quieter than the frosted
/// [`Card`](super::Card), for pages of figures, charts and tables.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Surface {
    radius: f32,
    hovered: bool,
}

impl Default for Surface {
    fn default() -> Self {
        Self {
            radius: 12.0,
            hovered: false,
        }
    }
}

impl Surface {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn radius(mut self, radius: f32) -> Self {
        self.radius = radius;
        self
    }

    /// Drawn with a darker border, as a surface that leads somewhere is
    /// under the pointer.
    pub fn hovered(mut self, hovered: bool) -> Self {
        self.hovered = hovered;
        self
    }

    /// Draws the surface filling `area`, and gives `area` back to cut
    /// what's on it from.
    pub fn show(&self, ui: &mut Ui, area: Area) -> Area {
        area.canvas(ui, |ui, rect| self.paint(ui, rect));
        area
    }

    /// The surface at `rect`, inside the area being drawn.
    fn paint(&self, ui: &mut Ui, rect: Rect) {
        let p = ui.theme.palette;
        let dark = is_dark(&p);
        if !dark {
            let shadow = rect.inset_by(Insets::new(0.0, 1.0, 0.0, -1.0));
            ui.shadow_box(shadow, self.radius, 3.0, [0.06, 0.09, 0.18, 0.06]);
        }
        let fill = if dark { p.surface } else { rgb(0xffffff) };
        let stroke = if self.hovered {
            with_alpha(p.text, 0.28)
        } else {
            p.border
        };
        fill_box(ui, rect, fill, stroke, self.radius);
    }
}

/// `area` filled in the border color: a hairline between things.
pub fn divider(ui: &mut Ui, area: Area) {
    area.show(ui, hairline);
}

/// A hairline at `rect`, inside the area being drawn.
fn hairline(ui: &mut Ui, rect: Rect) {
    let color = ui.theme.palette.border;
    fill_box(ui, rect, color, [0.0; 4], 0.0);
}

/// `rect`'s full width, `height` tall, from `y` down: a mark's place.
fn band(rect: Rect, y: f32, height: f32) -> Rect {
    rect.split_top(y - rect.y, 0.0).1.split_top(height, 0.0).0
}

/// How a figure moved, as a small tinted pill: an arrow up or down, and
/// the movement ("12.4%"), green when it's good news and red when bad;
/// grey without an arrow for news of neither kind ("New").
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Delta<'a> {
    text: &'a str,
    rising: Option<bool>,
    good: Option<bool>,
}

impl<'a> Delta<'a> {
    pub const HEIGHT: f32 = 22.0;
    const PAD: f32 = 8.0;
    const ARROW: f32 = 8.0;

    /// A pill of `text` alone, grey.
    pub fn new(text: &'a str) -> Self {
        Self {
            text,
            rising: None,
            good: None,
        }
    }

    /// With an arrow up (rising) or down.
    pub fn rising(mut self, rising: bool) -> Self {
        self.rising = Some(rising);
        self
    }

    /// Tinted as good news or bad.
    pub fn good(mut self, good: bool) -> Self {
        self.good = Some(good);
        self
    }

    fn label() -> Label {
        Label::new().size(12.0).weight(600)
    }

    /// The pill's fill and ink.
    fn colors(&self, ui: &Ui) -> (Color, Color) {
        let p = ui.theme.palette;
        match (self.good, is_dark(&p)) {
            (Some(true), false) => (rgb(0xe6f4ea), rgb(0x137333)),
            (Some(false), false) => (rgb(0xfce8e6), rgb(0xc5221f)),
            (Some(true), true) => (with_alpha(rgb(0x34a853), 0.18), rgb(0x81c995)),
            (Some(false), true) => (with_alpha(rgb(0xea4335), 0.18), rgb(0xf28b82)),
            (None, _) => (p.raised, p.muted),
        }
    }

    /// How wide the pill is.
    pub fn width(&self, ui: &Ui) -> f32 {
        let arrow = if self.rising.is_some() {
            Self::ARROW + 4.0
        } else {
            0.0
        };
        Self::label().width(ui, self.text) + arrow + 2.0 * Self::PAD
    }

    /// Draws the pill at the left of `area`, centred down it.
    pub fn show(&self, ui: &mut Ui, mut area: Area) {
        let width = self.width(ui).min(area.width());
        let pill = area
            .take_at_most(Side::Left, width, 0.0)
            .middle_band(Self::HEIGHT);
        let (fill, ink) = self.colors(ui);
        pill.canvas(ui, |ui, rect| fill_box(ui, rect, fill, [0.0; 4], Self::HEIGHT / 2.0));
        let mut text = pill.inset(Insets::symmetric(Self::PAD, 0.0));
        if let Some(rising) = self.rising {
            let mark = text.take_at_most(Side::Left, Self::ARROW, 4.0);
            mark.show(ui, |ui, mark| {
                let (cx, cy) = (mark.x + mark.width / 2.0, mark.y + mark.height / 2.0);
                let (w, h) = (Self::ARROW / 2.0, Self::ARROW * 0.35);
                let triangle = if rising {
                    [
                        Point::new(cx - w, cy + h),
                        Point::new(cx + w, cy + h),
                        Point::new(cx, cy - h),
                    ]
                } else {
                    [
                        Point::new(cx - w, cy - h),
                        Point::new(cx + w, cy - h),
                        Point::new(cx, cy + h),
                    ]
                };
                vector::fill_triangles(ui, &triangle, ink);
            });
        }
        Self::label()
            .color(ink)
            .ellipsis()
            .show(ui, text, self.text);
    }
}

/// One part of a [`Stat`]'s figure: whose it is, in its color, its share
/// (`amount`, which sizes it on the bar) and its figure as text.
#[derive(Clone, Debug, PartialEq)]
pub struct StatPart {
    pub label: String,
    pub color: Color,
    pub amount: f32,
    pub value: String,
}

impl StatPart {
    pub fn new(
        label: impl Into<String>,
        color: Color,
        amount: f32,
        value: impl Into<String>,
    ) -> Self {
        Self {
            label: label.into(),
            color,
            amount,
            value: value.into(),
        }
    }
}

/// A figure: what it is, the figure large, how it moved and against what,
/// a note, and the parts it's made of as a bar with a line for each.
/// It draws no surface of its own: set it in a [`StatGrid`]'s cell, or on
/// a [`Surface`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stat<'a> {
    label: &'a str,
    value: &'a str,
    delta: Option<Delta<'a>>,
    against: Option<&'a str>,
    note: Option<&'a str>,
    parts: &'a [StatPart],
}

impl<'a> Stat<'a> {
    const LABEL_LINE: f32 = 18.0;
    const VALUE: f32 = 36.0;
    const NOTE_LINE: f32 = 16.0;
    const PART: f32 = 20.0;
    const BAR: f32 = 6.0;

    pub fn new(label: &'a str, value: &'a str) -> Self {
        Self {
            label,
            value,
            delta: None,
            against: None,
            note: None,
            parts: &[],
        }
    }

    pub fn delta(mut self, delta: Delta<'a>) -> Self {
        self.delta = Some(delta);
        self
    }

    /// What the change is against, after its pill where it fits: "vs.
    /// the 30 days before".
    pub fn against(mut self, against: &'a str) -> Self {
        self.against = Some(against);
        self
    }

    /// A line or two under the figure: what it's over, what it leaves out.
    pub fn note(mut self, note: &'a str) -> Self {
        self.note = Some(note);
        self
    }

    /// The parts the figure is made of; with fewer than two, none are shown.
    pub fn parts(mut self, parts: &'a [StatPart]) -> Self {
        self.parts = parts;
        self
    }

    fn caption() -> Label {
        Label::muted().size(13.0).weight(500)
    }

    fn figure() -> Label {
        Label::heading(26.0)
    }

    fn small() -> Label {
        Label::muted().size(12.0)
    }

    fn shown_parts(&self) -> &'a [StatPart] {
        if self.parts.len() > 1 {
            self.parts
        } else {
            &[]
        }
    }

    /// Its lines `width` wide, top to bottom: each with the room left
    /// above it, its height, and what it holds. [`Stat::height`] adds them
    /// up and [`Stat::show`] draws them, so what it says it needs and what
    /// it draws can't disagree.
    fn lines(&self, ui: &Ui, width: f32) -> Vec<(f32, f32, StatLine<'a>)> {
        let mut lines = vec![];
        for text in clamp_lines(wrap(ui, &Self::caption(), self.label, width), 2) {
            lines.push((0.0, Self::LABEL_LINE, StatLine::Label(text)));
        }
        lines.push((2.0, Self::VALUE, StatLine::Value));
        if let Some(delta) = self.delta {
            lines.push((4.0, Delta::HEIGHT, StatLine::Delta(delta)));
        }
        if let Some(note) = self.note {
            let note = clamp_lines(wrap(ui, &Self::small(), note, width), 4);
            for (i, text) in note.into_iter().enumerate() {
                let above = if i == 0 { 6.0 } else { 0.0 };
                lines.push((above, Self::NOTE_LINE, StatLine::Note(text)));
            }
        }
        let parts = self.shown_parts();
        if !parts.is_empty() {
            lines.push((14.0, Self::BAR, StatLine::Bar));
            for (i, part) in parts.iter().enumerate() {
                let above = if i == 0 { 6.0 } else { 0.0 };
                lines.push((above, Self::PART, StatLine::Part(part)));
            }
        }
        lines
    }

    /// How tall it is `width` wide.
    pub fn height(&self, ui: &Ui, width: f32) -> f32 {
        self.lines(ui, width)
            .iter()
            .map(|(above, height, _)| above + height)
            .sum()
    }

    /// Draws it inside `area` and nowhere else: each line is cut from what
    /// the lines above it left, and a line with no room left for it is left
    /// out, with those after it, rather than drawn over what's below.
    pub fn show(&self, ui: &mut Ui, mut area: Area) {
        for (above, height, line) in self.lines(ui, area.width()) {
            // Half a pixel of slack: given exactly its height, rounding in
            // the cuts must not cost it its last line.
            if area.height() + 0.5 < above + height {
                break;
            }
            area.skip(Side::Top, above);
            let place = area.take_at_most(Side::Top, height, 0.0);
            self.draw(ui, place, line);
        }
    }

    /// Draws `line` in `place`.
    fn draw(&self, ui: &mut Ui, mut place: Area, line: StatLine) {
        match line {
            StatLine::Label(text) => Self::caption().ellipsis().show(ui, place, &text),
            StatLine::Value => Self::figure().ellipsis().show(ui, place, self.value),
            StatLine::Delta(delta) => {
                let used = delta.width(ui) + 6.0;
                let fits = self
                    .against
                    .filter(|against| Self::small().width(ui, against) <= place.width() - used);
                delta.show(ui, place.take_at_most(Side::Left, used - 6.0, 6.0));
                if let Some(against) = fits {
                    Self::small().show(ui, place, against);
                }
            }
            StatLine::Note(text) => Self::small().ellipsis().show(ui, place, &text),
            StatLine::Bar => {
                let parts = self.shown_parts();
                place.show(ui, |ui, rect| share_bar(ui, rect, parts));
            }
            StatLine::Part(part) => {
                let value = Label::new().size(12.0).weight(500).align(TextAlign::Right);
                let width = (value.width(ui, &part.value) + 2.0).min(place.width() * 0.6);
                let figure = place.take_at_most(Side::Right, width, 8.0);
                let mark = place.take_at_most(Side::Left, 8.0, 6.0);
                let color = part.color;
                mark.show(ui, |ui, mark| {
                    let center = Point::new(mark.x + 4.0, mark.y + mark.height / 2.0);
                    vector::circle(ui, center, 3.5, color);
                });
                Self::small().ellipsis().show(ui, place, &part.label);
                value.show(ui, figure, &part.value);
            }
        }
    }
}

/// One line of a [`Stat`].
enum StatLine<'a> {
    /// A line of what the figure is.
    Label(String),
    /// The figure, large.
    Value,
    /// How it moved, and against what where that fits.
    Delta(Delta<'a>),
    /// A line of the note.
    Note(String),
    /// The parts end to end.
    Bar,
    /// A part: its mark, whose it is, and its figure.
    Part(&'a StatPart),
}

/// Parts laid end to end across `rect`, each as wide as its share, a
/// sliver apart; a part with none takes no room.
fn share_bar(ui: &mut Ui, rect: Rect, parts: &[StatPart]) {
    let track = ui.theme.palette.raised;
    fill_box(ui, rect, track, [0.0; 4], rect.height / 2.0);
    let total: f32 = parts.iter().map(|p| p.amount.max(0.0)).sum();
    if total <= 0.0 {
        return;
    }
    let shown: Vec<&StatPart> = parts.iter().filter(|p| p.amount > 0.0).collect();
    let gaps = 2.0 * shown.len().saturating_sub(1) as f32;
    let room = (rect.width - gaps).max(0.0);
    let mut rest = rect;
    for part in shown {
        let width = (part.amount / total * room).max(2.0);
        let (piece, after) = rest.split_left(width, 2.0);
        fill_box(ui, piece, part.color, [0.0; 4], rect.height / 2.0);
        rest = after;
    }
}

/// `text` broken into lines `width` wide in `label`'s style.
fn wrap(ui: &Ui, label: &Label, text: &str, width: f32) -> Vec<String> {
    if text.trim().is_empty() {
        return Vec::new();
    }
    ui.wrap_lines(text, &label.style(ui), width.max(20.0))
}

/// At most `most` of `lines`, the last of them holding the rest (to end
/// in an ellipsis where it's cut).
fn clamp_lines(mut lines: Vec<String>, most: usize) -> Vec<String> {
    if lines.len() > most {
        let rest = lines.split_off(most - 1).join(" ");
        lines.push(rest);
    }
    lines
}

/// Cells in rows on one [`Surface`], hairlines between them: figures read
/// together, as many abreast as fit and balanced across the rows (six
/// that fit five abreast go three and three).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StatGrid {
    min_width: f32,
    max_columns: usize,
}

impl StatGrid {
    /// The padding in each cell, across and down.
    pub const PAD: (f32, f32) = (20.0, 18.0);

    /// Cells at least `min_width` wide.
    pub fn new(min_width: f32) -> Self {
        Self {
            min_width,
            max_columns: 6,
        }
    }

    pub fn max_columns(mut self, columns: usize) -> Self {
        self.max_columns = columns.max(1);
        self
    }

    /// How many cells abreast, for `count` of them `width` wide.
    pub fn columns(&self, width: f32, count: usize) -> usize {
        let fit = ((width / self.min_width).floor() as usize).clamp(1, self.max_columns);
        let count = count.max(1);
        let rows = count.div_ceil(fit);
        count.div_ceil(rows)
    }

    /// How wide a cell's content is.
    pub fn content_width(&self, width: f32, count: usize) -> f32 {
        width / self.columns(width, count) as f32 - 2.0 * Self::PAD.0
    }

    /// Each row's height, for cells whose contents are `heights` tall.
    fn rows(&self, width: f32, heights: &[f32]) -> Vec<f32> {
        heights
            .chunks(self.columns(width, heights.len()))
            .map(|row| row.iter().copied().fold(0.0, f32::max) + 2.0 * Self::PAD.1)
            .collect()
    }

    /// How tall the grid is `width` wide.
    pub fn height(&self, width: f32, heights: &[f32]) -> f32 {
        self.rows(width, heights).iter().sum()
    }

    /// Draws the surface and the hairlines between cells whose contents
    /// are `heights` tall; returns where each cell's content goes, in
    /// their order.
    pub fn show(&self, ui: &mut Ui, area: Area, heights: &[f32]) -> Vec<Area> {
        let mut area = Surface::new().show(ui, area);
        let columns = self.columns(area.width(), heights.len());
        let mut cells = Vec::with_capacity(heights.len());
        for (r, (row, height)) in heights
            .chunks(columns)
            .zip(self.rows(area.width(), heights))
            .enumerate()
        {
            let line = area.take_at_most(Side::Top, height, 0.0);
            let cell_width = line.width() / columns as f32;
            // The hairlines over it and between its cells.
            line.canvas(ui, |ui, rect| {
                if r > 0 {
                    hairline(ui, rect.split_top(1.0, 0.0).0);
                }
                for c in 1..row.len() {
                    let x = rect.split_left(c as f32 * cell_width, 0.0).1;
                    hairline(ui, band(x.split_left(1.0, 0.0).0, rect.y + 14.0, height - 28.0));
                }
            });
            for cell in line.even(Axis::Horizontal, columns, 0.0).into_iter().take(row.len()) {
                cells.push(cell.inset(Insets::symmetric(Self::PAD.0, Self::PAD.1)));
            }
        }
        cells
    }
}

/// The pages above this one, each leading back to its own, a chevron
/// between them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Breadcrumbs<'a> {
    items: &'a [&'a str],
}

impl<'a> Breadcrumbs<'a> {
    pub const HEIGHT: f32 = 20.0;

    pub fn new(items: &'a [&'a str]) -> Self {
        Self { items }
    }

    /// Draws them along `area`; returns the one the reader picks.
    pub fn show(&self, ui: &mut Ui, id: &str, mut area: Area) -> Option<usize> {
        let label = Label::new().size(13.0).weight(500);
        let palette = ui.theme.palette;
        let mut picked = None;
        for (i, item) in self.items.iter().enumerate() {
            if area.width() <= 12.0 {
                break;
            }
            let width = label.width(ui, item).min(area.width());
            let place = area.take_at_most(Side::Left, width, 4.0);
            let response = place.canvas(ui, |ui, rect| ui.interact(&format!("{id}.{i}"), rect));
            if response.hovered {
                ui.set_cursor(CursorIcon::Pointer);
            }
            let color = if response.hovered {
                palette.text
            } else {
                palette.muted
            };
            label.color(color).ellipsis().show(ui, place, item);
            if response.clicked {
                picked = Some(i);
            }
            let chevron = area.take_at_most(Side::Left, 14.0, 4.0);
            let ink = with_alpha(palette.muted, 0.7);
            chevron.show(ui, |ui, rect| {
                Icon::ChevronRight.paint(ui, rect.center_vertically(14.0), ink)
            });
        }
        picked
    }
}

/// What a [`TabBar`] keeps between frames: how far it's scrolled, and
/// whether a pointer holds it, how far that pointer has moved and whether
/// it has gone far enough to drag it (so letting go chooses nothing).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TabBarState {
    pub scroll: f32,
    held: bool,
    travel: f32,
    dragging: bool,
}

/// Tabs in a row over a hairline, the chosen one in the page's ink and
/// underlined in the accent. When they don't fit they scroll sideways:
/// dragged, and brought into sight when chosen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TabBar<'a> {
    labels: &'a [&'a str],
}

impl<'a> TabBar<'a> {
    pub const HEIGHT: f32 = 42.0;
    const PAD: f32 = 12.0;
    /// How far a pointer moves before it drags the tabs instead of tapping
    /// one: a finger never lands quite still.
    const SLOP: f32 = 8.0;

    pub fn new(labels: &'a [&'a str]) -> Self {
        Self { labels }
    }

    fn label() -> Label {
        Label::new().size(14.0).weight(500)
    }

    /// How wide the tabs are together.
    pub fn width(&self, ui: &Ui) -> f32 {
        self.widths(ui).iter().sum()
    }

    fn widths(&self, ui: &Ui) -> Vec<f32> {
        self.labels
            .iter()
            .map(|l| Self::label().width(ui, l) + 2.0 * Self::PAD)
            .collect()
    }

    /// Draws the tabs along `area`; `selected` changes (and the response
    /// says so) when the reader picks another.
    pub fn show(
        &self,
        ui: &mut Ui,
        id: &str,
        area: Area,
        selected: &mut usize,
        state: &mut TabBarState,
    ) -> Response {
        let palette = ui.theme.palette;
        let widths = self.widths(ui);
        let total: f32 = widths.iter().sum();
        let view = area.width();
        let overflow = (total - view).max(0.0);
        state.scroll = state.scroll.clamp(0.0, overflow);
        area.canvas(ui, |ui, rect| hairline(ui, rect.split_bottom(1.0, 0.0).1));
        let mut response = Response::default();
        let mut held = false;
        let mut delta = 0.0;
        let mut chosen = None;
        let mut tabs = area.scrolled(Axis::Horizontal, total, state.scroll);
        for (i, (label, width)) in self.labels.iter().zip(&widths).enumerate() {
            let tab = tabs.take_at_most(Side::Left, *width, 0.0);
            if tab.visible().width <= 0.0 {
                continue;
            }
            let on = *selected == i;
            tab.show(ui, |ui, tab| {
                let r = ui.interact(&format!("{id}.{i}"), tab);
                response.hovered |= r.hovered;
                if r.hovered {
                    ui.set_cursor(CursorIcon::Pointer);
                }
                if r.active {
                    held = true;
                    delta += r.drag_delta.x;
                }
                if r.clicked && !state.dragging {
                    chosen = Some(i);
                }
                let color = if on || r.hovered {
                    palette.text
                } else {
                    palette.muted
                };
                let look = if on {
                    Self::label().weight(600)
                } else {
                    Self::label()
                };
                look.color(color).align(TextAlign::Center).paint(
                    ui,
                    tab.split_bottom(2.0, 0.0).0,
                    label,
                );
                if on {
                    let mark = tab
                        .split_bottom(2.0, 0.0)
                        .1
                        .inset_by(Insets::symmetric(8.0, 0.0));
                    fill_box(ui, mark, palette.accent, [0.0; 4], 1.0);
                }
            });
        }
        // The press's own frame moves nothing: on a touch screen the
        // pointer jumps there from wherever the last touch ended.
        if held && state.held && overflow > 0.0 {
            state.travel += delta;
            if state.dragging {
                state.scroll -= delta;
            } else if state.travel.abs() > Self::SLOP {
                state.dragging = true;
                state.scroll -= state.travel;
            }
            state.scroll = state.scroll.clamp(0.0, overflow);
        }
        if !held {
            state.travel = 0.0;
            state.dragging = false;
        }
        state.held = held;
        if let Some(i) = chosen.filter(|i| i != selected) {
            *selected = i;
            response.changed = true;
            // Bring it into sight, with a little of its neighbours.
            let left: f32 = widths[..i].iter().sum();
            let right = left + widths[i];
            if left - 24.0 < state.scroll {
                state.scroll = (left - 24.0).max(0.0);
            } else if right + 24.0 > state.scroll + view {
                state.scroll = (right + 24.0 - view).min(overflow);
            }
        }
        response
    }
}

/// A compact choice of a few options: a pill with the chosen one raised
/// on it. Each option is as wide as its label, or wider to fill a wider
/// rect.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Segmented<'a> {
    options: &'a [&'a str],
}

impl<'a> Segmented<'a> {
    pub const HEIGHT: f32 = 32.0;
    const INSET: f32 = 3.0;
    const PAD: f32 = 12.0;

    pub fn new(options: &'a [&'a str]) -> Self {
        Self { options }
    }

    fn label() -> Label {
        Label::new().size(13.0).weight(500)
    }

    fn widths(&self, ui: &Ui) -> Vec<f32> {
        self.options
            .iter()
            .map(|o| Self::label().weight(600).width(ui, o) + 2.0 * Self::PAD)
            .collect()
    }

    /// How wide it is at its narrowest.
    pub fn width(&self, ui: &Ui) -> f32 {
        self.widths(ui).iter().sum::<f32>() + 2.0 * Self::INSET
    }

    /// Draws it in `area` (centred down it); `selected` changes, and the
    /// response says so, when the reader picks another option.
    pub fn show(&self, ui: &mut Ui, id: &str, area: Area, selected: &mut usize) -> Response {
        let palette = ui.theme.palette;
        let dark = is_dark(&palette);
        let area = area.middle_band(Self::HEIGHT);
        let track = if dark { palette.raised } else { rgb(0xe9ebef) };
        area.canvas(ui, |ui, rect| fill_box(ui, rect, track, [0.0; 4], 8.0));
        let widths = self.widths(ui);
        let sizes: Vec<Size> = widths.iter().map(|w| Size::Fill(*w)).collect();
        let places = area
            .pad(Self::INSET)
            .split(Axis::Horizontal, &sizes, 0.0)
            .unwrap_or_default();
        let mut response = Response::default();
        for (i, (option, place)) in self.options.iter().zip(places).enumerate() {
            let on = *selected == i;
            let r = place.show(ui, |ui, place| {
                let r = ui.interact(&format!("{id}.{i}"), place);
                if r.hovered {
                    ui.set_cursor(CursorIcon::Pointer);
                }
                if on {
                    if !dark {
                        ui.shadow_box(
                            place.inset_by(Insets::new(0.0, 1.0, 0.0, -1.0)),
                            6.0,
                            2.0,
                            [0.06, 0.09, 0.18, 0.12],
                        );
                    }
                    let fill = if dark { rgb(0x3f3f46) } else { rgb(0xffffff) };
                    fill_box(ui, place, fill, [0.0; 4], 6.0);
                }
                let color = if on || r.hovered {
                    palette.text
                } else {
                    palette.muted
                };
                let look = if on {
                    Self::label().weight(600)
                } else {
                    Self::label()
                };
                look.color(color)
                    .align(TextAlign::Center)
                    .ellipsis()
                    .paint(ui, place, option);
                r
            });
            response.hovered |= r.hovered;
            if r.clicked && !on {
                *selected = i;
                response.changed = true;
            }
        }
        response
    }
}

/// One row of a [`LinkList`]: a title in an optional color, a line under
/// it, and its figures by caption.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ListRow {
    pub title: String,
    pub color: Option<Color>,
    pub subtitle: Option<String>,
    /// (caption, figure): a wide list shows each caption once, over its
    /// column.
    pub figures: Vec<(String, String)>,
    /// Whether it leads somewhere: a chevron, and the pointer's hand.
    pub link: bool,
}

impl ListRow {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            ..Self::default()
        }
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    pub fn subtitle(mut self, subtitle: impl Into<String>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    pub fn figure(mut self, caption: impl Into<String>, figure: impl Into<String>) -> Self {
        self.figures.push((caption.into(), figure.into()));
        self
    }

    pub fn link(mut self, link: bool) -> Self {
        self.link = link;
        self
    }
}

/// Rows on one [`Surface`], hairlines between them, each leading
/// somewhere. Wide, the figures stand in columns under their captions, as
/// a table; narrow, they go two abreast under each row's title.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LinkList<'a> {
    rows: &'a [ListRow],
}

impl<'a> LinkList<'a> {
    const PAD: f32 = 16.0;
    const HEADER: f32 = 36.0;
    const WIDE_ROW: f32 = 60.0;
    const CHEVRON: f32 = 16.0;
    const FIGURE: f32 = 36.0;

    pub fn new(rows: &'a [ListRow]) -> Self {
        Self { rows }
    }

    fn title() -> Label {
        Label::heading(15.0)
    }

    fn caption() -> Label {
        Label::muted().size(12.0).weight(500)
    }

    fn figure() -> Label {
        Label::new().size(14.0).weight(500)
    }

    /// Every caption the rows have, in the order they first come.
    fn captions(&self) -> Vec<&'a str> {
        let mut captions: Vec<&str> = Vec::new();
        for row in self.rows {
            for (caption, _) in &row.figures {
                if !captions.contains(&caption.as_str()) {
                    captions.push(caption);
                }
            }
        }
        captions
    }

    /// Each column's width when wide, or `None` when they don't fit
    /// `width` beside the titles.
    fn columns(&self, ui: &Ui, width: f32) -> Option<Vec<f32>> {
        let captions = self.captions();
        let widths: Vec<f32> = captions
            .iter()
            .map(|caption| {
                let figures = self
                    .rows
                    .iter()
                    .flat_map(|r| r.figures.iter().filter(|(c, _)| c == caption))
                    .map(|(_, f)| Self::figure().width(ui, f))
                    .fold(Self::caption().width(ui, caption), f32::max);
                figures.max(72.0) + 28.0
            })
            .collect();
        let titles = self
            .rows
            .iter()
            .map(|r| Self::title().width(ui, &r.title))
            .fold(140.0_f32, f32::max)
            .min(240.0);
        let room = width - 2.0 * Self::PAD - Self::CHEVRON - 20.0 - titles;
        (widths.iter().sum::<f32>() <= room).then_some(widths)
    }

    /// Where each of a narrow row's figures goes, `width` wide: its line
    /// and whether it's in the right half; a figure too long for half the
    /// width has a line of its own. Also how many lines they take.
    fn narrow_cells(&self, ui: &Ui, row: &ListRow, width: f32) -> (Vec<(usize, bool)>, usize) {
        let half = width / 2.0 - 12.0;
        let mut cells = Vec::with_capacity(row.figures.len());
        let (mut line, mut right) = (0, false);
        for (caption, figure) in &row.figures {
            let wide = Self::figure().width(ui, figure) > half
                || Self::caption().width(ui, caption) > half;
            if wide && right {
                (line, right) = (line + 1, false);
            }
            cells.push((line, right));
            if wide || right {
                (line, right) = (line + 1, false);
            } else {
                right = true;
            }
        }
        let lines = if right { line + 1 } else { line };
        (cells, lines)
    }

    fn narrow_row(&self, ui: &Ui, row: &ListRow, width: f32) -> f32 {
        let subtitle = if row.subtitle.is_some() { 18.0 } else { 0.0 };
        let (_, lines) = self.narrow_cells(ui, row, Self::narrow_width(row, width));
        let figures = lines as f32 * Self::FIGURE;
        let figures = if figures > 0.0 { 10.0 + figures } else { 0.0 };
        2.0 * 14.0 + 22.0 + subtitle + figures
    }

    /// How wide a narrow row's figures are, in a list `width` wide.
    fn narrow_width(row: &ListRow, width: f32) -> f32 {
        let indent = if row.color.is_some() { 18.0 } else { 0.0 };
        width - 2.0 * Self::PAD - Self::CHEVRON - 12.0 - indent
    }

    /// How tall the list is `width` wide.
    pub fn height(&self, ui: &Ui, width: f32) -> f32 {
        match self.columns(ui, width) {
            Some(_) => Self::HEADER + self.rows.len() as f32 * Self::WIDE_ROW,
            None => self
                .rows
                .iter()
                .map(|r| self.narrow_row(ui, r, width))
                .sum(),
        }
    }

    /// Draws the list in `area`; returns the row the reader picks.
    pub fn show(&self, ui: &mut Ui, id: &str, area: Area) -> Option<usize> {
        let mut area = Surface::new().show(ui, area);
        let palette = ui.theme.palette;
        let full = area.width();
        let columns = self.columns(ui, full);
        let captions = self.captions();
        let mut picked = None;
        if let Some(widths) = &columns {
            let mut header = area.take_at_most(Side::Top, Self::HEADER, 0.0);
            header.canvas(ui, |ui, rect| hairline(ui, rect.split_bottom(1.0, 0.0).1));
            header.skip(Side::Right, Self::PAD + Self::CHEVRON + 12.0);
            for (caption, width) in captions.iter().zip(widths).rev() {
                let place = header.take_at_most(Side::Right, *width, 0.0);
                Self::caption()
                    .align(TextAlign::Right)
                    .show(ui, place, caption);
            }
        }
        for (i, row) in self.rows.iter().enumerate() {
            let height = match columns {
                Some(_) => Self::WIDE_ROW,
                None => self.narrow_row(ui, row, full),
            };
            let place = area.take_at_most(Side::Top, height, 0.0);
            let hovered = place.canvas(ui, |ui, place| {
                if i > 0 {
                    hairline(
                        ui,
                        place.split_top(1.0, 0.0).0.inset_by(Insets::symmetric(Self::PAD, 0.0)),
                    );
                }
                let mut hovered = false;
                if row.link {
                    let r = ui.interact(&format!("{id}.{i}"), place);
                    hovered = r.hovered;
                    if hovered {
                        ui.set_cursor(CursorIcon::Pointer);
                        // The first and last rows keep the surface's corners.
                        let wash = place.inset_by(Insets::symmetric(1.0, 1.0));
                        fill_box(ui, wash, with_alpha(palette.text, 0.03), [0.0; 4], 10.0);
                    }
                    if r.clicked {
                        picked = Some(i);
                    }
                }
                hovered
            });
            let mut body = place.inset(Insets::symmetric(Self::PAD, 0.0));
            let chevron = body.take_at_most(Side::Right, Self::CHEVRON, 12.0);
            if row.link {
                let color = if hovered {
                    palette.text
                } else {
                    with_alpha(palette.muted, 0.8)
                };
                let top = match columns {
                    Some(_) => chevron.middle_band(Self::CHEVRON),
                    None => {
                        let mut column = chevron;
                        column.skip(Side::Top, 14.0 + 3.0);
                        column.take_at_most(Side::Top, Self::CHEVRON, 0.0)
                    }
                };
                top.show(ui, |ui, top| Icon::ChevronRight.paint(ui, top, color));
            }
            match &columns {
                Some(widths) => {
                    let total: f32 = widths.iter().sum();
                    let mut figures = body.take_at_most(Side::Right, total, 12.0);
                    let lines = if row.subtitle.is_some() { 40.0 } else { 22.0 };
                    let text = self.lead(ui, body.middle_band(lines), row);
                    if let Some(subtitle) = &row.subtitle {
                        Label::muted()
                            .size(12.0)
                            .ellipsis()
                            .show(ui, text, subtitle);
                    }
                    for (caption, width) in captions.iter().zip(widths) {
                        let cell = figures.take_at_most(Side::Left, *width, 0.0);
                        let figure = row
                            .figures
                            .iter()
                            .find(|(c, _)| c == caption)
                            .map_or("—", |(_, f)| f);
                        let look = if figure == "—" {
                            Self::figure().color(palette.muted)
                        } else {
                            Self::figure()
                        };
                        look.align(TextAlign::Right)
                            .ellipsis()
                            .show(ui, cell, figure);
                    }
                }
                None => {
                    let text = body.inset(Insets::new(0.0, 14.0, 0.0, 14.0));
                    let mut rest = self.lead(ui, text, row);
                    if let Some(subtitle) = &row.subtitle {
                        Label::muted().size(12.0).ellipsis().show(
                            ui,
                            rest.take_at_most(Side::Top, 18.0, 0.0),
                            subtitle,
                        );
                    }
                    if !row.figures.is_empty() {
                        rest.skip(Side::Top, 10.0);
                        let width = Self::narrow_width(row, full);
                        let (cells, lines) = self.narrow_cells(ui, row, width);
                        let half = width / 2.0;
                        let mut slots: Vec<Option<Area>> = Vec::new();
                        for line in 0..lines {
                            let mut band = rest.take_at_most(Side::Top, Self::FIGURE, 0.0);
                            let paired = cells.iter().any(|&(l, right)| l == line && right);
                            let left = if paired {
                                band.take_at_most(Side::Left, half, 0.0)
                            } else {
                                band.take_at_most(Side::Left, band.width(), 0.0)
                            };
                            slots.push(Some(left));
                            slots.push(paired.then_some(band));
                        }
                        for ((caption, figure), (line, right)) in row.figures.iter().zip(cells) {
                            let Some(mut cell) = slots
                                .get_mut(line * 2 + usize::from(right))
                                .and_then(Option::take)
                            else {
                                continue;
                            };
                            let over = cell.take_at_most(Side::Top, 16.0, 0.0);
                            Self::caption().ellipsis().show(ui, over, caption);
                            Self::figure().ellipsis().show(
                                ui,
                                cell.take_at_most(Side::Top, 18.0, 0.0),
                                figure,
                            );
                        }
                    }
                }
            }
        }
        picked
    }

    /// The row's color dot and title along the top of `area`; returns the
    /// rest under them, from where the title starts.
    fn lead(&self, ui: &mut Ui, mut area: Area, row: &ListRow) -> Area {
        let mut title = area.take_at_most(Side::Top, 22.0, 0.0);
        let mut indent = 0.0;
        if let Some(color) = row.color {
            let mark = title.take_at_most(Side::Left, 8.0, 10.0);
            mark.show(ui, |ui, mark| {
                vector::circle(
                    ui,
                    Point::new(mark.x + 4.0, mark.y + mark.height / 2.0),
                    4.0,
                    color,
                )
            });
            indent = 18.0;
        }
        Self::title().ellipsis().show(ui, title, &row.title);
        area.inset(Insets::new(indent, 0.0, 0.0, 0.0))
    }
}

/// Properties on a [`Surface`]: a caption on the left and its value on
/// the right, wrapping as it needs, hairlines between them; under a title
/// in an optional color.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PropertyList<'a> {
    title: Option<&'a str>,
    color: Option<Color>,
    rows: &'a [(&'a str, &'a str)],
}

impl<'a> PropertyList<'a> {
    const PAD: f32 = 16.0;
    const TITLE: f32 = 48.0;
    const LINE: f32 = 18.0;
    const ROW_PAD: f32 = 10.0;

    pub fn new(rows: &'a [(&'a str, &'a str)]) -> Self {
        Self {
            title: None,
            color: None,
            rows,
        }
    }

    pub fn title(mut self, title: &'a str) -> Self {
        self.title = Some(title);
        self
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    fn caption() -> Label {
        Label::muted().size(13.0)
    }

    fn value() -> Label {
        Label::new().size(13.0).weight(500).align(TextAlign::Right)
    }

    /// Each row's caption width and value lines, `width` wide.
    fn laid(&self, ui: &Ui, width: f32) -> Vec<(f32, Vec<String>)> {
        let inner = width - 2.0 * Self::PAD;
        self.rows
            .iter()
            .map(|(caption, value)| {
                let caption = Self::caption().width(ui, caption).min(inner * 0.45) + 16.0;
                let lines = wrap(ui, &Self::value(), value, inner - caption);
                (
                    caption,
                    if lines.is_empty() {
                        vec![String::new()]
                    } else {
                        lines
                    },
                )
            })
            .collect()
    }

    pub fn height(&self, ui: &Ui, width: f32) -> f32 {
        let title = if self.title.is_some() {
            Self::TITLE
        } else {
            6.0
        };
        let rows: f32 = self
            .laid(ui, width)
            .iter()
            .map(|(_, lines)| lines.len() as f32 * Self::LINE + 2.0 * Self::ROW_PAD)
            .sum();
        title + rows + 6.0
    }

    pub fn show(&self, ui: &mut Ui, area: Area) {
        let mut area = Surface::new().show(ui, area);
        let laid = self.laid(ui, area.width());
        if let Some(title) = self.title {
            let heading = area.take_at_most(Side::Top, Self::TITLE, 0.0);
            heading.canvas(ui, |ui, rect| hairline(ui, rect.split_bottom(1.0, 0.0).1));
            let mut place = heading.inset(Insets::symmetric(Self::PAD, 0.0));
            if let Some(color) = self.color {
                let mark = place.take_at_most(Side::Left, 8.0, 10.0);
                mark.show(ui, |ui, mark| {
                    vector::circle(
                        ui,
                        Point::new(mark.x + 4.0, mark.y + mark.height / 2.0),
                        4.0,
                        color,
                    )
                });
            }
            Label::heading(15.0).ellipsis().show(ui, place, title);
        } else {
            area.skip(Side::Top, 6.0);
        }
        let mut inner = area.inset(Insets::symmetric(Self::PAD, 0.0));
        for (i, ((caption, _), (width, lines))) in self.rows.iter().zip(laid).enumerate() {
            let height = lines.len() as f32 * Self::LINE + 2.0 * Self::ROW_PAD;
            let row = inner.take_at_most(Side::Top, height, 0.0);
            if i > 0 {
                row.canvas(ui, |ui, rect| hairline(ui, rect.split_top(1.0, 0.0).0));
            }
            let mut row = row.inset(Insets::symmetric(0.0, Self::ROW_PAD));
            let mut left = row.take_at_most(Side::Left, width, 0.0);
            Self::caption()
                .ellipsis()
                .show(ui, left.take_at_most(Side::Top, Self::LINE, 0.0), caption);
            for line in &lines {
                Self::value().show(ui, row.take_at_most(Side::Top, Self::LINE, 0.0), line);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Input;
    use ui_kit_core::Point;

    const TABS: [&str; 6] = [
        "Overview",
        "Downloads",
        "Purchases",
        "Revenue",
        "Players",
        "Reviews",
    ];

    fn frame(ui: &mut Ui, state: &mut TabBarState, selected: &mut usize, at: Point, down: bool) {
        ui.begin(Input {
            pointer: Some(at),
            down,
            viewport: Some(Rect::new(0.0, 0.0, 800.0, 600.0)),
            ..Default::default()
        });
        TabBar::new(&TABS).show(
            ui,
            "tabs",
            Area::root(Rect::new(0.0, 0.0, 240.0, 42.0)),
            selected,
            state,
        );
        let _ = ui.end();
    }

    #[test]
    fn a_tap_chooses_a_tab_though_the_finger_jumps_and_shakes() {
        let mut ui = Ui::default();
        let (mut state, mut selected) = (TabBarState::default(), 0);
        // The last touch ended far off; this one lands on the second tab,
        // moves a little and lifts.
        frame(
            &mut ui,
            &mut state,
            &mut selected,
            Point::new(230.0, 300.0),
            false,
        );
        let at = Point::new(TabBar::new(&TABS).widths(&ui)[0] + 20.0, 20.0);
        frame(&mut ui, &mut state, &mut selected, at, true);
        let moved = Point::new(at.x + 3.0, at.y + 1.0);
        frame(&mut ui, &mut state, &mut selected, moved, true);
        frame(&mut ui, &mut state, &mut selected, moved, false);
        assert_eq!(selected, 1);
    }

    #[test]
    fn a_drag_scrolls_the_tabs_and_chooses_none() {
        let mut ui = Ui::default();
        let (mut state, mut selected) = (TabBarState::default(), 0);
        let at = Point::new(200.0, 20.0);
        frame(&mut ui, &mut state, &mut selected, at, false);
        frame(&mut ui, &mut state, &mut selected, at, true);
        for x in [190.0, 170.0, 140.0] {
            frame(
                &mut ui,
                &mut state,
                &mut selected,
                Point::new(x, 20.0),
                true,
            );
        }
        frame(
            &mut ui,
            &mut state,
            &mut selected,
            Point::new(140.0, 20.0),
            false,
        );
        assert_eq!(selected, 0);
        assert_eq!(state.scroll, 60.0);
    }

    #[test]
    fn a_grid_balances_its_rows() {
        let grid = StatGrid::new(200.0).max_columns(5);
        assert_eq!(grid.columns(1200.0, 6), 3);
        assert_eq!(grid.columns(1200.0, 5), 5);
        assert_eq!(grid.columns(1200.0, 4), 4);
        assert_eq!(grid.columns(1200.0, 7), 4);
        assert_eq!(grid.columns(340.0, 6), 1);
        assert_eq!(StatGrid::new(150.0).columns(348.0, 6), 2);
        assert_eq!(StatGrid::new(150.0).columns(348.0, 1), 1);
    }

    fn full_stat(parts: &[StatPart]) -> Stat<'_> {
        Stat::new("Monthly active players across every region", "1,284,019")
            .delta(Delta::new("12.4%").rising(true).good(true))
            .against("vs. the 30 days before")
            .note("Counted once per account, whatever the device; trials are left out.")
            .parts(parts)
    }

    fn parts() -> Vec<StatPart> {
        let color = [0.2, 0.4, 0.9, 1.0];
        vec![
            StatPart::new("Desktop", color, 3.0, "612,400"),
            StatPart::new("Mobile", color, 2.0, "498,100"),
            StatPart::new("Console", color, 1.0, "173,519"),
        ]
    }

    /// What `stat` draws in `rect`.
    fn drawn(stat: &Stat, rect: Rect) -> Vec<crate::DrawCommand> {
        let mut ui = Ui::default();
        ui.begin(Input {
            viewport: Some(Rect::new(0.0, 0.0, 800.0, 2000.0)),
            ..Default::default()
        });
        stat.show(&mut ui, Area::root(rect));
        let commands = ui.commands.clone();
        let _ = ui.end();
        commands
    }

    fn inside(inner: Rect, outer: Rect) -> bool {
        inner.x >= outer.x - 0.01
            && inner.y >= outer.y - 0.01
            && inner.right() <= outer.right() + 0.01
            && inner.bottom() <= outer.bottom() + 0.01
    }

    #[test]
    fn a_stat_given_its_height_draws_every_line_inside_it() {
        let parts = parts();
        let stat = full_stat(&parts);
        for width in [120.0, 200.0, 360.0] {
            let height = stat.height(&Ui::default(), width);
            let rect = Rect::new(10.0, 20.0, width, height);
            let commands = drawn(&stat, rect);
            for c in &commands {
                assert!(inside(c.rect, rect), "{:?} outside {:?}", c.rect, rect);
            }
            for part in &parts {
                assert!(
                    commands.iter().any(|c| c.text == part.value),
                    "{width}: {}",
                    part.value
                );
            }
        }
    }

    #[test]
    fn a_stat_short_of_room_leaves_lines_out_rather_than_overflow() {
        let parts = parts();
        let stat = full_stat(&parts);
        let full = stat.height(&Ui::default(), 200.0);
        for height in [0.0, 30.0, 80.0, full / 2.0, full - 1.0] {
            let rect = Rect::new(10.0, 20.0, 200.0, height);
            let commands = drawn(&stat, rect);
            for c in &commands {
                assert!(
                    inside(c.rect, rect),
                    "{height}: {:?} outside {:?}",
                    c.rect,
                    rect
                );
            }
            assert!(!commands.iter().any(|c| c.text == "173,519"), "{height}");
        }
    }

    #[test]
    fn a_long_text_keeps_its_rest_on_its_last_line() {
        let lines = vec!["a".to_string(), "b".to_string(), "c".to_string()];
        assert_eq!(clamp_lines(lines.clone(), 2), vec!["a", "b c"]);
        assert_eq!(clamp_lines(lines, 3).len(), 3);
    }
}
