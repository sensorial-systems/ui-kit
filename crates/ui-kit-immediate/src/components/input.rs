use super::button::{Button, ButtonVariant};
use super::card::fill_box;
use super::theme::{base, faded, on, with_alpha};
use super::Label;
use crate::icon::Icon;
use crate::layout::{HorizontalAlignment, VerticalAlignment};
use crate::{Area, Axis, Response, Side, Ui};
use ui_kit_core::{Color, Rect, Style, TextAlign};

/// A single-line text field with a placeholder.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TextInput<'a> {
    placeholder: &'a str,
    disabled: bool,
}

impl<'a> TextInput<'a> {
    pub fn new(placeholder: &'a str) -> Self {
        Self {
            placeholder,
            disabled: false,
        }
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Edit `value`; the response is `changed` when it was typed into.
    pub fn show(&self, ui: &mut Ui, id: &str, area: Area, value: &mut String) -> Response {
        area.show(ui, |ui, rect| self.paint(ui, id, rect, value))
    }

    /// The field at `rect`, inside the area being drawn.
    pub(crate) fn paint(&self, ui: &mut Ui, id: &str, rect: Rect, value: &mut String) -> Response {
        let p = ui.theme.palette;
        let style = base(ui);
        ui.with_style(style, |ui| {
            if self.disabled {
                ui.paint("text_input", value, rect, 0.0, Response::default(), false);
                return Response::default();
            }
            let response = ui.text_input(id, rect, value);
            if let Some(command) = ui.last_command_mut() {
                // A selection highlight in the accent.
                if command.value > 0.5 {
                    command.style.fill = with_alpha(p.accent, 0.2);
                }
                if value.is_empty() {
                    command.text = self.placeholder.into();
                    command.style.foreground = p.muted;
                }
            }
            response
        })
    }
}

/// A field for one number, typed rather than dragged.
///
/// A [`Slider`] can only land on what the pointer can reach, and some numbers
/// are arrived at rather than hunted for: 1920, 0.004, a keyframe at exactly
/// 360 degrees. This is where they are said.
///
/// What is typed is parsed and clamped into the range; what will not parse
/// yet -- an empty field, a lone minus sign half way through a number --
/// leaves the value alone and stays on screen to be finished rather than
/// being taken away mid-word. The value is shown to [`NumberField::decimals`]
/// while the field is not being typed into.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NumberField {
    min: f32,
    max: f32,
    decimals: u8,
    font_size: f32,
    padding: Option<f32>,
    align: TextAlign,
    disabled: bool,
}

impl NumberField {
    /// A field for a number between `min` and `max`, either of which may be
    /// infinite where the number is not bounded.
    pub fn new(min: f32, max: f32) -> Self {
        Self {
            min,
            max,
            decimals: 2,
            font_size: 14.0,
            padding: None,
            align: TextAlign::Right,
            disabled: false,
        }
    }

    pub fn decimals(mut self, decimals: u8) -> Self {
        self.decimals = decimals;
        self
    }

    pub fn font_size(mut self, size: f32) -> Self {
        self.font_size = size;
        self
    }

    /// Space between the number and the field's sides.
    pub fn padding(mut self, padding: f32) -> Self {
        self.padding = Some(padding);
        self
    }

    pub fn align(mut self, align: TextAlign) -> Self {
        self.align = align;
        self
    }

    /// Shown as it is, but not typed into.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// The style the field and its number are drawn in.
    pub fn style(&self, ui: &Ui) -> Style {
        Style {
            font_size: self.font_size,
            text_padding: self
                .padding
                .unwrap_or_else(|| (self.font_size * 0.6).max(6.0)),
            text_align: self.align,
            ..base(ui)
        }
    }

    /// Edit `value`; the response is `changed` on the frame it was typed into.
    pub fn show(&self, ui: &mut Ui, id: &str, area: Area, value: &mut f32) -> Response {
        area.show(ui, |ui, rect| self.paint(ui, id, rect, value))
    }

    /// The field at `rect`, inside the area being drawn.
    pub(crate) fn paint(&self, ui: &mut Ui, id: &str, rect: Rect, value: &mut f32) -> Response {
        let p = ui.theme.palette;
        let style = self.style(ui);
        ui.with_style(style, |ui| {
            if self.disabled {
                // The same text the field would show, in a fill and a colour
                // that say it is not to be typed into.
                let text = format!("{:.*}", self.decimals as usize, *value);
                ui.paint("text_input", &text, rect, 0.0, Response::default(), false);
                if let Some(command) = ui.last_command_mut() {
                    command.style.fill = faded(command.style.fill, 0.5);
                    command.style.stroke = faded(command.style.stroke, 0.5);
                    command.style.foreground = p.muted;
                }
                return Response::default();
            }
            ui.number_input_f32(id, rect, value, self.min, self.max, self.decimals)
        })
    }
}

