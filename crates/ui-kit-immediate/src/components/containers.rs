//! Larger building blocks: bills, metric cards, section headings, modals and
//! a browser frame with tabs.
use super::button::{Button, ButtonVariant};
use super::card::{fill_box, Card};
use super::charts::Sparkline;
use super::feedback::{Badge, ProgressBar, StatusVariant};
use super::input::TextInput;
use super::theme::with_alpha;
use super::Label;
use crate::icon::Icon;
use crate::vector::line;
use crate::{Area, Axis, Column, Insets, Key, Layer, Side, Ui};
use ui_kit_core::{Color, Point, TextAlign};

/// The bar before a section title, and the room between them.
const SECTION_BAR: (f32, f32) = (4.0, 12.0);

/// A section title with an accent bar before it.
pub fn section_heading(ui: &mut Ui, mut area: Area, title: &str) {
    let bar = area.take_at_most(Side::Left, SECTION_BAR.0, SECTION_BAR.1);
    let accent = ui.theme.palette.accent;
    bar.show(ui, |ui, bar| fill_box(ui, bar, accent, [0.0; 4], 0.0));
    Label::heading(20.0).show(ui, area, title);
}

/// How tall a [`section_heading`] `width` wide is: its title wraps.
pub fn section_heading_height(ui: &Ui, title: &str, width: f32) -> f32 {
    let text = width - SECTION_BAR.0 - SECTION_BAR.1;
    Label::heading(20.0).height(ui, title, text).max(24.0)
}

/// A line of a [`Bill`].
#[derive(Clone, Debug, PartialEq)]
pub struct BillItem {
    pub label: String,
    /// Quantity and unit price, as it should read.
    pub quantity: String,
    pub amount: String,
}

impl BillItem {
    pub fn new(
        label: impl Into<String>,
        quantity: impl Into<String>,
        amount: impl Into<String>,
    ) -> Self {
        Self {
            label: label.into(),
            quantity: quantity.into(),
            amount: amount.into(),
        }
    }
}

/// An invoice: a heading, a status, its lines and a total.
#[derive(Clone, Debug, PartialEq)]
pub struct Bill<'a> {
    pub kicker: &'a str,
    pub number: &'a str,
    pub status: (&'a str, StatusVariant),
    pub items: &'a [BillItem],
    pub total: &'a str,
    pub note: &'a str,
}

impl<'a> Bill<'a> {
    /// How tall it is `width` wide.
    pub fn height(&self, ui: &Ui, width: f32) -> f32 {
        self.column(ui, width).height()
    }

    pub fn show(&self, ui: &mut Ui, area: Area) {
        self.column(ui, area.width()).show(ui, area);
    }

    /// Its lines `width` wide, each as tall as its text wraps to.
    fn column(&self, ui: &Ui, width: f32) -> Column<'a> {
        let border = ui.theme.palette.border;
        let mut column = Column::new();
        let kicker = Label::muted().size(11.0).weight(700).ellipsis();
        let text = self.kicker;
        column.push(0.0, 22.0, move |ui, at| kicker.show(ui, at, text));
        let number = Label::heading(20.0).ellipsis();
        let text = self.number;
        column.push(14.0, 30.0, move |ui, at| number.show(ui, at, text));
        let (text, variant) = self.status;
        column.push(14.0, 24.0, move |ui, mut at| {
            let badge = Badge::new(variant);
            let width = badge.width(ui, text).max(92.0);
            badge.show(ui, at.take_at_most(Side::Left, width, 0.0), text);
        });
        let name = Label::new().size(13.0).weight(500);
        for (i, item) in self.items.iter().enumerate() {
            let name_height = name.height(ui, &item.label, width).max(24.0);
            let above = if i == 0 { 22.0 } else { 8.0 };
            column.push(above, name_height + 2.0 + 20.0 + 10.0, move |ui, mut at| {
                // The rule along its foot, inside it.
                at.canvas(ui, |ui, rule| {
                    let y = rule.bottom() - 0.5;
                    line(ui, Point::new(rule.x, y), Point::new(rule.right(), y), 1.0, border);
                });
                if let Some(at) = at.take(Side::Top, name_height, 2.0) {
                    name.show(ui, at, &item.label);
                }
                if let Some(mut details) = at.take(Side::Top, 20.0, 0.0) {
                    let amount = Label::new().size(13.0).weight(600).right().ellipsis();
                    let width = amount.width(ui, &item.amount);
                    let figure = details.take_at_most(Side::Right, width, 8.0);
                    amount.show(ui, figure, &item.amount);
                    let quantity = Label::muted().size(11.0).ellipsis();
                    quantity.show(ui, details, &item.quantity);
                }
            });
        }
        let total = self.total;
        column.push(14.0, 30.0, move |ui, mut at| {
            let sum = Label::heading(20.0).right().ellipsis();
            let figure = at.take_at_most(Side::Right, sum.width(ui, total), 8.0);
            sum.show(ui, figure, total);
            Label::heading(18.0).ellipsis().show(ui, at, "Total");
        });
        let note = Label::muted().size(12.0);
        let text = self.note;
        column.push(14.0, note.height(ui, text, width), move |ui, at| {
            note.show(ui, at, text)
        });
        column
    }
}

