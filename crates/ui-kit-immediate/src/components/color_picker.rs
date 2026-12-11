use super::button::{Button, ButtonVariant};
use super::card::fill_box;
use super::input::{swatch, Slider, TextInput};
use super::with_handle;
use super::popup;
use super::theme::{rgb, DANGER, INFO, SUCCESS, WARNING};
use super::Label;
use crate::vector::fill_colored_triangles;
use crate::{Area, Axis, Insets, Placement, Response, Side, Ui};
use ui_kit_core::{Color, Rect};

/// A colour from hue, saturation and value, each 0 to 1.
pub fn hsv(h: f32, s: f32, v: f32) -> Color {
    let f = h.rem_euclid(1.0) * 6.0;
    let i = f.floor() as i32;
    let a = v * (1.0 - s);
    let b = v * (1.0 - (f - i as f32) * s);
    let c = v * (1.0 - (1.0 - (f - i as f32)) * s);
    let (r, g, b) = match i % 6 {
        0 => (v, c, a),
        1 => (b, v, a),
        2 => (a, v, c),
        3 => (a, b, v),
        4 => (c, a, v),
        _ => (v, a, b),
    };
    [r, g, b, 1.0]
}

/// Read `#RGB`, `#RGBA`, `#RRGGBB` or `#RRGGBBAA`.
pub fn parse_hex(s: &str) -> Option<Color> {
    let s = s.trim().strip_prefix('#')?;
    if !s.is_ascii() || ![3, 4, 6, 8].contains(&s.len()) {
        return None;
    }
    let bytes = if s.len() <= 4 {
        s.chars().flat_map(|c| [c, c]).collect::<String>()
    } else {
        s.into()
    };
    let mut result = [1.0; 4];
    for (i, part) in bytes.as_bytes().chunks_exact(2).enumerate() {
        result[i] = u8::from_str_radix(std::str::from_utf8(part).ok()?, 16).ok()? as f32 / 255.0;
    }
    Some(result)
}

/// How a [`ColorPicker`] lets a colour be chosen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ColorPickerMode {
    /// A saturation/value field and a hue strip.
    #[default]
    Canvas,
    Presets,
    Hex,
    Rgb,
    Hsl,
}

impl ColorPickerMode {
    pub const ALL: [ColorPickerMode; 5] = [
        ColorPickerMode::Canvas,
        ColorPickerMode::Presets,
        ColorPickerMode::Hex,
        ColorPickerMode::Rgb,
        ColorPickerMode::Hsl,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ColorPickerMode::Canvas => "Canvas",
            ColorPickerMode::Presets => "Presets",
            ColorPickerMode::Hex => "Hex",
            ColorPickerMode::Rgb => "RGB",
            ColorPickerMode::Hsl => "HSL",
        }
    }
}

/// A colour being edited, held as HSV and alpha with its hex text alongside.
#[derive(Clone, Debug, PartialEq)]
pub struct ColorPicker {
    pub hue: f32,
    pub saturation: f32,
    pub value: f32,
    pub alpha: f32,
    pub hex: String,
    pub mode: ColorPickerMode,
}

/// The preset swatches.
pub const PRESETS: [Color; 12] = [
    INFO,
    SUCCESS,
    WARNING,
    DANGER,
    rgb(0x8b5cf6),
    rgb(0xec4899),
    rgb(0x06b6d4),
    rgb(0xf97316),
    rgb(0xffffff),
    rgb(0x000000),
    rgb(0x64748b),
    rgb(0xa3e635),
];

impl ColorPicker {
    /// A picker starting at the colour `hex` names.
    pub fn new(hex: &str) -> Self {
        let mut picker = Self {
            hue: 0.0,
            saturation: 0.0,
            value: 0.0,
            alpha: 1.0,
            hex: hex.into(),
            mode: ColorPickerMode::Canvas,
        };
        picker.read_hex();
        picker
    }

    /// Take the colour from the hex text; false if it is not a colour.
    pub fn read_hex(&mut self) -> bool {
        let Some(rgb) = parse_hex(&self.hex) else {
            return false;
        };
        let max = rgb[0].max(rgb[1]).max(rgb[2]);
        let min = rgb[0].min(rgb[1]).min(rgb[2]);
        let d = max - min;
        if d > 0.00001 {
            self.hue = (if max == rgb[0] {
                (rgb[1] - rgb[2]) / d
            } else if max == rgb[1] {
                (rgb[2] - rgb[0]) / d + 2.0
            } else {
                (rgb[0] - rgb[1]) / d + 4.0
            })
            .rem_euclid(6.0)
                / 6.0;
        }
        self.saturation = if max == 0.0 { 0.0 } else { d / max };
        self.value = max;
        self.alpha = rgb[3];
        true
    }