/// A button that opens a list of options, showing the chosen one and a chevron.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Select<'a> {
    value: &'a str,
    disabled: bool,
    font_size: Option<f32>,
}

impl<'a> Select<'a> {
    pub fn new(value: &'a str) -> Self {
        Self {
            value,
            disabled: false,
            font_size: None,
        }
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// The size of the chosen value's text; a button's by default.
    pub fn font_size(mut self, size: f32) -> Self {
        self.font_size = Some(size);
        self
    }

    /// Draw the closed select; `clicked` means it should open.
    pub fn show(&self, ui: &mut Ui, id: &str, area: Area) -> Response {
        let button = Button::new(self.value)
            .variant(ButtonVariant::Outline)
            .trailing(Icon::ChevronDown)
            .disabled(self.disabled);
        match self.font_size {
            Some(size) => button.font_size(size),
            None => button,
        }
        .show(ui, id, area)
    }
}

/// A box that is ticked or not, with its label beside it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Checkbox {
    disabled: bool,
}

/// A sliding on/off switch, with its label beside it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Switch {
    disabled: bool,
}

fn toggle(
    ui: &mut Ui,
    id: &str,
    area: Area,
    label: &str,
    value: &mut bool,
    disabled: bool,
    switch: bool,
) -> Response {
    let mut response = area.canvas(ui, |ui, rect| {
        if disabled {
            Response::default()
        } else {
            ui.interact(id, rect)
        }
    });
    if response.clicked {
        *value = !*value;
        response.changed = true;
    }
    let p = ui.theme.palette;
    let fade = if disabled { 0.5 } else { 1.0 };
    let color = faded(if *value { p.accent } else { p.border }, fade);
    let (width, height) = if switch { (40.0, 22.0) } else { (18.0, 18.0) };
    let mut text = area;
    let control = text.take_at_most(Side::Left, width, 10.0);
    let fill = if switch || *value { color } else { p.surface };
    let on_value = *value;
    control.show(ui, |ui, control| {
    let control = control.center_vertically(height);
    let value = &on_value;
    fill_box(
        ui,
        control,
        fill,
        color,
        if switch { height * 0.5 } else { 4.0 },
    );
    if switch {
        let knob = control.inset(3.0).align(
            16.0,
            16.0,
            if *value {
                HorizontalAlignment::Right
            } else {
                HorizontalAlignment::Left
            },
            VerticalAlignment::Center,
        );
        let knob_color = if *value { on(p.accent) } else { [1.0; 4] };
        fill_box(ui, knob, faded(knob_color, fade), [0.0; 4], 8.0);
    } else if *value {
        Icon::Check.paint(ui, control.inset(2.0), faded(on(p.accent), fade));
    }
    });
    Label::new()
        .color(faded(p.text, fade))
        .show(ui, text, label);
    response
}

impl Checkbox {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn show(
        &self,
        ui: &mut Ui,
        id: &str,
        area: Area,
        label: &str,
        value: &mut bool,
    ) -> Response {
        toggle(ui, id, area, label, value, self.disabled, false)
    }
}

impl Switch {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn show(
        &self,
        ui: &mut Ui,
        id: &str,
        area: Area,
        label: &str,
        value: &mut bool,
    ) -> Response {
        toggle(ui, id, area, label, value, self.disabled, true)
    }
}

/// A horizontal slider over a range, snapping to a step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slider {
    min: f32,
    max: f32,
    step: f32,
    disabled: bool,
}

impl Slider {
    pub fn new(min: f32, max: f32) -> Self {
        Self {
            min,
            max,
            step: 0.0,
            disabled: false,
        }
    }