/// What a [`MetricCard`] draws under its value.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum MetricChart<'a> {
    #[default]
    None,
    Progress(f32),
    Sparkline(&'a [f32]),
}

/// A small card with a label, a large value and an optional chart.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MetricCard<'a> {
    pub label: &'a str,
    pub value: &'a str,
    pub color: Option<Color>,
    pub chart: MetricChart<'a>,
}

impl MetricCard<'_> {
    const INSETS: Insets = Insets::symmetric(16.0, 14.0);
    const CHART: f32 = 26.0;
    const VALUE: f32 = 36.0;

    fn caption() -> Label {
        Label::muted().size(13.0).weight(500)
    }

    /// Its value's label, set smaller where the value is wider than `width`
    /// at its full size (down to 16), and ending in an ellipsis below that.
    fn value(&self, ui: &Ui, width: f32) -> Label {
        let full = Label::heading(28.0);
        let wide = full.width(ui, self.value);
        // Sizes are snapped and glyphs hinted where they're drawn: a size
        // that fits to the pixel can come out a hair too wide, so it's
        // rounded down, with a little to spare.
        let size = if wide > width {
            (28.0 * 0.95 * width / wide).floor().max(16.0)
        } else {
            28.0
        };
        let value = Label::heading(size).ellipsis();
        match self.color {
            Some(color) => value.color(color),
            None => value,
        }
    }

    /// How tall it is `width` wide: its label wraps.
    pub fn height(&self, ui: &Ui, width: f32) -> f32 {
        let inner = width - Self::INSETS.horizontal() - Card::SHADOW.horizontal();
        let caption = Self::caption().height(ui, self.label, inner).max(20.0);
        Card::SHADOW.vertical() + Self::INSETS.vertical() + caption + 8.0 + Self::VALUE + Self::CHART
    }

    /// Draws it in `area`, its card's shadow ([`Card::SHADOW`]) included.
    pub fn show(&self, ui: &mut Ui, area: Area, glass: f32) {
        let surface = Card::new().glass(glass).show(ui, area);
        let mut inside = surface.inset(Self::INSETS);
        let chart = inside.take_at_most(Side::Bottom, Self::CHART, 0.0);
        let caption = Self::caption();
        let caption_height = caption.height(ui, self.label, inside.width()).max(20.0);
        if let Some(at) = inside.take(Side::Top, caption_height, 8.0) {
            caption.show(ui, at, self.label);
        }
        if let Some(at) = inside.take(Side::Top, Self::VALUE, 0.0) {
            self.value(ui, at.width()).show(ui, at, self.value);
        }
        match self.chart {
            MetricChart::None => {}
            MetricChart::Progress(fraction) => {
                ProgressBar::new().show(ui, chart.middle_band(8.0), fraction)
            }
            MetricChart::Sparkline(values) => Sparkline::new().show(ui, chart, values),
        }
    }
}

/// A dialog over a dimmed page.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Modal {
    width: f32,
    height: f32,
    glass: f32,
}

impl Modal {
    pub fn new(width: f32, height: f32) -> Self {
        Self {
            width,
            height,
            glass: 1.0,
        }
    }

    pub fn glass(mut self, glass: f32) -> Self {
        self.glass = glass;
        self
    }

