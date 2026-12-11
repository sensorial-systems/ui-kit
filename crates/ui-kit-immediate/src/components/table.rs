use super::button::{Button, ButtonVariant};
use super::card::fill_box;
use super::feedback::{Badge, Spinner, StatusVariant};
use super::side_scroll::SideScroll;
use super::theme::with_alpha;
use super::Label;
use crate::icon::Icon;
use crate::vector::line;
use crate::{Area, Axis, Insets, Side, Size, Ui};
use ui_kit_core::{Color, Point, TextAlign};

/// A column of a [`Table`].
#[derive(Clone, Debug, PartialEq)]
pub struct TableColumn {
    pub title: String,
    /// The column's share of the table's width.
    pub weight: f32,
    pub align: TextAlign,
    pub sortable: bool,
}

impl TableColumn {
    pub fn new(title: impl Into<String>, weight: f32) -> Self {
        Self {
            title: title.into(),
            weight,
            align: TextAlign::Left,
            sortable: true,
        }
    }

    pub fn align(mut self, align: TextAlign) -> Self {
        self.align = align;
        self
    }

    pub fn sortable(mut self, sortable: bool) -> Self {
        self.sortable = sortable;
        self
    }
}

/// What a table cell shows.
#[derive(Clone, Debug, PartialEq)]
pub enum TableCell {
    Text(String),
    /// Text in a heavier weight, as an id or key column reads.
    Strong(String),
    /// Secondary text in the muted colour.
    Muted(String),
    /// A badge, filling the cell's width.
    Badge {
        text: String,
        color: Option<Color>,
        variant: StatusVariant,
        large: bool,
    },
}

impl TableCell {
    pub fn text(text: impl Into<String>) -> Self {
        Self::Text(text.into())
    }

    pub fn badge(text: impl Into<String>, variant: StatusVariant) -> Self {
        Self::Badge {
            text: text.into(),
            color: None,
            variant,
            large: false,
        }
    }

    /// The text the cell sorts by.
    pub fn sort_key(&self) -> &str {
        match self {
            TableCell::Text(text) | TableCell::Strong(text) | TableCell::Muted(text) => text,
            TableCell::Badge { text, .. } => text,
        }
    }
}

/// Which way a sorted column runs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SortDirection {
    #[default]
    Ascending,
    Descending,
}

/// The column a table is sorted by.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct TableSort {
    pub column: usize,
    pub direction: SortDirection,
}

/// How a [`Table`] looks and behaves.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct TableOptions {
    /// Tint every other row.
    pub striped: bool,
    /// Tint the row under the pointer.
    pub hoverable: bool,
    /// Shorter rows.
    pub compact: bool,
    /// No lines between rows.
    pub borderless: bool,
    /// Cover the rows with a spinner and ignore the pointer until loaded.
    pub loading: bool,
}

/// What a [`Table`] did this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TableResponse {
    /// The sort was changed by clicking a header.
    pub sorted: bool,
    /// How tall the table drew, header included.
    pub height: f32,
}

/// Rows of cells under a header that sorts them.
#[derive(Clone, Debug, PartialEq)]
pub struct Table<'a> {
    columns: &'a [TableColumn],
    rows: &'a [Vec<TableCell>],
    options: TableOptions,
    empty: &'a str,
}

const HEADER: f32 = 42.0;
/// The narrowest a column gets, whatever its heading. A table too narrow
/// for its columns scrolls sideways rather than squeeze them.
const COLUMN: f32 = 88.0;

impl<'a> Table<'a> {
    pub fn new(columns: &'a [TableColumn], rows: &'a [Vec<TableCell>]) -> Self {
        Self {
            columns,
            rows,
            options: TableOptions::default(),
            empty: "No data available",
        }
    }

    pub fn options(mut self, options: TableOptions) -> Self {
        self.options = options;
        self
    }

    /// What shows when there are no rows.
    pub fn empty_label(mut self, label: &'a str) -> Self {
        self.empty = label;
        self
    }

    pub fn row_height(&self) -> f32 {
        if self.options.compact {
            32.0
        } else {
            44.0
        }
    }

    /// How tall the table is, header included.
    pub fn height(&self) -> f32 {
        HEADER + self.rows.len().max(1) as f32 * self.row_height()
    }

