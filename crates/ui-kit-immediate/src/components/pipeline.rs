//! A kanban board: cards in columns, moved by dragging.
use super::card::fill_box;
use super::feedback::Badge;
use super::side_scroll::SideScroll;
use super::theme::{is_dark, on, with_alpha};
use super::Label;
use crate::{Area, Axis, CursorIcon, Insets, Layer, Stack, Ui};
use ui_kit_core::{Color, Point, Rect, TextAlign};

/// A column of a [`PipelineBoard`].
#[derive(Clone, Debug, PartialEq)]
pub struct PipelineColumn {
    pub id: String,
    pub label: String,
}

impl PipelineColumn {
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
        }
    }
}

/// A card on a [`PipelineBoard`], in the column at index `column`.
#[derive(Clone, Debug, PartialEq)]
pub struct PipelineCard {
    pub id: String,
    pub title: String,
    pub column: usize,
    /// A colour for the card's group, shown as a stripe.
    pub color: Option<Color>,
}

impl PipelineCard {
    pub fn new(id: impl Into<String>, title: impl Into<String>, column: usize) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            column,
            color: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Drag {
    card: usize,
    /// Where the pointer was pressed, and where on the card.
    origin: Point,
    grab: Point,
    moved: bool,
}

/// What a [`PipelineBoard`] keeps between frames: the selection and any drag.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PipelineState {
    /// Indices into the cards.
    pub selected: Vec<usize>,
    drag: Option<Drag>,
    /// How far the columns are scrolled sideways, when they don't fit.
    scroll: SideScroll,
}

impl PipelineState {
    /// Whether a card is being dragged.
    pub fn dragging(&self) -> bool {
        self.drag.is_some_and(|drag| drag.moved)
    }

    /// Forget a drag, as when the window loses focus.
    pub fn cancel_drag(&mut self) {
        self.drag = None;
    }

    /// The cards a drag of `card` moves: the selection if it is part of it.
    fn moving(&self, card: usize) -> Vec<usize> {
        if self.selected.contains(&card) {
            self.selected.clone()
        } else {
            vec![card]
        }
    }
}

/// What happened on a [`PipelineBoard`] this frame.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PipelineResponse {
    /// The card pressed, if one was.
    pub pressed: Option<usize>,
    /// Cards dropped into another column, as `(card, column)`.
    pub moved: Vec<(usize, usize)>,
}

const CARD: f32 = 66.0;
const GAP: f32 = 8.0;
const HEADING: f32 = 22.0;
/// How far the pointer has to travel before a press becomes a drag.
const DRAG_THRESHOLD: f32 = 4.0;
/// The narrowest a column gets. A board too narrow for its columns at
/// this width scrolls sideways rather than squeeze them.
const COLUMN: f32 = 136.0;
const COLUMN_GAP: f32 = 4.0;
/// How near a side of the board a dragged card scrolls it that way, and
/// how far each frame.
const EDGE: f32 = 32.0;
const EDGE_STEP: f32 = 8.0;

/// Columns of cards that can be selected (Shift adds to the selection) and
/// dragged between columns.
#[derive(Clone, Debug, PartialEq)]
pub struct PipelineBoard<'a> {
    columns: &'a [PipelineColumn],
}

impl<'a> PipelineBoard<'a> {
    pub fn new(columns: &'a [PipelineColumn]) -> Self {
        Self { columns }
    }

    /// How tall the board needs to be `width` wide for `cards`, with room to
    /// drop one more into the fullest column, and for a scrollbar if its
    /// columns don't fit side by side.
    pub fn height(&self, cards: &[PipelineCard], width: f32) -> f32 {
        let tallest = (0..self.columns.len())
            .map(|c| cards.iter().filter(|card| card.column == c).count())
            .max()
            .unwrap_or(0);
        let bar = SideScroll::bar_room(self.scrolls(width));
        8.0 + HEADING + 14.0 + (tallest + 1) as f32 * (CARD + GAP) + 8.0 + bar
    }

    /// How wide the columns are together at their narrowest.
    fn content_width(&self) -> f32 {
        self.width_of(COLUMN)
    }

    /// How wide the columns are together, each `column` wide.
    fn width_of(&self, column: f32) -> f32 {
        let count = self.columns.len() as f32;
        count * column + (count - 1.0).max(0.0) * COLUMN_GAP
    }