    /// Draw the dialog over `area` (the page, dimmed under it), in its
    /// middle on [`Layer::MODAL`], its card's shadow round it. `body` is
    /// given the dialog's card, less a column at its right for the close
    /// button. Returns whether the close button or Escape asked to close
    /// it, and what `body` returned.
    pub fn show<R>(
        &self,
        ui: &mut Ui,
        id: &str,
        area: Area,
        body: impl FnOnce(&mut Ui, Area) -> R,
    ) -> (bool, R) {
        ui.with_layer(Layer::MODAL, |ui| {
            // The scrim takes the pointer from the whole page.
            let scrim = ui.theme.palette.scrim;
            area.canvas(ui, |ui, rect| {
                ui.reserve(Layer::MODAL, rect);
                fill_box(ui, rect, scrim, [0.0; 4], 0.0);
            });
            let dialog = area.place_at_most(
                self.width + Card::SHADOW.horizontal(),
                self.height + Card::SHADOW.vertical(),
                crate::HorizontalAlignment::Center,
                crate::VerticalAlignment::Center,
            );
            let mut card = Card::new().glass(self.glass).show(ui, dialog);
            let mut corner = card.take_at_most(Side::Right, 32.0 + 18.0, 0.0);
            corner.skip(Side::Top, 12.0);
            let close = corner.take_at_most(Side::Top, 32.0, 0.0);
            let close = {
                let mut close = close;
                close.take_at_most(Side::Left, 32.0, 0.0)
            };
            let closed = Button::icon_only(Icon::Close)
                .variant(ButtonVariant::Text)
                .show(ui, &format!("{id}-close"), close)
                .clicked
                || ui.consume_key(Key::Escape);
            (closed, body(ui, card))
        })
    }
}

/// What a [`Browser`] keeps: its tabs, the one showing and the address typed.
#[derive(Clone, Debug, PartialEq)]
pub struct BrowserState {
    pub tabs: Vec<String>,
    pub active: usize,
    pub address: String,
}

impl BrowserState {
    pub fn new(tabs: Vec<String>) -> Self {
        let address = tabs.first().cloned().unwrap_or_default();
        Self {
            tabs,
            active: 0,
            address,
        }
    }

    /// What the active tab shows.
    pub fn current(&self) -> &str {
        self.tabs.get(self.active).map_or("", String::as_str)
    }
}

/// Something done in a [`Browser`]'s chrome.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BrowserEvent {
    Back,
    Forward,
    Navigate(String),
    SelectTab(usize),
    CloseTab(usize),
    NewTab,
}

/// Browser chrome: back, forward, an address bar and tabs over a content area.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Browser;

impl Browser {
    /// Draw the chrome in `area`. Tabs and the address update `state`; the
    /// events say what happened, and the returned area is where the page goes.
    pub fn show(
        &self,
        ui: &mut Ui,
        id: &str,
        area: Area,
        state: &mut BrowserState,
    ) -> (Vec<BrowserEvent>, Area) {
        let p = ui.theme.palette;
        let mut events = Vec::new();
        area.canvas(ui, |ui, rect| fill_box(ui, rect, p.surface, p.border, 12.0));
        let mut chrome = area.pad(8.0);
        let mut toolbar = chrome.take_at_most(Side::Top, 34.0, 10.0);
        let nav = |icon| Button::icon_only(icon).variant(ButtonVariant::Text);
        if nav(Icon::ChevronLeft)
            .show(ui, &format!("{id}-back"), toolbar.take_at_most(Side::Left, 34.0, 2.0))
            .clicked
        {
            events.push(BrowserEvent::Back);
        }
        if nav(Icon::ChevronRight)
            .show(ui, &format!("{id}-forward"), toolbar.take_at_most(Side::Left, 34.0, 2.0))
            .clicked
        {
            events.push(BrowserEvent::Forward);
        }
        let go = toolbar.take_at_most(Side::Right, 34.0, 2.0);
        toolbar.skip(Side::Left, 10.0);
        toolbar.skip(Side::Right, 6.0);
        TextInput::new("Address").show(
            ui,
            &format!("{id}-address"),
            toolbar,
            &mut state.address,
        );
        let submitted = ui.focused(&format!("{id}-address")) && ui.input().activate;
        if nav(Icon::CornerDownLeft)
            .show(ui, &format!("{id}-go"), go)
            .clicked
            || submitted
        {
            if let Some(tab) = state.tabs.get_mut(state.active) {
                *tab = state.address.clone();
            }
            events.push(BrowserEvent::Navigate(state.address.clone()));
        }

        let mut tabs = chrome.take_at_most(Side::Top, 34.0, 10.0);
        let add = tabs.take_at_most(Side::Right, 32.0, 8.0);
        let mut close = None;
        for i in 0..state.tabs.len() {
            let Some(mut title) = tabs.take(Side::Left, 172.0, 8.0) else {
                break;
            };
            let cross = title.take_at_most(Side::Right, 28.0, 0.0);
            let label = if state.tabs[i].is_empty() {
                "New tab".to_string()
            } else {
                state.tabs[i].clone()
            };
            let variant = if state.active == i {
                ButtonVariant::Secondary
            } else {
                ButtonVariant::Text
            };
            if Button::new(&label)
                .variant(variant)
                .show(ui, &format!("{id}-tab-{i}"), title)
                .clicked
            {
                state.active = i;
                state.address = state.tabs[i].clone();
                events.push(BrowserEvent::SelectTab(i));
            }
            if nav(Icon::Close)
                .show(ui, &format!("{id}-close-{i}"), cross)
                .clicked
            {
                close = Some(i);
            }
        }
        if let Some(i) = close {
            state.tabs.remove(i);
            if state.tabs.is_empty() {
                state.tabs.push(String::new());
            }
            state.active = state.active.min(state.tabs.len() - 1);
            state.address = state.current().to_string();
            events.push(BrowserEvent::CloseTab(i));
        }
        if nav(Icon::Plus)
            .show(ui, &format!("{id}-new-tab"), add)
            .clicked
        {
            state.tabs.push(String::new());
            state.active = state.tabs.len() - 1;
            state.address.clear();
            events.push(BrowserEvent::NewTab);
        }
        (events, chrome)
    }
}