    pub fn color(&self) -> Color {
        let mut c = hsv(self.hue, self.saturation, self.value);
        c[3] = self.alpha;
        c
    }

    /// Write the colour back to the hex text.
    pub fn update_hex(&mut self) {
        let c = self.color();
        self.hex = format!(
            "#{:02x}{:02x}{:02x}",
            (c[0] * 255.0).round() as u8,
            (c[1] * 255.0).round() as u8,
            (c[2] * 255.0).round() as u8
        );
        if self.alpha < 0.999 {
            self.hex += &format!("{:02x}", (self.alpha * 255.0).round() as u8);
        }
    }

    /// How tall the picker is.
    pub const HEIGHT: f32 = 344.0;

    /// Draw the picker in `area`; returns whether the colour changed.
    pub fn show(&mut self, ui: &mut Ui, id: &str, mut area: Area) -> bool {
        let mut changed = false;
        // Mode tabs, the mode's own controls, then alpha, hex and its validation.
        let tabs = area.take_at_most(Side::Top, 30.0, 12.0);
        let body = area.take_at_most(Side::Top, 190.0, 12.0);
        let mut footer = area;
        for (i, (mode, tab)) in ColorPickerMode::ALL
            .iter()
            .zip(tabs.even(Axis::Horizontal, 5, 0.0))
            .enumerate()
        {
            let variant = if self.mode == *mode {
                ButtonVariant::Selected
            } else {
                ButtonVariant::Text
            };
            if Button::new(mode.label())
                .variant(variant)
                .font_size(12.0)
                .padding(4.0)
                .show(
                    ui,
                    &format!("{id}-mode-{i}"),
                    tab.inset(Insets::new(0.0, 0.0, 4.0, 0.0)),
                )
                .clicked
            {
                self.mode = *mode;
            }
        }
        match self.mode {
            ColorPickerMode::Canvas => changed |= self.canvas(ui, id, body),
            ColorPickerMode::Presets => {
                let mut rows = body;
                let mut cells = Vec::new();
                while cells.len() < PRESETS.len() {
                    let Some(row) = rows.take(Side::Top, 56.0, 0.0) else {
                        break;
                    };
                    cells.extend(row.even(Axis::Horizontal, 6, 0.0));
                }
                for (i, (color, cell)) in PRESETS.iter().zip(cells).enumerate() {
                    let cell = cell.inset(Insets::new(0.0, 0.0, 8.0, 12.0));
                    if swatch(ui, &format!("{id}-preset-{i}"), cell, *color).clicked {
                        self.hex = format!(
                            "#{:02x}{:02x}{:02x}",
                            (color[0] * 255.0).round() as u8,
                            (color[1] * 255.0).round() as u8,
                            (color[2] * 255.0).round() as u8
                        );
                        self.read_hex();
                        changed = true;
                    }
                }
            }
            ColorPickerMode::Hex => {
                let mut body = body;
                Label::muted().size(13.0).show(
                    ui,
                    body.take_at_most(Side::Top, 50.0, 0.0),
                    "Use #RGB, #RGBA, #RRGGBB or #RRGGBBAA.",
                )
            }
            ColorPickerMode::Rgb | ColorPickerMode::Hsl => changed |= self.channels(ui, id, body),
        }
        if changed {
            self.update_hex();
        }

        let mut alpha = footer.take_at_most(Side::Top, 28.0, 12.0);
        Label::muted().size(12.0).weight(500).show(
            ui,
            alpha.take_at_most(Side::Left, 60.0, 4.0),
            "Alpha",
        );
        let before = self.alpha;
        Slider::new(0.0, 1.0)
            .step(0.01)
            .show(ui, &format!("{id}-alpha"), alpha, &mut self.alpha);
        if before != self.alpha {
            self.update_hex();
            changed = true;
        }
        let mut hex = footer.take_at_most(Side::Top, 34.0, 6.0);
        let invalid = footer.take_at_most(Side::Top, 20.0, 0.0);
        let preview = hex.take_at_most(Side::Right, 48.0, 10.0);
        if TextInput::new("#RRGGBB")
            .show(ui, &format!("{id}-hex"), hex, &mut self.hex)
            .changed
        {
            changed |= self.read_hex();
        }
        // A checkerboard behind the preview shows its transparency.
        let color = self.color();
        preview.show(ui, |ui, preview| {
            let mut rest = preview.split_top(34.0, 0.0).0;
            for row in 0..4 {
                let (band, below) = rest.split_top(8.5, 0.0);
                rest = below;
                for (col, cell) in band.columns(6, 0.0).into_iter().enumerate() {
                    let shade = if (row + col) % 2 == 0 {
                        rgb(0xffffff)
                    } else {
                        rgb(0xb0b0b0)
                    };
                    fill_box(ui, cell, shade, [0.0; 4], 0.0);
                }
            }
            super::input::paint_swatch(ui, &format!("{id}-preview"), preview, color);
        });
        if parse_hex(&self.hex).is_none() {
            Label::new()
                .size(12.0)
                .color(DANGER)
                .show(ui, invalid, "Invalid hex color");
        }
        changed
    }

