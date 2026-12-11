//! Gauges: a gel meter in a glass well, power pips, and a speedometer dial.
//!
//! A meter's track is a well pressed into the surface, so it is lit the
//! other way round from a raised button: its top lip is in shadow and its
//! bottom lip catches the light. The gel that fills it is the buttons' gel.
//! The dial is a chrome bezel round a deep blue glass face, a sweep of
//! colour that climbs from cool to hot with the value, white ticks, a gel
//! needle and hub, and the reflection of the sky over its top half.

use ui_kit_core::{Color, Point, Rect, Style, TextAlign};
use ui_kit_immediate::{Area, Insets, TextOverflow, Ui};

use crate::bubbles::glint_mesh;
use crate::color::{mix, rgb, white, with_alpha, Gel, LAGOON, SHADOW};
use crate::gel::{gel_mesh, orb, orb_mesh, orb_reach};
use crate::mesh::{
    arc_segments, centred_on, circle, eased, ellipse, inset, moved, rounded_rect, square, Mesh,
    Stop,
};

/// A horizontal gel meter: boost, health, throttle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Meter {
    gel: Gel,
    segments: usize,
    glint: bool,
    thickness: Option<f32>,
}

impl Default for Meter {
    fn default() -> Self {
        Self {
            gel: Gel::LIME,
            segments: 0,
            glint: true,
            thickness: None,
        }
    }
}

impl Meter {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn gel(mut self, gel: Gel) -> Self {
        self.gel = gel;
        self
    }

    /// Engraved divisions across the track, or 0 for none.
    pub fn segments(mut self, segments: usize) -> Self {
        self.segments = segments;
        self
    }

    /// A glint at the head of the fill.
    pub fn glint(mut self, glint: bool) -> Self {
        self.glint = glint;
        self
    }

    /// How thick the track is, across the middle of the meter's area; the
    /// rest is room for the glint to shine into. The whole area's height
    /// by default.
    pub fn thickness(mut self, thickness: f32) -> Self {
        self.thickness = Some(thickness.max(0.0));
        self
    }

    /// Draw it in `area`, filled to `value`, 0 to 1.
    pub fn show(&self, ui: &mut Ui, area: Area, value: f32) {
        area.show(ui, |ui, rect| {
            let track = self.thickness.map_or(rect, |t| rect.center_vertically(t));
            self.paint(ui, track, value);
        });
    }

    /// The track at `rect`, inside the area being drawn.
    fn paint(&self, ui: &mut Ui, rect: Rect, value: f32) {
        if rect.width <= 4.0 || rect.height <= 4.0 {
            return;
        }
        let value = value.clamp(0.0, 1.0);
        let r = rect.height * 0.5;
        let segments = arc_segments(r);
        let mut mesh = Mesh::new();
        // The well: shadowed top lip, lit bottom lip, dark glass inside.
        let outline = rounded_rect(rect, [r; 4], segments);
        mesh.vertical(
            &outline,
            rect.y,
            rect.bottom(),
            &[
                (0.0, [0.0, 0.08, 0.2, 0.55]),
                (0.5, [0.1, 0.25, 0.45, 0.4]),
                (1.0, white(0.85)),
            ],
        );
        let lip = (rect.height * 0.08).clamp(1.0, 2.0);
        let well = inset(rect, lip);
        let well_r = (r - lip).max(0.0);
        let well_path = rounded_rect(well, [well_r; 4], segments);
        mesh.vertical(
            &well_path,
            well.y,
            well.bottom(),
            &[
                (0.0, [0.0, 0.07, 0.18, 0.85]),
                (0.35, [0.02, 0.16, 0.34, 0.72]),
                (1.0, [0.06, 0.3, 0.55, 0.6]),
            ],
        );
        // The gel, as far as the value: a capsule of its own once it is
        // longer than it is tall, and cut from one before that.
        let fill = inset(well, (rect.height * 0.06).clamp(0.5, 1.5));
        let length = fill.width * value;
        if length > 0.5 {
            let body = fill.inset_by(Insets::new(
                0.0,
                0.0,
                fill.width - length.max(fill.height),
                0.0,
            ));
            let gel = gel_mesh(body, fill.height * 0.5, &self.gel, 0.0);
            if length < fill.height {
                let cut = [
                    Point::new(fill.x, fill.y - 1.0),
                    Point::new(fill.x + length, fill.y - 1.0),
                    Point::new(fill.x + length, fill.bottom() + 1.0),
                    Point::new(fill.x, fill.bottom() + 1.0),
                ];
                mesh.append(gel.clipped(&cut));
            } else {
                mesh.append(gel);
            }
        }
        // Engraved divisions: a dark groove with a lit edge beside it.
        for i in 1..self.segments {
            let x = well.x + well.width * i as f32 / self.segments as f32;
            let groove = |x0: f32, w: f32, color: Color, mesh: &mut Mesh| {
                let path = [
                    Point::new(x0, well.y + 1.0),
                    Point::new(x0 + w, well.y + 1.0),
                    Point::new(x0 + w, well.bottom() - 1.0),
                    Point::new(x0, well.bottom() - 1.0),
                ];
                mesh.fill(&path, color);
            };
            groove(x - 1.0, 1.25, [0.0, 0.08, 0.2, 0.45], &mut mesh);
            groove(x + 0.25, 1.0, white(0.28), &mut mesh);
        }
        // The glass over it all, catching the sky along the top.
        let cover = well.inset_by(Insets::new(
            well_r * 0.4,
            1.0,
            well_r * 0.4,
            well.height * 0.58 - 1.0,
        ));
        let cover_path = rounded_rect(
            cover,
            [cover.height * 0.5; 4],
            arc_segments(cover.height * 0.5),
        );
        mesh.vertical(
            &cover_path,
            cover.y,
            cover.bottom(),
            &[(0.0, white(0.35)), (1.0, white(0.04))],
        );
        if self.glint && value > 0.03 {
            let head = Point::new(
                fill.x + length.max(fill.height * 0.5) - fill.height * 0.35,
                fill.y + fill.height * 0.3,
            );
            glint_mesh(
                &mut mesh,
                head,
                fill.height * 1.9,
                0.0,
                0.85,
                [0.9, 1.0, 0.95, 1.0],
            );
        }
        mesh.draw(ui);
    }
}