/// The heading row of a card: a title, and a muted line under it saying what
/// the card is about. Returns what is left of `area` under the heading.
pub fn card_header(ui: &mut Ui, mut area: Area, title: &str, subtitle: &str) -> Area {
    let height = if subtitle.is_empty() { 26.0 } else { 46.0 };
    let mut lines = area.take_at_most(Side::Top, height, 14.0);
    Label::heading(16.0).show(ui, lines.take_at_most(Side::Top, 24.0, 2.0), title);
    if !subtitle.is_empty() {
        Label::muted().size(12.0).show(ui, lines, subtitle);
    }
    area
}

/// One line of a list of facts: a muted caption on the left, its value on
/// the right. Halves of any row, however narrow: a row thinner than the gap
/// between them gets thin halves, not a panic.
pub fn stat_row(ui: &mut Ui, area: Area, caption: &str, value: &str) {
    let [left, right]: [Area; 2] = area
        .even(Axis::Horizontal, 2, 8.0)
        .try_into()
        .unwrap_or_else(|_| unreachable!("`even` gives the count it is asked for"));
    Label::muted().size(13.0).show(ui, left, caption);
    Label::new()
        .size(13.0)
        .weight(600)
        .align(TextAlign::Right)
        .show(ui, right, value);
}

/// A short message in the middle of an area that has nothing else to show,
/// with an icon over it.
pub fn empty_state(ui: &mut Ui, area: Area, icon: Icon, title: &str, body: &str) {
    let p = ui.theme.palette;
    let width = area.width().min(420.0);
    let mut lines = area.place_at_most(
        width,
        96.0,
        crate::HorizontalAlignment::Center,
        crate::VerticalAlignment::Center,
    );
    let color = with_alpha(p.muted, 0.7);
    lines
        .take_at_most(Side::Top, 30.0, 6.0)
        .show(ui, |ui, at| icon.paint(ui, at.centered(28.0, 28.0), color));
    Label::new()
        .size(15.0)
        .weight(600)
        .align(TextAlign::Center)
        .show(ui, lines.take_at_most(Side::Top, 24.0, 6.0), title);
    Label::muted()
        .size(13.0)
        .align(TextAlign::Center)
        .show(ui, lines, body);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Harness;
    use ui_kit_core::Rect;

    /// A row narrower than the gap between caption and value, as a collapsed pane
    /// hands out: drawn, not a panic.
    #[test]
    fn stat_row_fits_a_row_thinner_than_its_gap() {
        let mut harness = Harness::new(Rect::new(0.0, 0.0, 240.0, 100.0));
        for width in [0.0, 3.0, 7.9, 120.0] {
            harness.run(&mut |ui: &mut Ui| {
                stat_row(ui, Area::root(Rect::new(0.0, 0.0, width, 18.0)), "Used", "1.0 GiB");
            });
        }
    }
}