    fn canvas(&mut self, ui: &mut Ui, id: &str, mut body: Area) -> bool {
        let mut changed = false;
        let canvas = body.take_at_most(Side::Top, 140.0, 12.0);
        let (saturation, value, hue) = (self.saturation, self.value, self.hue);
        let picked = canvas.show(ui, |ui, canvas| {
            let mut picked = None;
            let response = ui.interact(&format!("{id}-canvas"), canvas);
            if response.active {
                if let Some(pt) = ui.input().pointer {
                    picked = Some((
                        ((pt.x - canvas.x) / canvas.width).clamp(0.0, 1.0),
                        (1.0 - (pt.y - canvas.y) / canvas.height).clamp(0.0, 1.0),
                    ));
                }
            }
            let (saturation, value) = picked.unwrap_or((saturation, value));
            // A saturation/value field, sampled densely in one mesh.
            let (cw, ch) = (canvas.width / 40.0, 7.0);
            let mut vertices = Vec::with_capacity(20 * 40 * 6);
            for row in 0..20 {
                for col in 0..40 {
                    let (x, y) = (canvas.x + col as f32 * cw, canvas.y + row as f32 * ch);
                    for (u, v) in [
                        (0.0, 0.0),
                        (1.0, 0.0),
                        (0.0, 1.0),
                        (0.0, 1.0),
                        (1.0, 0.0),
                        (1.0, 1.0),
                    ] {
                        let c = hsv(
                            hue,
                            (col as f32 + u) / 40.0,
                            1.0 - (row as f32 + v) / 20.0,
                        );
                        vertices.push([x + u * cw, y + v * ch, c[0], c[1], c[2], 1.0]);
                    }
                }
            }
            fill_colored_triangles(ui, &vertices);
            let at = canvas.inset_by(Insets::new(
                saturation * canvas.width - 5.0,
                (1.0 - value) * canvas.height - 5.0,
                0.0,
                0.0,
            ));
            fill_box(ui, at.split_left(10.0, 0.0).0.split_top(10.0, 0.0).0, [0.0; 4], [1.0; 4], 5.0);
            picked
        });
        if let Some((saturation, value)) = picked {
            self.saturation = saturation;
            self.value = value;
            changed = true;
        }
        let mut hue = body.take_at_most(Side::Top, 44.0, 0.0);
        let slider = hue.take_at_most(Side::Top, 24.0, 2.0);
        let caption = hue;
        let before = self.hue;
        // The slider, and over its track the rainbow and a white thumb.
        let border = ui.theme.palette.border;
        slider.show(ui, |ui, rect| {
            Slider::new(0.0, 1.0)
                .step(0.001)
                .paint(ui, &format!("{id}-hue"), rect, &mut self.hue);
            gradient(
                ui,
                rect.center_vertically(10.0),
                &(0..=6)
                    .map(|i| hsv(i as f32 / 6.0, 1.0, 1.0))
                    .collect::<Vec<_>>(),
            );
            let travel = (rect.width - 14.0).max(0.0);
            let thumb = rect
                .split_left(travel * self.hue, 0.0)
                .1
                .split_left(14.0, 0.0)
                .0
                .center_vertically(14.0);
            fill_box(ui, thumb, [1.0; 4], border, 7.0);
        });
        changed |= before != self.hue;
        Label::muted().size(12.0).show(ui, caption, "Hue");
        changed
    }