    /// How tall the table is `width` wide: with a scrollbar under it if
    /// its columns don't fit.
    pub fn height_in(&self, ui: &Ui, width: f32) -> f32 {
        self.height() + SideScroll::bar_room(self.content_width(ui) > width + 0.5)
    }

    /// The least each column can be: its heading's width, and at least
    /// [`COLUMN`].
    fn least(&self, ui: &Ui) -> Vec<f32> {
        let heading = Label::new().size(14.0).weight(500);
        self.columns
            .iter()
            .map(|column| {
                let icon = if column.sortable { 24.0 } else { 0.0 };
                (heading.width(ui, &column.title) + icon + 28.0).max(COLUMN)
            })
            .collect()
    }

    /// How wide the columns are together at their least.
    fn content_width(&self, ui: &Ui) -> f32 {
        self.least(ui).iter().sum()
    }

    /// Each column's width in `width`: its share by weight, but never under
    /// its least -- a column held at its least leaves the rest to share
    /// what's left.
    fn widths(&self, least: &[f32], width: f32) -> Vec<f32> {
        let mut held = vec![false; least.len()];
        loop {
            let free = width
                - least
                    .iter()
                    .zip(&held)
                    .filter(|(_, held)| **held)
                    .map(|(least, _)| least)
                    .sum::<f32>();
            let weight: f32 = self
                .columns
                .iter()
                .zip(&held)
                .filter(|(_, held)| !**held)
                .map(|(column, _)| column.weight.max(0.0))
                .sum();
            let share = |column: &TableColumn| free * column.weight.max(0.0) / weight.max(0.001);
            let mut changed = false;
            for (i, column) in self.columns.iter().enumerate() {
                if !held[i] && share(column) < least[i] {
                    held[i] = true;
                    changed = true;
                }
            }
            if !changed {
                return self
                    .columns
                    .iter()
                    .enumerate()
                    .map(|(i, column)| if held[i] { least[i] } else { share(column) })
                    .collect();
            }
        }
    }

    /// The order the rows show in under `sort`.
    pub fn order(&self, sort: Option<TableSort>) -> Vec<usize> {
        let mut order: Vec<usize> = (0..self.rows.len()).collect();
        if let Some(sort) = sort {
            let key = |i: &usize| {
                self.rows[*i]
                    .get(sort.column)
                    .map(TableCell::sort_key)
                    .unwrap_or("")
            };
            order.sort_by(|a, b| key(a).cmp(key(b)));
            if sort.direction == SortDirection::Descending {
                order.reverse();
            }
        }
        order
    }

    /// Draw the table from the top of `area`, as tall as it is
    /// ([`TableResponse::height`]); `time` turns the loading spinner.
    pub fn show(
        &self,
        ui: &mut Ui,
        id: &str,
        mut area: Area,
        sort: &mut Option<TableSort>,
        time: f32,
    ) -> TableResponse {
        let mut response = TableResponse {
            sorted: false,
            height: self.height(),
        };
        // Too narrow for its columns, the table scrolls sideways: the
        // scroll is kept by the table, under its id.
        let needed = self.content_width(ui);
        let scrolls = needed > area.width() + 0.5;
        response.height += SideScroll::bar_room(scrolls);
        let mut view = area.take_at_most(Side::Top, response.height, 0.0);
        let bar = scrolls.then(|| SideScroll::take_bar(&mut view)).flatten();
        let room = view.rect();
        let content = if scrolls { needed } else { room.width };
        let key = format!("{id}-scroll");
        let mut scroll: SideScroll = ui.data(&key).unwrap_or_default();
        scroll.follow(ui, room, content);
        let sizes: Vec<Size> = self
            .widths(&self.least(ui), content)
            .into_iter()
            .map(Size::Fixed)
            .collect();
        response.sorted = self.draw(ui, id, scroll.content(&view, content), &sizes, sort, time);
        if let Some(bar) = bar {
            scroll.finish(ui, id, &view, bar, content, false);
        }
        ui.set_data(&key, scroll);
        response
    }