/// A gel meter in a glass well, filled to `value`, 0 to 1.
pub fn meter(ui: &mut Ui, area: Area, value: f32, gel: Gel) {
    Meter::new().gel(gel).show(ui, area, value);
}

/// A row of gel orbs, `lit` of them glowing: the power meter's pips.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pips {
    count: usize,
    gel: Gel,
    gap: f32,
}

impl Pips {
    pub fn new(count: usize) -> Self {
        Self {
            count,
            gel: Gel::LIME,
            gap: 0.3,
        }
    }

    pub fn gel(mut self, gel: Gel) -> Self {
        self.gel = gel;
        self
    }

    /// The space between orbs, as a share of their diameter.
    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = gap.max(0.0);
        self
    }

    /// The orbs' centres and radius, centred in `area`, their glow and
    /// shadow ([`orb_reach`]) inside it.
    pub fn layout(&self, area: &Area) -> (Vec<Point>, f32) {
        self.place(area.rect())
    }

    /// How far beyond an orb `d` across its light reaches, as a share of
    /// `d`: the orb is drawn a little smaller than its slot.
    fn reach() -> f32 {
        orb_reach(ORB * 0.5)
    }

    fn place(&self, rect: Rect) -> (Vec<Point>, f32) {
        let n = self.count.max(1) as f32;
        let reach = 2.0 * Self::reach();
        let d = (rect.height / (1.0 + reach)).min(rect.width / (n + self.gap * (n - 1.0) + reach));
        let span = d * (n + self.gap * (n - 1.0));
        let x0 = rect.x + (rect.width - span) * 0.5 + d * 0.5;
        let cy = rect.y + rect.height * 0.5;
        let centers = (0..self.count)
            .map(|i| Point::new(x0 + i as f32 * d * (1.0 + self.gap), cy))
            .collect();
        (centers, d * 0.5)
    }

    /// Draw them in `area`, `lit` glowing; a fraction lights the next orb
    /// part way, so filling can be animated.
    pub fn show(&self, ui: &mut Ui, area: Area, lit: f32) {
        let lit = if lit.is_finite() { lit } else { 0.0 };
        area.show(ui, |ui, rect| {
            let (centers, radius) = self.place(rect);
            for (i, center) in centers.into_iter().enumerate() {
                orb(
                    ui,
                    center,
                    radius * ORB,
                    self.gel,
                    (lit - i as f32).clamp(0.0, 1.0),
                );
            }
        });
    }
}

/// How big an orb is in its slot.
const ORB: f32 = 0.94;

/// `count` power pips in `area`, `lit` of them glowing in `gel`.
pub fn pips(ui: &mut Ui, area: Area, count: usize, lit: f32, gel: Gel) {
    Pips::new(count).gel(gel).show(ui, area, lit);
}