    fn channels(&mut self, ui: &mut Ui, id: &str, body: Area) -> bool {
        let rgb_mode = self.mode == ColorPickerMode::Rgb;
        let c = self.color();
        let lightness = self.value * (1.0 - self.saturation * 0.5);
        let mut channels = if rgb_mode {
            [c[0] * 255.0, c[1] * 255.0, c[2] * 255.0]
        } else {
            [
                self.hue * 360.0,
                if lightness <= 0.0 || lightness >= 1.0 {
                    0.0
                } else {
                    (self.value - lightness) / lightness.min(1.0 - lightness) * 100.0
                },
                lightness * 100.0,
            ]
        };
        let before = channels;
        let labels = if rgb_mode {
            ["Red", "Green", "Blue"]
        } else {
            ["Hue", "Saturation", "Lightness"]
        };
        let mut rows = body;
        for i in 0..3 {
            let mut row = rows.take_at_most(Side::Top, 50.0, 12.0);
            let caption = row.take_at_most(Side::Top, 22.0, 4.0);
            let slider = row;
            Label::muted().size(12.0).weight(500).show(
                ui,
                caption,
                &format!("{}: {:.0}", labels[i], channels[i]),
            );
            let max = if rgb_mode {
                255.0
            } else if i == 0 {
                360.0
            } else {
                100.0
            };
            Slider::new(0.0, max).step(1.0).show(
                ui,
                &format!("{id}-channel-{i}"),
                slider,
                &mut channels[i],
            );
        }
        if before == channels {
            return false;
        }
        if rgb_mode {
            self.hex = format!(
                "#{:02x}{:02x}{:02x}{:02x}",
                channels[0].round() as u8,
                channels[1].round() as u8,
                channels[2].round() as u8,
                (self.alpha * 255.0).round() as u8
            );
            self.read_hex();
        } else {
            self.hue = (channels[0] / 360.0).rem_euclid(1.0);
            let l = channels[2] / 100.0;
            self.value = l + channels[1] / 100.0 * l.min(1.0 - l);
            self.saturation = if self.value == 0.0 {
                0.0
            } else {
                2.0 * (1.0 - l / self.value)
            };
        }
        true
    }
}

/// A horizontal gradient through `stops`, evenly spaced.
fn gradient(ui: &mut Ui, rect: Rect, stops: &[Color]) {
    let count = stops.len().saturating_sub(1).max(1);
    let mut vertices = Vec::with_capacity(count * 6);
    for i in 0..count {
        for (u, v) in [
            (0.0, 0.0),
            (1.0, 0.0),
            (0.0, 1.0),
            (0.0, 1.0),
            (1.0, 0.0),
            (1.0, 1.0),
        ] {
            let c = stops[(i + if u == 1.0 { 1 } else { 0 }).min(stops.len() - 1)];
            vertices.push([
                rect.x + (i as f32 + u) * rect.width / count as f32,
                rect.y + v * rect.height,
                c[0],
                c[1],
                c[2],
                c[3],
            ]);
        }
    }
    fill_colored_triangles(ui, &vertices);
}

/// What a [`ColorField`] keeps between frames.
#[derive(Clone, Debug, PartialEq)]
pub struct ColorFieldState {
    pub open: bool,
    pub picker: ColorPicker,
}

impl Default for ColorFieldState {
    fn default() -> Self {
        Self {
            open: false,
            picker: ColorPicker::new("#000000"),
        }
    }
}

/// A button showing a colour that opens a [`ColorPicker`] in a popover.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ColorField;

impl ColorField {
    /// The popover's size.
    pub const SIZE: (f32, f32) = (380.0, 408.0);

    /// Draw the field; `changed` means `value` was changed in the popover.
    pub fn show(
        &self,
        ui: &mut Ui,
        id: &str,
        area: Area,
        value: &mut String,
        state: &mut ColorFieldState,
    ) -> Response {
        let (area, handle) = with_handle(area);
        let rect = area.rect();
        let mut button = Button::new(value).variant(ButtonVariant::Outline);
        if let Some(color) = parse_hex(value) {
            button = button.swatch(color);
        }
        let mut response = button.show(ui, id, area);
        if response.clicked {
            state.open = !state.open;
            state.picker = ColorPicker::new(value);
        }
        if !state.open {
            return response;
        }
        let (width, height) = Self::SIZE;
        let float = popup::float(&handle, crate::Layer::OVERLAY, rect, width, height, Placement::Below, 4.0);
        let room = float.rect();
        let done = popup::show(ui, float, |ui, surface| {
            let mut inner = surface.inset(Insets::new(20.0, 18.0, 20.0, 14.0));
            let picker = inner.take_at_most(Side::Top, ColorPicker::HEIGHT, 0.0);
            if state.picker.show(ui, &format!("{id}-picker"), picker) {
                response.changed |= *value != state.picker.hex;
                *value = state.picker.hex.clone();
            }
            Button::new("Done")
                .show(
                    ui,
                    &format!("{id}-done"),
                    inner.place_at_most(
                        90.0,
                        32.0,
                        crate::HorizontalAlignment::Right,
                        crate::VerticalAlignment::Bottom,
                    ),
                )
                .clicked
        });
        if done || popup::dismissed(ui, &[room, rect]) {
            state.open = false;
        }
        response
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_round_trips_alpha_and_rejects_nonsense() {
        for value in ["#ff000080", "#3b82f6"] {
            let picker = ColorPicker::new(value);
            let mut copy = picker.clone();
            copy.update_hex();
            assert_eq!(copy.hex, value);
        }
        for value in ["ff0000", "#12", "#gggggg"] {
            assert!(parse_hex(value).is_none());
        }
    }
}