    /// How wide the columns are together in a board `width` wide that
    /// scrolls: as many as fit at their narrowest share it exactly, so at
    /// rest none is cut by its side.
    fn scrolled_width(&self, width: f32) -> f32 {
        let shown = ((width + COLUMN_GAP) / (COLUMN + COLUMN_GAP))
            .floor()
            .max(1.0);
        self.width_of((width - (shown - 1.0) * COLUMN_GAP) / shown)
    }

    /// Whether the columns are too wide together for `width`.
    fn scrolls(&self, width: f32) -> bool {
        self.content_width() > width + 0.5
    }

    /// Draw the board and move cards that are dropped. `extend` adds a pressed
    /// card to the selection instead of replacing it, as Shift does.
    pub fn show(
        &self,
        ui: &mut Ui,
        id: &str,
        area: Area,
        cards: &mut [PipelineCard],
        state: &mut PipelineState,
        extend: bool,
    ) -> PipelineResponse {
        let p = ui.theme.palette;
        let pointer = ui.input().pointer;
        let down = ui.input().down;
        let mut response = PipelineResponse::default();
        state.selected.retain(|i| *i < cards.len());
        if let (Some(drag), Some(pt)) = (&mut state.drag, pointer) {
            drag.moved |= (pt.x - drag.origin.x).hypot(pt.y - drag.origin.y) > DRAG_THRESHOLD;
        }
        let dragging = state.drag.filter(|drag| drag.moved);
        let moving = dragging
            .map(|drag| state.moving(drag.card))
            .unwrap_or_default();

        // The columns, and under them a scrollbar if they don't fit.
        let scrolls = self.scrolls(area.width());
        let mut view = area;
        let bar = scrolls.then(|| SideScroll::take_bar(&mut view)).flatten();
        let room = view.rect();
        let content = self.scrolled_width(room.width);
        // Scroll by a drag under way, the wheel sideways, or a dragged card
        // held near either side.
        state.scroll.follow(ui, room, content);
        if let (Some(pt), true) = (pointer, dragging.is_some()) {
            if room.contains(pt) && pt.x < room.x + EDGE {
                state.scroll.nudge(-EDGE_STEP, room, content);
            } else if room.contains(pt) && pt.x > room.right() - EDGE {
                state.scroll.nudge(EDGE_STEP, room, content);
            }
        }
        let areas: Vec<Rect> = state
            .scroll
            .content(&view, content)
            .even(Axis::Horizontal, self.columns.len(), COLUMN_GAP)
            .iter()
            .map(Area::rect)
            .collect();
        let target = dragging
            .and(pointer)
            .filter(|pt| room.contains(*pt))
            .and_then(|pt| areas.iter().position(|area| area.contains(pt)));
        let mut previews = Vec::new();
        view.canvas(ui, |ui, _| {
            for (c, (column, area)) in self.columns.iter().zip(&areas).enumerate() {
                let hovered = target == Some(c);
                let count = cards.iter().filter(|card| card.column == c).count();
                if hovered {
                    fill_box(ui, *area, with_alpha(p.accent, 0.08), p.accent, 8.0);
                } else {
                    fill_box(
                        ui,
                        *area,
                        p.raised,
                        if dragging.is_some() {
                            with_alpha(p.accent, 0.35)
                        } else {
                            p.border
                        },
                        8.0,
                    );
                }
                let (heading, list) = area.inset(8.0).split_top(HEADING, 14.0);
                let badge =
                    Badge::new(Default::default()).color(if hovered { p.accent } else { p.muted });
                let count_text = count.to_string();
                let (title, count_rect) =
                    heading.split_right(badge.width(ui, &count_text).max(24.0), 6.0);
                Label::new().size(13.0).weight(600).ellipsis().paint(
                    ui,
                    title.inset_by(Insets::symmetric(2.0, 0.0)),
                    &column.label,
                );
                badge.paint(ui, count_rect.center_vertically(20.0), &count_text);

                let mut rows = Stack::new(list, GAP);
                for (index, card) in cards
                    .iter()
                    .enumerate()
                    .filter(|(_, card)| card.column == c)
                {
                    let slot = rows.row(CARD);
                    let lifted = moving.contains(&index);
                    let pressed = ui.interact(&format!("{id}-card-{}", card.id), slot);
                    if pressed.hovered && dragging.is_none() {
                        ui.set_cursor(CursorIcon::Grab);
                    }
                    if pressed.active && state.drag.is_none() {
                        if extend {
                            if let Some(i) = state.selected.iter().position(|s| *s == index) {
                                state.selected.remove(i);
                            } else {
                                state.selected.push(index);
                            }
                        } else if !state.selected.contains(&index) {
                            state.selected = vec![index];
                        }
                        if let Some(pt) = pointer {
                            state.drag = Some(Drag {
                                card: index,
                                origin: pt,
                                grab: Point::new(pt.x - slot.x, pt.y - slot.y),
                                moved: false,
                            });
                        }
                        response.pressed = Some(index);
                    }
                    if lifted {
                        // Where the card is lifted from: an outline of it.
                        fill_box(
                            ui,
                            slot,
                            with_alpha(p.accent, 0.04),
                            with_alpha(p.accent, 0.4),
                            8.0,
                        );
                        Label::muted().size(13.0).paint(
                            ui,
                            slot.inset(8.0).split_top(40.0, 0.0).0,
                            &card.title,
                        );
                    } else {
                        draw_card(ui, slot, card, state.selected.contains(&index));
                    }
                    if dragging.is_some_and(|drag| drag.card == index) {
                        previews.push((slot, card.clone()));
                    }
                }
                // Where the dropped cards will land.
                let incoming = moving.iter().filter(|i| cards[**i].column != c).count();
                if hovered && incoming > 0 {
                    let slot = rows.row(CARD);
                    fill_box(ui, slot, with_alpha(p.accent, 0.12), p.accent, 8.0);
                    let text = if incoming == 1 {
                        "Move here".to_string()
                    } else {
                        format!("Move {incoming} cards here")
                    };
                    Label::new()
                        .size(13.0)
                        .weight(600)
                        .color(p.accent)
                        .align(TextAlign::Center)
                        .paint(ui, slot, &text);
                }
            }
        });

        if let Some(bar) = bar {
            // A drag on the board between the cards scrolls it, as a
            // finger would; the cards took their presses first.
            let held = state.drag.is_some();
            state.scroll.finish(ui, id, &view, bar, content, held);
        }

        // The card follows the pointer above everything else.
        if let (Some(drag), Some(pt)) = (dragging, pointer) {
            ui.set_cursor(CursorIcon::Grabbing);
            if let Some((slot, card)) = previews.first() {
                let floating = Rect::new(
                    pt.x - drag.grab.x,
                    pt.y - drag.grab.y,
                    slot.width,
                    slot.height,
                );
                // Over the board, and held inside it: a card is dropped on
                // a column, so there's nowhere past the board to take it.
                view.canvas(ui, |ui, _| {
                    ui.with_layer(Layer::OVERLAY, |ui| {
                        let shadow = if is_dark(&p) {
                            [0.0, 0.0, 0.0, 0.4]
                        } else {
                            [0.06, 0.09, 0.18, 0.18]
                        };
                        ui.shadow_box(
                            floating.inset_by(Insets::new(0.0, 6.0, 0.0, -6.0)),
                            8.0,
                            16.0,
                            shadow,
                        );
                        draw_card(ui, floating, card, true);
                        if moving.len() > 1 {
                            let text = format!("+{}", moving.len() - 1);
                            let badge = Badge::new(Default::default()).color(p.accent);
                            let width = badge.width(ui, &text).max(26.0);
                            let chip = Rect::new(
                                floating.right() - width + 8.0,
                                floating.y - 10.0,
                                width,
                                22.0,
                            );
                            super::card::fill_box(ui, chip, p.accent, [0.0; 4], 11.0);
                            Label::new()
                                .size(12.0)
                                .weight(700)
                                .color(on(p.accent))
                                .align(TextAlign::Center)
                                .paint(ui, chip, &text);
                        }
                    });
                });
            }
        }

        if !down {
            if let Some(drag) = state.drag.take() {
                if let (true, Some(column)) = (drag.moved, target) {
                    for card in state.moving(drag.card) {
                        if cards[card].column != column {
                            cards[card].column = column;
                            response.moved.push((card, column));
                        }
                    }
                }
            }
        }
        response
    }
}