/// A speedometer: chrome bezel, blue glass face, a sweep of colour, ticks
/// and numbers, a gel needle and the readout.
#[derive(Clone, Debug, PartialEq)]
pub struct Dial<'a> {
    max: f32,
    unit: &'a str,
    major: f32,
    minor: usize,
    start: f32,
    sweep: f32,
    redline: Option<f32>,
    needle: Gel,
    sweep_stops: Vec<Stop>,
}

impl<'a> Dial<'a> {
    /// A dial from 0 to `max`, numbered at a round step near a sixth of it.
    pub fn new(max: f32) -> Self {
        let max = max.max(1e-3);
        Self {
            max,
            unit: "",
            major: nice_step(max / 6.0),
            minor: 4,
            start: 135f32.to_radians(),
            sweep: 270f32.to_radians(),
            redline: None,
            needle: Gel::ORANGE,
            sweep_stops: vec![
                (0.0, rgb(0x2ee6ff)),
                (0.45, rgb(0x5cf07a)),
                (0.75, rgb(0xffe23d)),
                (1.0, rgb(0xff6a1a)),
            ],
        }
    }

    /// The unit written under the readout, "KM/H".
    pub fn unit(mut self, unit: &'a str) -> Self {
        self.unit = unit;
        self
    }

    /// A numbered tick every `step`, and `minor` divisions between.
    pub fn ticks(mut self, step: f32, minor: usize) -> Self {
        self.major = step.max(self.max / 40.0);
        self.minor = minor;
        self
    }

    /// Where the scale starts and how far it turns, in degrees clockwise
    /// from three o'clock: 135 and 270 by default (bottom left round to
    /// bottom right).
    pub fn angles(mut self, start: f32, sweep: f32) -> Self {
        self.start = start.to_radians();
        self.sweep = sweep.to_radians();
        self
    }

    /// A red band from `value` to the top of the scale.
    pub fn redline(mut self, value: f32) -> Self {
        self.redline = Some(value);
        self
    }

    pub fn needle(mut self, gel: Gel) -> Self {
        self.needle = gel;
        self
    }

    /// The colours the sweep climbs through, 0 at the bottom of the scale
    /// to 1 at its top.
    pub fn sweep_colors(mut self, stops: &[Stop]) -> Self {
        self.sweep_stops = stops.to_vec();
        self
    }

    fn angle(&self, fraction: f32) -> f32 {
        self.start + self.sweep * fraction.clamp(0.0, 1.0)
    }

    /// How far the dial's shadow reaches past it, as a share of its radius.
    const SHADOW: f32 = 0.17;

    /// Draw it in the largest circle `area` holds with its shadow,
    /// showing `value`.
    pub fn show(&self, ui: &mut Ui, area: Area, value: f32) {
        area.show(ui, |ui, rect| self.paint(ui, rect, value));
    }