    /// Snap to multiples of `step`; 0 slides freely.
    pub fn step(mut self, step: f32) -> Self {
        self.step = step.max(0.0);
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    fn snap(&self, value: f32) -> f32 {
        let value = if self.step > 0.0 {
            (value / self.step).round() * self.step
        } else {
            value
        };
        value.clamp(self.min.min(self.max), self.max.max(self.min))
    }

    /// Draws the slider in `area`, its thumb's travel kept in from the ends
    /// by half the thumb, so the thumb stays in the area at either end.
    pub fn show(&self, ui: &mut Ui, id: &str, area: Area, value: &mut f32) -> Response {
        area.show(ui, |ui, rect| self.paint(ui, id, rect, value))
    }

    /// The slider at `rect`, inside the area being drawn.
    pub(crate) fn paint(&self, ui: &mut Ui, id: &str, rect: Rect, value: &mut f32) -> Response {
        let mut response = if self.disabled {
            Response::default()
        } else {
            ui.interact(id, rect)
        };
        let before = *value;
        if response.active {
            if let Some(pt) = ui.input().pointer {
                let track = rect.inset_by(crate::Insets::symmetric(THUMB, 0.0));
                let fraction = ((pt.x - track.x) / track.width.max(1.0)).clamp(0.0, 1.0);
                *value = self.snap(self.min + fraction * (self.max - self.min));
            }
        }
        if ui.focused(id) && !self.disabled {
            let step = if self.step > 0.0 {
                self.step
            } else {
                (self.max - self.min) / 100.0
            };
            *value = self.snap(*value + ui.input().step as f32 * step);
        }
        response.changed = *value != before;
        let p = ui.theme.palette;
        let fraction = ((*value - self.min) / (self.max - self.min)).clamp(0.0, 1.0);
        let accent = if self.disabled {
            with_alpha(p.accent, 0.5)
        } else {
            p.accent
        };
        // The track runs the whole width; the thumb's centre travels it
        // half a thumb in from either end, so the thumb stays in the area.
        let track = rect.center_vertically(6.0);
        let travel = (rect.width - 2.0 * THUMB).max(0.0);
        fill_box(ui, track, p.raised, p.border, 3.0);
        let (done, _) = track.split_left(THUMB + travel * fraction, 0.0);
        fill_box(ui, done, accent, [0.0; 4], 3.0);
        // The thumb, centred on where the filled part ends.
        let (_, past) = rect.split_left(travel * fraction, 0.0);
        let thumb = past
            .split_left(2.0 * THUMB, 0.0)
            .0
            .center_vertically(2.0 * THUMB);
        fill_box(ui, thumb, accent, [0.0; 4], THUMB);
        response
    }
}

/// Half a [`Slider`]'s thumb: how far in from its area's ends its track is.
const THUMB: f32 = 7.0;

/// A colour square that can be clicked, outlined when hovered, filling `area`.
pub fn swatch(ui: &mut Ui, id: &str, area: Area, color: Color) -> Response {
    area.show(ui, |ui, rect| paint_swatch(ui, id, rect, color))
}

/// [`swatch`] at `rect`, inside the area being drawn.
pub(crate) fn paint_swatch(ui: &mut Ui, id: &str, rect: Rect, color: Color) -> Response {
    let response = ui.interact(id, rect);
    let p = ui.theme.palette;
    fill_box(
        ui,
        rect,
        color,
        if response.hovered { p.text } else { p.border },
        6.0,
    );
    response
}

/// A row of digit cells for a one-time code.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OtpInput {
    length: usize,
    cell: f32,
    gap: f32,
}

impl Default for OtpInput {
    fn default() -> Self {
        Self {
            length: 6,
            cell: 42.0,
            gap: 8.0,
        }
    }
}

impl OtpInput {
    pub fn new(length: usize) -> Self {
        Self {
            length,
            ..Self::default()
        }
    }

    /// How wide the cells are together.
    pub fn width(&self) -> f32 {
        self.length as f32 * (self.cell + self.gap) - self.gap
    }

    /// Edit `value`, keeping only digits and at most `length` of them.
    pub fn show(&self, ui: &mut Ui, id: &str, mut area: Area, value: &mut String) -> Response {
        let mut response = area.canvas(ui, |ui, rect| ui.interact(id, rect));
        let focused = ui.focused(id);
        let before = value.clone();
        if focused {
            if ui.input().backspace {
                value.pop();
            }
            let typed: String = ui.input().text.clone();
            value.extend(typed.chars().filter(|c| c.is_ascii_digit()));
        }
        *value = value
            .chars()
            .filter(|c| c.is_ascii_digit())
            .take(self.length)
            .collect();
        response.changed = *value != before;
        let p = ui.theme.palette;
        // Narrower than its cells want, they share what there is.
        let gaps = self.gap * self.length.saturating_sub(1) as f32;
        let width = ((area.width() - gaps) / self.length.max(1) as f32).min(self.cell);
        let used = width * self.length as f32 + gaps;
        let row = area.take_at_most(Side::Left, used, 0.0);
        for (i, cell) in row.even(Axis::Horizontal, self.length, self.gap).into_iter().enumerate() {
            let active = focused && i == value.chars().count().min(self.length - 1);
            let digit = value.chars().nth(i).map(String::from).unwrap_or_default();
            cell.show(ui, |ui, cell| {
                fill_box(
                    ui,
                    cell,
                    p.surface,
                    if active { p.accent } else { p.border },
                    8.0,
                );
                Label::new()
                    .size(20.0)
                    .weight(500)
                    .align(TextAlign::Center)
                    .paint(ui, cell, &digit);
            });
        }
        response
    }
}
