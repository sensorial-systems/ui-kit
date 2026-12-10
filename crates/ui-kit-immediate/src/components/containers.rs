//! Larger building blocks: bills, metric cards, section headings, modals and
//! a browser frame with tabs.
use super::button::{Button, ButtonVariant};
use super::card::{panel, Card};
use super::charts::Sparkline;
use super::feedback::{Badge, ProgressBar, StatusVariant};
use super::input::TextInput;
use super::theme::with_alpha;
use super::Label;
use crate::icon::Icon;
use crate::vector::line;
use crate::{Area, Column, Flex, Insets, Key, Layer, Side, Size, Strip, Ui};
use ui_kit_core::{Color, Point, Rect, TextAlign};

/// The bar before a section title, and the room between them.
const SECTION_BAR: (f32, f32) = (4.0, 12.0);

/// A section title with an accent bar before it.
pub fn section_heading(ui: &mut Ui, rect: Rect, title: &str) {
    let (bar, text) = rect.split_left(SECTION_BAR.0, SECTION_BAR.1);
    panel(ui, bar, ui.theme.palette.accent, [0.0; 4], 0.0);
    Label::heading(20.0).show(ui, text, title);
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
        column.push(0.0, 22.0, move |ui, at| kicker.show(ui, at.rect(), text));
        let number = Label::heading(20.0).ellipsis();
        let text = self.number;
        column.push(14.0, 30.0, move |ui, at| number.show(ui, at.rect(), text));
        let (text, variant) = self.status;
        column.push(14.0, 24.0, move |ui, mut at| {
            let badge = Badge::new(variant);
            let width = badge.width(ui, text).max(92.0);
            badge.show(ui, at.take_at_most(Side::Left, width, 0.0).rect(), text);
        });
        let name = Label::new().size(13.0).weight(500);
        for (i, item) in self.items.iter().enumerate() {
            let name_height = name.height(ui, &item.label, width).max(24.0);
            let above = if i == 0 { 22.0 } else { 8.0 };
            column.push(above, name_height + 2.0 + 20.0 + 10.0, move |ui, mut at| {
                let rule = at.rect();
                if let Some(at) = at.take(Side::Top, name_height, 2.0) {
                    name.show(ui, at.rect(), &item.label);
                }
                if let Some(mut details) = at.take(Side::Top, 20.0, 0.0) {
                    let amount = Label::new().size(13.0).weight(600).right().ellipsis();
                    let width = amount.width(ui, &item.amount);
                    let figure = details.take_at_most(Side::Right, width, 8.0);
                    amount.show(ui, figure.rect(), &item.amount);
                    let quantity = Label::muted().size(11.0).ellipsis();
                    quantity.show(ui, details.rect(), &item.quantity);
                }
                let bottom = Point::new(rule.x, rule.bottom());
                line(
                    ui,
                    bottom,
                    Point::new(rule.right(), rule.bottom()),
                    1.0,
                    border,
                );
            });
        }
        let total = self.total;
        column.push(14.0, 30.0, move |ui, mut at| {
            let sum = Label::heading(20.0).right().ellipsis();
            let figure = at.take_at_most(Side::Right, sum.width(ui, total), 8.0);
            sum.show(ui, figure.rect(), total);
            Label::heading(18.0).ellipsis().show(ui, at.rect(), "Total");
        });
        let note = Label::muted().size(12.0);
        let text = self.note;
        column.push(14.0, note.height(ui, text, width), move |ui, at| {
            note.show(ui, at.rect(), text)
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
        let inner = width - Self::INSETS.horizontal();
        let caption = Self::caption().height(ui, self.label, inner).max(20.0);
        Self::INSETS.vertical() + caption + 8.0 + Self::VALUE + Self::CHART
    }

    pub fn show(&self, ui: &mut Ui, area: Area, glass: f32) {
        Card::new().glass(glass).show(ui, area.rect());
        let mut inside = area.inset(Self::INSETS);
        let chart = inside.take_at_most(Side::Bottom, Self::CHART, 0.0);
        let caption = Self::caption();
        let caption_height = caption.height(ui, self.label, inside.width()).max(20.0);
        if let Some(at) = inside.take(Side::Top, caption_height, 8.0) {
            caption.show(ui, at.rect(), self.label);
        }
        if let Some(at) = inside.take(Side::Top, Self::VALUE, 0.0) {
            self.value(ui, at.width()).show(ui, at.rect(), self.value);
        }
        match self.chart {
            MetricChart::None => {}
            MetricChart::Progress(fraction) => {
                ProgressBar::new().show(ui, chart.middle_band(8.0).rect(), fraction)
            }
            MetricChart::Sparkline(values) => Sparkline::new().show(ui, chart.rect(), values),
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

    /// Draw the dialog in the middle of `viewport` and its contents with
    /// `body`, given the dialog's rect. Returns whether the close button or
    /// Escape asked to close it, and what `body` returned.
    pub fn show<R>(
        &self,
        ui: &mut Ui,
        id: &str,
        viewport: Rect,
        body: impl FnOnce(&mut Ui, Rect) -> R,
    ) -> (bool, R) {
        ui.scoped(|ui| {
            ui.clip = None;
            ui.with_layer(Layer::MODAL, |ui| {
                // The scrim takes the pointer from the whole page.
                ui.reserve(Layer::MODAL, viewport);
                let scrim = ui.theme.palette.scrim;
                panel(ui, viewport, scrim, [0.0; 4], 0.0);
                let dialog = Rect::new(
                    viewport.x + (viewport.width - self.width) * 0.5,
                    viewport.y + (viewport.height - self.height) * 0.5,
                    self.width,
                    self.height,
                );
                Card::new().glass(self.glass).show(ui, dialog);
                let close = dialog.inset_by(Insets::new(0.0, 12.0, 18.0, 0.0)).align(
                    32.0,
                    32.0,
                    crate::HorizontalAlignment::Right,
                    crate::VerticalAlignment::Top,
                );
                let closed = Button::icon_only(Icon::Close)
                    .variant(ButtonVariant::Text)
                    .show(ui, &format!("{id}-close"), close)
                    .clicked
                    || ui.consume_key(Key::Escape);
                (closed, body(ui, dialog))
            })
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
    /// Draw the chrome in `rect`. Tabs and the address update `state`; the
    /// events say what happened, and the returned rect is where the page goes.
    pub fn show(
        &self,
        ui: &mut Ui,
        id: &str,
        rect: Rect,
        state: &mut BrowserState,
    ) -> (Vec<BrowserEvent>, Rect) {
        let p = ui.theme.palette;
        let mut events = Vec::new();
        panel(ui, rect, p.surface, p.border, 12.0);
        let mut chrome = Strip::column(rect.inset(8.0), 10.0);
        let mut toolbar = Strip::row(chrome.leading(34.0), 2.0);
        let nav = |icon| Button::icon_only(icon).variant(ButtonVariant::Text);
        if nav(Icon::ChevronLeft)
            .show(ui, &format!("{id}-back"), toolbar.leading(34.0))
            .clicked
        {
            events.push(BrowserEvent::Back);
        }
        if nav(Icon::ChevronRight)
            .show(ui, &format!("{id}-forward"), toolbar.leading(34.0))
            .clicked
        {
            events.push(BrowserEvent::Forward);
        }
        let go = toolbar.trailing(34.0);
        toolbar.skip_leading(10.0);
        toolbar.skip_trailing(6.0);
        TextInput::new("Address").show(
            ui,
            &format!("{id}-address"),
            toolbar.rest(),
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

        let mut tabs = Strip::row(chrome.leading(34.0), 8.0);
        let add = tabs.trailing(32.0);
        let mut close = None;
        for i in 0..state.tabs.len() {
            if tabs.remaining() < 172.0 {
                break;
            }
            let (title, cross) = tabs.leading(172.0).split_left(144.0, 0.0);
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
        (events, chrome.rest())
    }
}

/// The heading row of a card: a title, and a muted line under it saying what
/// the card is about. Returns what is left of `rect` under the heading.
pub fn card_header(ui: &mut Ui, rect: Rect, title: &str, subtitle: &str) -> Rect {
    let height = if subtitle.is_empty() { 26.0 } else { 46.0 };
    let (heading, rest) = rect.split_top(height, 14.0);
    let mut lines = Strip::column(heading, 2.0);
    Label::heading(16.0).show(ui, lines.leading(24.0), title);
    if !subtitle.is_empty() {
        Label::muted().size(12.0).show(ui, lines.rest(), subtitle);
    }
    rest
}

/// One line of a list of facts: a muted caption on the left, its value on
/// the right.
pub fn stat_row(ui: &mut Ui, rect: Rect, caption: &str, value: &str) {
    let [left, right] = Flex::row(8.0).split(rect, [Size::Fill(0.5), Size::Fill(0.5)]);
    Label::muted().size(13.0).show(ui, left, caption);
    Label::new()
        .size(13.0)
        .weight(600)
        .align(TextAlign::Right)
        .show(ui, right, value);
}

/// A short message in the middle of an area that has nothing else to show,
/// with an icon over it.
pub fn empty_state(ui: &mut Ui, rect: Rect, icon: Icon, title: &str, body: &str) {
    let p = ui.theme.palette;
    let block = rect.centered(rect.width.min(420.0), 96.0);
    let mut lines = Strip::column(block, 6.0);
    icon.paint(
        ui,
        lines.leading(30.0).centered(28.0, 28.0),
        with_alpha(p.muted, 0.7),
    );
    Label::new()
        .size(15.0)
        .weight(600)
        .align(TextAlign::Center)
        .show(ui, lines.leading(24.0), title);
    Label::muted()
        .size(13.0)
        .align(TextAlign::Center)
        .show(ui, lines.rest(), body);
}