    /// The dial in `rect`, inside the area being drawn.
    fn paint(&self, ui: &mut Ui, rect: Rect, value: f32) {
        let big = rect.width.min(rect.height) * 0.5 / (1.0 + Self::SHADOW);
        if big < 8.0 {
            return;
        }
        // A NaN speed would otherwise put the needle nowhere and print "NaN".
        let value = if value.is_finite() { value } else { 0.0 };
        let c = Point::new(rect.x + rect.width * 0.5, rect.y + rect.height * 0.5);
        let polar = |a: f32, r: f32| Point::new(c.x + a.cos() * r, c.y + a.sin() * r);
        let fraction = (value / self.max).clamp(0.0, 1.0);
        ui.shadow_box(
            moved(square(c, big), 0.0, big * 0.05),
            big,
            big * 0.12,
            with_alpha(SHADOW, 0.5),
        );

        let mut face = Mesh::new();
        // The chrome bezel: a sky-lit band, bright above, dark at the waist,
        // bright again below where it mirrors the ground.
        let bezel = circle(c, big);
        face.vertical(
            &bezel,
            c.y - big,
            c.y + big,
            &[
                (0.0, rgb(0xffffff)),
                (0.42, rgb(0xc2d4e6)),
                (0.5, rgb(0x6f8aa8)),
                (0.62, rgb(0x9fb6cf)),
                (1.0, rgb(0xf2f8ff)),
            ],
        );
        let face_r = big * 0.9;
        face.fill(&circle(c, face_r + 1.0), [0.02, 0.1, 0.25, 0.9]);
        let glass = circle(c, face_r);
        face.vertical(
            &glass,
            c.y - face_r,
            c.y + face_r,
            &[
                (0.0, rgb(0x061f47)),
                (0.55, rgb(0x0b4590)),
                (1.0, rgb(0x1774d1)),
            ],
        );
        let mut glow = Mesh::new();
        glow.radial(
            Point::new(c.x, c.y + face_r * 0.95),
            [face_r * 0.95, face_r * 0.7],
            0.0,
            &eased(with_alpha(LAGOON, 0.75), with_alpha(LAGOON, 0.0), 6),
        );
        face.append(glow.clipped(&glass));
        // The scale's track, the sweep to the value and the redline.
        let band = [big * 0.66, big * 0.76];
        face.arc(c, band, self.start, self.sweep, |_| white(0.1));
        if fraction > 0.0 {
            let stops = &self.sweep_stops;
            face.arc(c, band, self.start, self.sweep * fraction, |f| {
                crate::mesh::sample(stops, f * fraction)
            });
            // A bright edge along the sweep's outside.
            face.arc(
                c,
                [band[1] - big * 0.015, band[1]],
                self.start,
                self.sweep * fraction,
                |_| white(0.5),
            );
        }
        if let Some(red) = self.redline {
            let from = (red / self.max).clamp(0.0, 1.0);
            face.arc(
                c,
                [big * 0.78, big * 0.81],
                self.angle(from),
                self.sweep * (1.0 - from),
                |_| [1.0, 0.18, 0.15, 0.9],
            );
        }
        // Ticks.
        let majors = major_ticks(self.max, self.major);
        let tick = |mesh: &mut Mesh, a: f32, r0: f32, r1: f32, w: f32, color: Color| {
            let (dx, dy) = (-a.sin() * w * 0.5, a.cos() * w * 0.5);
            let (p, q) = (polar(a, r0), polar(a, r1));
            let path = [
                Point::new(p.x + dx, p.y + dy),
                Point::new(q.x + dx, q.y + dy),
                Point::new(q.x - dx, q.y - dy),
                Point::new(p.x - dx, p.y - dy),
            ];
            mesh.fill(&path, color);
        };
        for m in 0..=majors {
            let v = m as f32 * self.major;
            let a = self.angle(v / self.max);
            tick(
                &mut face,
                a,
                big * 0.78,
                big * 0.88,
                (big * 0.025).max(1.5),
                white(0.95),
            );
            if m < majors || v < self.max {
                for k in 1..self.minor.max(1) {
                    let vm = v + self.major * k as f32 / self.minor as f32;
                    if vm > self.max + 1e-3 {
                        break;
                    }
                    let a = self.angle(vm / self.max);
                    tick(
                        &mut face,
                        a,
                        big * 0.8,
                        big * 0.86,
                        (big * 0.012).max(1.0),
                        white(0.6),
                    );
                }
            }
        }
        face.draw(ui);

        // Numbers and readout.
        let text = |ui: &mut Ui, rect: Rect, s: &str, size: f32, weight: u16, color: Color| {
            let style = Style {
                foreground: color,
                font_size: size,
                font_weight: weight,
                text_padding: 0.0,
                text_align: TextAlign::Center,
                overflow: TextOverflow::Clip,
                ..ui.theme.text.clone()
            };
            ui.with_style(style, |ui| ui.label(rect, s));
        };
        let number_size = (big * 0.11).max(8.0);
        for m in 0..=majors {
            let v = m as f32 * self.major;
            let p = polar(self.angle(v / self.max), big * 0.53);
            let r = centred_on(p, [number_size * 2.0, number_size]);
            text(ui, r, &format_number(v), number_size, 600, white(0.88));
        }
        let readout_size = big * 0.3;
        let readout = centred_on(
            Point::new(c.x, c.y + big * 0.2 + readout_size * 0.65),
            [big * 0.6, readout_size * 0.65],
        );
        text(
            ui,
            moved(readout, 1.0, 2.0),
            &format!("{:.0}", value.max(0.0)),
            readout_size,
            800,
            [0.0, 0.05, 0.15, 0.6],
        );
        text(
            ui,
            readout,
            &format!("{:.0}", value.max(0.0)),
            readout_size,
            800,
            [1.0; 4],
        );
        if !self.unit.is_empty() {
            let unit_size = (big * 0.085).max(8.0);
            let r = centred_on(
                Point::new(c.x, readout.bottom() + unit_size * 0.7),
                [big * 0.5, unit_size * 0.8],
            );
            text(
                ui,
                r,
                self.unit,
                unit_size,
                700,
                with_alpha(Gel::AQUA.light, 0.95),
            );
        }

        // The needle, its shadow on the face, and the hub.
        let a = self.angle(fraction);
        let (ux, uy) = (a.cos(), a.sin());
        let at = |along: f32, across: f32| {
            Point::new(
                c.x + ux * along - uy * across,
                c.y + uy * along + ux * across,
            )
        };
        let needle = [
            at(big * 0.84, 0.0),
            at(big * 0.04, big * 0.04),
            at(-big * 0.2, big * 0.022),
            at(-big * 0.2, -big * 0.022),
            at(big * 0.04, -big * 0.04),
        ];
        let mut top = Mesh::new();
        let shadow: Vec<Point> = needle
            .iter()
            .map(|p| Point::new(p.x + big * 0.02, p.y + big * 0.035))
            .collect();
        top.fill(&shadow, [0.0, 0.03, 0.1, 0.4]);
        let n = self.needle;
        top.linear(
            &needle,
            at(-big * 0.2, 0.0),
            at(big * 0.84, 0.0),
            &[
                (0.0, n.deep),
                (0.25, n.base),
                (0.8, mix(n.base, n.light, 0.6)),
                (1.0, n.light),
            ],
        );
        // The lit half of the needle's ridge.
        let ridge = [
            at(big * 0.84, 0.0),
            at(big * 0.04, -big * 0.04),
            at(-big * 0.2, -big * 0.022),
            at(-big * 0.2, 0.0),
        ];
        top.fill(&ridge, white(0.28));
        top.append(orb_mesh(c, big * 0.11, &Gel::GRAPHITE));
        // The sky reflected over the top of the glass.
        let mut gloss = Mesh::new();
        let gc = Point::new(c.x, c.y - face_r * 0.46);
        gloss.vertical(
            &ellipse(gc, [face_r * 0.82, face_r * 0.52], 0.0, 64),
            gc.y - face_r * 0.52,
            gc.y + face_r * 0.52,
            &[(0.0, white(0.42)), (0.6, white(0.12)), (1.0, white(0.0))],
        );
        top.append(gloss.clipped(&circle(c, face_r - 1.0)));
        top.draw(ui);
    }
}