    fn draw(
        &self,
        ui: &mut Ui,
        id: &str,
        mut area: Area,
        sizes: &[Size],
        sort: &mut Option<TableSort>,
        time: f32,
    ) -> bool {
        let p = ui.theme.palette;
        let loading = self.options.loading;
        let cells = |row: Area| row.split(Axis::Horizontal, sizes, 0.0).unwrap_or_default();
        let header = area.take_at_most(Side::Top, HEADER, 0.0);
        let body = area.take_at_most(Side::Top, self.height() - HEADER, 0.0);
        let mut sorted = false;

        header.canvas(ui, |ui, rect| fill_box(ui, rect, p.raised, [0.0; 4], 8.0));
        for (i, (column, cell)) in self.columns.iter().zip(cells(header)).enumerate() {
            let active = sort.filter(|s| s.column == i);
            let mut button = Button::new(&column.title)
                .variant(ButtonVariant::Text)
                .align(column.align)
                .disabled(loading || !column.sortable);
            if column.sortable {
                button = button.trailing(match active.map(|s| s.direction) {
                    Some(SortDirection::Ascending) => Icon::ArrowUp,
                    Some(SortDirection::Descending) => Icon::ArrowDown,
                    None => Icon::ArrowUpDown,
                });
            }
            if button.show(ui, &format!("{id}-sort-{i}"), cell).clicked {
                *sort = Some(TableSort {
                    column: i,
                    direction: match active.map(|s| s.direction) {
                        Some(SortDirection::Ascending) => SortDirection::Descending,
                        _ => SortDirection::Ascending,
                    },
                });
                sorted = true;
            }
        }

        if self.rows.is_empty() {
            Label::muted()
                .align(TextAlign::Center)
                .show(ui, body, self.empty);
            return sorted;
        }
        // The rows, seen through the body; the body is kept for what covers
        // them while loading.
        let mut lines = body.scrolled(Axis::Vertical, body.height(), 0.0);
        for (position, index) in self.order(*sort).into_iter().enumerate() {
            let row = lines.take_at_most(Side::Top, self.row_height(), 0.0);
            let (hoverable, striped, borderless) = (
                self.options.hoverable && !loading,
                self.options.striped && position % 2 == 1,
                self.options.borderless,
            );
            row.canvas(ui, |ui, row| {
                let hovered = hoverable
                    && ui.pointer_over(row)
                    && ui.input().pointer.is_some_and(|pt| row.contains(pt));
                if striped || hovered {
                    fill_box(ui, row, p.raised, [0.0; 4], 0.0);
                }
                if !borderless {
                    let y = row.bottom() - 0.5;
                    line(ui, Point::new(row.x, y), Point::new(row.right(), y), 1.0, p.border);
                }
            });
            for ((column, cell), area) in self.columns.iter().zip(&self.rows[index]).zip(cells(row))
            {
                match cell {
                    TableCell::Badge {
                        text,
                        color,
                        variant,
                        large,
                    } => {
                        let mut badge = Badge::new(*variant);
                        if let Some(color) = color {
                            badge = badge.color(*color);
                        }
                        if *large {
                            badge = badge.large();
                        }
                        badge.show(
                            ui,
                            area.inset(Insets::symmetric(8.0, 0.0)).middle_band(24.0),
                            text,
                        );
                    }
                    TableCell::Text(text) | TableCell::Strong(text) | TableCell::Muted(text) => {
                        let label = match cell {
                            TableCell::Strong(_) => Label::new().weight(600),
                            TableCell::Muted(_) => Label::muted(),
                            _ => Label::new(),
                        };
                        // A row is one line tall: a cell too long for it ends in
                        // an ellipsis rather than run into the row under it.
                        label.align(column.align).ellipsis().show(
                            ui,
                            area.inset(Insets::new(12.0, 0.0, 8.0, 0.0)),
                            text,
                        );
                    }
                }
            }
        }

        if loading {
            body.canvas(ui, |ui, rect| {
                fill_box(ui, rect, with_alpha(p.background, 0.8), [0.0; 4], 0.0)
            });
            let label = Label::muted().size(13.0).weight(500);
            let text = "Loading";
            let width = 24.0 + 8.0 + label.width(ui, text);
            let height = body.height();
            let mut status = body.place_at_most(
                width,
                height,
                crate::HorizontalAlignment::Center,
                crate::VerticalAlignment::Top,
            );
            Spinner::new(20.0).show(ui, status.take_at_most(Side::Left, 24.0, 8.0), time);
            label.show(ui, status, text);
        }
        sorted
    }
}

