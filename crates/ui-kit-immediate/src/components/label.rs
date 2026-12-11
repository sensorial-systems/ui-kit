use super::theme::base;
use crate::Ui;
use crate::{Area, Side, TextOverflow};
use ui_kit_core::{Color, Rect, Style, TextAlign};

/// Text in a rect: body text by default, or muted, a heading, a caption.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Label {
    size: f32,
    weight: u16,
    color: Option<Color>,
    muted: bool,
    align: TextAlign,
    overflow: TextOverflow,
}

impl Default for Label {
    fn default() -> Self {
        Self {
            size: 14.0,
            weight: 400,
            color: None,
            muted: false,
            align: TextAlign::Left,
            overflow: TextOverflow::Wrap,
        }
    }
}

impl Label {
    pub fn new() -> Self {
        Self::default()
    }

    /// Secondary text in the palette's muted colour.
    pub fn muted() -> Self {
        Self {
            muted: true,
            ..Self::default()
        }
    }

    /// A section or card title: larger and semibold.
    pub fn heading(size: f32) -> Self {
        Self {
            size,
            weight: 600,
            ..Self::default()
        }
    }

    /// The muted heading over a group of controls.
    pub fn subheading() -> Self {
        Self {
            weight: 500,
            muted: true,
            ..Self::default()
        }
    }

    pub fn size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }

    pub fn weight(mut self, weight: u16) -> Self {
        self.weight = weight;
        self
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    pub fn align(mut self, align: TextAlign) -> Self {
        self.align = align;
        self
    }

    pub fn centered(self) -> Self {
        self.align(TextAlign::Center)
    }

    pub fn right(self) -> Self {
        self.align(TextAlign::Right)
    }

    /// What the text does when it is wider than its rect: wrap, by default.
    pub fn overflow(mut self, overflow: TextOverflow) -> Self {
        self.overflow = overflow;
        self
    }

    /// Stay on one line and end in an ellipsis where it would be cut.
    pub fn ellipsis(self) -> Self {
        self.overflow(TextOverflow::Ellipsis)
    }

    /// The style the text is drawn in.
    pub fn style(&self, ui: &Ui) -> Style {
        let p = ui.theme.palette;
        Style {
            foreground: self
                .color
                .unwrap_or(if self.muted { p.muted } else { p.text }),
            font_size: self.size,
            font_weight: self.weight,
            text_padding: 0.0,
            text_align: self.align,
            overflow: self.overflow,
            ..base(ui)
        }
    }

    /// How wide `text` is in this label's style.
    pub fn width(&self, ui: &Ui, text: &str) -> f32 {
        ui.text_width(text, &self.style(ui))
    }

    /// How tall `text` is `width` wide: its lines when it wraps, one line
    /// when it doesn't. The room to give it, so that it never runs down
    /// over what's under it.
    pub fn height(&self, ui: &Ui, text: &str, width: f32) -> f32 {
        let style = self.style(ui);
        let line = self.size * style.line_height.unwrap_or(LINE_HEIGHT);
        let lines = match self.overflow {
            TextOverflow::Wrap => ui.wrap_lines(text, &style, width.max(1.0)).len().max(1),
            _ => 1,
        };
        lines as f32 * line
    }

    /// Draws `text` off the top of `area`, taking as much of it as the text
    /// is tall at its width and `gap` under that; `false`, drawing nothing
    /// and taking nothing, when there isn't that much room.
    pub fn show_from_top(&self, ui: &mut Ui, area: &mut Area, text: &str, gap: f32) -> bool {
        let height = self.height(ui, text, area.width());
        match area.take(Side::Top, height, gap) {
            Some(place) => {
                self.show(ui, place, text);
                true
            }
            None => false,
        }
    }

    /// Draws `text` wrapped into `rect`, in as many lines as `rect` holds
    /// and at most `most`, the last ending in an ellipsis where the text is
    /// cut: text in a box of fixed size that never runs past it. The lines
    /// sit in the middle of `rect`, as one wrapped label would.
    pub fn show_clamped(&self, ui: &mut Ui, area: Area, text: &str, most: usize) {
        if !super::in_view(&area) {
            return;
        }
        area.show(ui, |ui, rect| self.paint_clamped(ui, rect, text, most));
    }

    /// [`Label::show_clamped`] in `rect`, inside the area being drawn.
    pub(crate) fn paint_clamped(&self, ui: &mut Ui, rect: Rect, text: &str, most: usize) {
        let style = self.style(ui);
        let line = self.size * style.line_height.unwrap_or(LINE_HEIGHT);
        let room = ((rect.height + 0.5) / line).floor().max(1.0) as usize;
        let fit = room.min(most.max(1));
        let mut lines = ui.wrap_lines(text, &style, rect.width.max(1.0));
        // Text that fits is drawn as it always is, as one label.
        if lines.len() <= fit {
            self.overflow(TextOverflow::Wrap).paint(ui, rect, text);
            return;
        }
        let rest = lines.split_off(fit - 1).join(" ");
        lines.push(rest);
        let single = self.ellipsis();
        let block = lines.len() as f32 * line;
        let mut rows = rect.split_top((rect.height - block).max(0.0) * 0.5, 0.0).1;
        for text in &lines {
            let (at, rest) = rows.split_top(line, 0.0);
            single.paint(ui, at, text);
            rows = rest;
        }
    }

    /// Draws `text` in `area`, held inside it.
    pub fn show(&self, ui: &mut Ui, area: Area, text: &str) {
        if !super::in_view(&area) {
            return;
        }
        area.show(ui, |ui, rect| self.paint(ui, rect, text));
    }

    /// Draws `text` at `rect`, inside the area being drawn: for a
    /// component's own text, where the area is already held.
    pub(crate) fn paint(&self, ui: &mut Ui, rect: Rect, text: &str) {
        let style = self.style(ui);
        ui.with_style(style, |ui| ui.label(rect, text));
    }
}

/// The renderer's line height, as a multiple of the size.
const LINE_HEIGHT: f32 = 1.25;