fn draw_card(ui: &mut Ui, rect: Rect, card: &PipelineCard, selected: bool) {
    let p = ui.theme.palette;
    fill_box(
        ui,
        rect,
        p.surface,
        if selected { p.accent } else { p.border },
        8.0,
    );
    let mut text = rect.inset(8.0);
    if let Some(color) = card.color {
        let (stripe, rest) = text.split_left(3.0, 8.0);
        fill_box(ui, stripe, color, [0.0; 4], 1.5);
        text = rest;
    }
    // A card is as tall as the others, so its title is cut to the two
    // lines it has room for rather than run past it.
    Label::new().size(13.0).weight(500).paint_clamped(
        ui,
        text.split_top(40.0, 0.0).0,
        &card.title,
        2,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Input;

    const BOARD: Rect = Rect {
        x: 0.0,
        y: 0.0,
        width: 290.0,
        height: 300.0,
    };

    fn columns() -> Vec<PipelineColumn> {
        (0..5)
            .map(|i| PipelineColumn::new(format!("c{i}"), format!("Column {i}")))
            .collect()
    }

    /// One frame with the pointer `at`, `down` or not; what it drew.
    fn frame(
        ui: &mut Ui,
        cards: &mut [PipelineCard],
        state: &mut PipelineState,
        at: Point,
        down: bool,
    ) -> Vec<crate::DrawCommand> {
        ui.begin(Input {
            pointer: Some(at),
            down,
            viewport: Some(Rect::new(0.0, 0.0, 800.0, 600.0)),
            ..Default::default()
        });
        let columns = columns();
        PipelineBoard::new(&columns).show(ui, "board", Area::root(BOARD), cards, state, false);
        ui.end().to_vec()
    }

    #[test]
    fn columns_too_wide_for_the_board_scroll_rather_than_squeeze() {
        let columns = columns();
        let board = PipelineBoard::new(&columns);
        assert!(board.scrolls(BOARD.width));
        assert!(board.height(&[], BOARD.width) > board.height(&[], 1000.0));
        let (mut ui, mut state) = (Ui::default(), PipelineState::default());
        let mut cards = [PipelineCard::new("a", "A card", 0)];
        let drawn = frame(&mut ui, &mut cards, &mut state, Point::new(0.0, 0.0), false);
        let headings: Vec<_> = drawn
            .iter()
            .filter(|c| c.text.starts_with("Column"))
            .collect();
        // Two columns fit the board whole; the rest are a scroll away.
        let shown: Vec<_> = headings
            .iter()
            .filter(|c| {
                c.clip
                    .is_none_or(|clip| clip.contains(Point::new(c.rect.x, c.rect.y)))
            })
            .collect();
        assert_eq!(shown.len(), 2, "{headings:?}");
        assert!(headings.iter().all(|c| c.rect.width >= 80.0));
    }

    #[test]
    fn dragging_between_the_cards_scrolls_the_board_and_stops_at_its_end() {
        let (mut ui, mut state) = (Ui::default(), PipelineState::default());
        let mut cards = [PipelineCard::new("a", "A card", 0)];
        let empty = Point::new(200.0, 250.0);
        frame(&mut ui, &mut cards, &mut state, empty, false);
        frame(&mut ui, &mut cards, &mut state, empty, true);
        frame(
            &mut ui,
            &mut cards,
            &mut state,
            Point::new(120.0, 250.0),
            true,
        );
        assert!(
            (state.scroll.offset - 80.0).abs() < 0.01,
            "{}",
            state.scroll.offset
        );
        frame(
            &mut ui,
            &mut cards,
            &mut state,
            Point::new(-2000.0, 250.0),
            true,
        );
        let most = PipelineBoard::new(&columns()).scrolled_width(BOARD.width - 0.0) - BOARD.width;
        assert!(
            (state.scroll.offset - most).abs() < 0.01,
            "{} of {most}",
            state.scroll.offset
        );
        frame(
            &mut ui,
            &mut cards,
            &mut state,
            Point::new(-2000.0, 250.0),
            false,
        );
        assert!(!state.scroll.panning());
        assert_eq!(cards[0].column, 0, "a pan is not a drag of a card");
    }
}