/// A speedometer showing `value` on a scale to `max`, `unit` under it.
pub fn dial(ui: &mut Ui, area: Area, value: f32, max: f32, unit: &str) {
    Dial::new(max).unit(unit).show(ui, area, value);
}

/// The roundest step of 1, 2, 2.5 or 5 times a power of ten near `raw`.
fn nice_step(raw: f32) -> f32 {
    let p = 10f32.powf(raw.max(1e-6).log10().floor());
    let m = raw / p;
    p * if m < 1.5 {
        1.0
    } else if m < 2.25 {
        2.0
    } else if m < 3.5 {
        2.5
    } else if m < 7.5 {
        5.0
    } else {
        10.0
    }
}

/// How many numbered steps of `major` fit in a scale to `max`. The quotient
/// of two decimals is rarely exact in binary (0.3 / 0.05 is 5.9999995 in
/// f32), so a hair under a whole number counts as that number: otherwise the
/// last tick and its number, often the top of the scale, would be lost.
fn major_ticks(max: f32, major: f32) -> usize {
    (max / major + 1e-3).floor().max(0.0) as usize
}

fn format_number(v: f32) -> String {
    if (v - v.round()).abs() < 1e-3 {
        format!("{:.0}", v)
    } else {
        format!("{:.1}", v)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_are_round() {
        assert_eq!(nice_step(33.0), 25.0);
        assert_eq!(nice_step(20.0), 20.0);
        assert_eq!(nice_step(0.9), 1.0);
    }

    #[test]
    fn the_top_of_the_scale_keeps_its_tick() {
        // 0.3 / 0.05 and 0.7 / 0.1 come out a hair under a whole number.
        assert_eq!(major_ticks(0.3, 0.05), 6);
        assert_eq!(major_ticks(0.7, 0.1), 7);
        assert_eq!(major_ticks(120.0, 20.0), 6);
        assert_eq!(major_ticks(130.0, 25.0), 5);
    }

    #[test]
    fn pips_fit_their_rect() {
        let (centers, radius) = Pips::new(5).place(Rect::new(0.0, 0.0, 200.0, 30.0));
        assert_eq!(centers.len(), 5);
        // Their glow too.
        let reach = orb_reach(radius * ORB);
        assert!(centers[0].x - reach >= -1e-3 && centers[4].x + reach <= 200.001);
        assert!(centers[0].y - reach >= -1e-3 && centers[0].y + reach <= 30.001);
    }
}
