//! Bubbles and glints: the air and light of Frutiger Aero.
//!
//! A soap or air bubble is almost entirely clear: what makes it visible is
//! its rim, where the eye looks along the film and Fresnel reflection rises
//! towards total, a bright window reflected near the top, and a faint
//! crescent of light focused through it on the far side. So a bubble here
//! is a radial gradient nearly transparent at the middle and bright at the
//! rim, a highlight ellipse and a crescent.
//!
//! A glint is a camera's starburst on a point of light: a bright core, a
//! soft halo and thin spikes, the long ones horizontal and vertical.

use ui_kit_core::{Color, Point, Rect};
use ui_kit_immediate::{Area, Ui};

use crate::color::{mix, white, with_alpha};
use crate::mesh::{Mesh, Vertex};

/// Add a bubble of `radius` at `center`, in `tint`, faded by `alpha`, to
/// `mesh`.
pub fn bubble_mesh(mesh: &mut Mesh, center: Point, radius: f32, tint: Color, alpha: f32) {
    if radius <= 0.5 || alpha <= 0.0 {
        return;
    }
    let a = alpha.clamp(0.0, 1.0);
    let rim = mix(tint, [1.0; 4], 0.55);
    let mut body = Mesh::new();
    body.radial(
        center,
        [radius; 2],
        0.0,
        &[
            (0.0, with_alpha(tint, 0.05 * a)),
            (0.6, with_alpha(tint, 0.1 * a)),
            (0.86, with_alpha(tint, 0.3 * a)),
            (0.96, with_alpha(rim, 0.75 * a)),
            (1.0, with_alpha(rim, 0.5 * a)),
        ],
    );
    mesh.append(body);
    // The window reflected near the top left, turned along the curve.
    let highlight = Point::new(center.x - radius * 0.36, center.y - radius * 0.42);
    mesh.radial(
        highlight,
        [radius * 0.36, radius * 0.2],
        -0.7,
        &[
            (0.0, white(0.95 * a)),
            (0.45, white(0.7 * a)),
            (1.0, white(0.0)),
        ],
    );
    // A small second reflection.
    mesh.radial(
        Point::new(center.x - radius * 0.02, center.y - radius * 0.66),
        [radius * 0.08; 2],
        0.0,
        &[(0.0, white(0.7 * a)), (1.0, white(0.0))],
    );
    // The crescent of focused light at the bottom right.
    mesh.arc(center, [radius * 0.66, radius * 0.84], 0.15, 1.35, |f| {
        white(0.42 * a * (f * std::f32::consts::PI).sin().max(0.0).powf(1.5))
    });
}

/// A single bubble: a mark, drawn inside an area.
pub fn bubble(ui: &mut Ui, center: Point, radius: f32, tint: Color) {
    let mut mesh = Mesh::new();
    bubble_mesh(&mut mesh, center, radius, tint, 1.0);
    mesh.draw(ui);
}

/// A field of bubbles rising through a rect, wobbling as they go: the
/// title screen's, or a splash's. Stateless: where each bubble is follows
/// from the time alone, so any frame can be drawn on its own.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bubbles {
    count: usize,
    seed: u32,
    sizes: [f32; 2],
    speed: f32,
    tint: Color,
    alpha: f32,
}

impl Default for Bubbles {
    fn default() -> Self {
        Self {
            count: 24,
            seed: 1,
            sizes: [4.0, 26.0],
            speed: 40.0,
            tint: [0.75, 0.95, 1.0, 1.0],
            alpha: 1.0,
        }
    }
}

/// A hash of `i` and `seed` to 0..1.
fn noise(i: u32, seed: u32, salt: u32) -> f32 {
    let mut x = i.wrapping_mul(0x9e37_79b9)
        ^ seed.wrapping_mul(0x85eb_ca6b)
        ^ salt.wrapping_mul(0xc2b2_ae35);
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^= x >> 16;
    x as f32 / u32::MAX as f32
}

impl Bubbles {
    pub fn new(count: usize) -> Self {
        Self {
            count,
            ..Self::default()
        }
    }

    /// Another arrangement of bubbles.
    pub fn seed(mut self, seed: u32) -> Self {
        self.seed = seed;
        self
    }

    /// The smallest and largest radius.
    pub fn sizes(mut self, smallest: f32, largest: f32) -> Self {
        self.sizes = [smallest, largest.max(smallest)];
        self
    }

    /// How fast a middling bubble rises, pixels per second. Small bubbles
    /// rise slower (drag beats buoyancy as the radius shrinks).
    pub fn speed(mut self, speed: f32) -> Self {
        self.speed = speed;
        self
    }

    pub fn tint(mut self, tint: Color) -> Self {
        self.tint = tint;
        self
    }

    /// The whole field's opacity.
    pub fn alpha(mut self, alpha: f32) -> Self {
        self.alpha = alpha;
        self
    }

    /// Where bubble `i` of the field in `area` is at `time`, and its
    /// radius and opacity.
    pub fn bubble(&self, area: &Area, time: f32, i: usize) -> (Point, f32, f32) {
        self.place(area.rect(), time, i)
    }

    fn place(&self, rect: Rect, time: f32, i: usize) -> (Point, f32, f32) {
        let i = i as u32;
        let size = noise(i, self.seed, 1);
        let radius = self.sizes[0] + (self.sizes[1] - self.sizes[0]) * size * size;
        let speed = self.speed
            * (0.55 + 0.9 * radius / self.sizes[1].max(1.0))
            * (0.8 + 0.4 * noise(i, self.seed, 2));
        let travel = rect.height + 2.0 * radius;
        let y = rect.bottom() + radius
            - (noise(i, self.seed, 3) * travel + time * speed).rem_euclid(travel);
        let phase = noise(i, self.seed, 4) * std::f32::consts::TAU;
        let wobble = radius * 0.6 + 4.0;
        let x = rect.x
            + noise(i, self.seed, 5) * rect.width
            + (time * (1.2 + noise(i, self.seed, 6)) + phase).sin() * wobble;
        // Fade in at the bottom and out at the top, as they enter and burst.
        let rise = ((rect.bottom() - y) / rect.height).clamp(0.0, 1.0);
        let fade = (rise / 0.12).min(1.0) * ((1.0 - rise) / 0.18).min(1.0);
        (Point::new(x, y), radius, fade.clamp(0.0, 1.0) * self.alpha)
    }

    /// Draw the field rising through `area`, held inside it. It borrows
    /// the area: bubbles behind a screen are drawn under what's cut from
    /// it after.
    pub fn show(&self, ui: &mut Ui, area: &Area, time: f32) {
        area.canvas(ui, |ui, rect| {
            let mut mesh = Mesh::new();
            for i in 0..self.count {
                let (center, radius, alpha) = self.place(rect, time, i);
                bubble_mesh(&mut mesh, center, radius, self.tint, alpha);
            }
            mesh.draw(ui);
        });
    }
}

/// `count` bubbles rising through `area` at `time` seconds.
pub fn bubbles(ui: &mut Ui, area: &Area, time: f32, count: usize) {
    Bubbles::new(count).show(ui, area, time);
}

/// Add a glint to `mesh`: a starburst `size` pixels across at `center`,
/// turned by `rotation` radians, at `intensity` 0 to 1.
pub fn glint_mesh(
    mesh: &mut Mesh,
    center: Point,
    size: f32,
    rotation: f32,
    intensity: f32,
    color: Color,
) {
    let k = intensity.clamp(0.0, 1.0);
    if k <= 0.0 || size <= 0.0 {
        return;
    }
    let half = size * 0.5;
    mesh.radial(
        center,
        [half * 0.55; 2],
        0.0,
        &[
            (0.0, with_alpha(color, 0.6 * k)),
            (0.3, with_alpha(color, 0.22 * k)),
            (1.0, with_alpha(color, 0.0)),
        ],
    );
    let v = |p: Point, a: f32| -> Vertex { [p.x, p.y, 1.0, 1.0, 1.0, a] };
    // Spikes: four long, four short on the diagonals; each a thin diamond
    // whose light fades to nothing at the tip.
    for s in 0..8 {
        let long = s % 2 == 0;
        let angle = rotation + s as f32 * std::f32::consts::FRAC_PI_4;
        let length = if long { half } else { half * 0.45 };
        let width = size * if long { 0.035 } else { 0.025 } + 0.6;
        let (dx, dy) = (angle.cos(), angle.sin());
        let tip = Point::new(center.x + dx * length, center.y + dy * length);
        let side = |sign: f32| {
            Point::new(
                center.x - dy * width * sign + dx * width,
                center.y + dx * width * sign + dy * width,
            )
        };
        let base = v(center, k);
        mesh.triangle(base, v(side(1.0), 0.5 * k), v(tip, 0.0));
        mesh.triangle(base, v(tip, 0.0), v(side(-1.0), 0.5 * k));
    }
    mesh.radial(
        center,
        [size * 0.06 + 1.0; 2],
        0.0,
        &[(0.0, white(k)), (0.6, white(0.8 * k)), (1.0, white(0.0))],
    );
}

/// A lens glint: a starburst of light `size` pixels across.
pub fn glint(ui: &mut Ui, center: Point, size: f32, intensity: f32) {
    let mut mesh = Mesh::new();
    glint_mesh(
        &mut mesh,
        center,
        size,
        0.0,
        intensity,
        [0.85, 0.97, 1.0, 1.0],
    );
    mesh.draw(ui);
}

/// A soft round spot of light: out-of-focus sparkle on water (bokeh).
pub fn bokeh(mesh: &mut Mesh, center: Point, radius: f32, color: Color) {
    mesh.radial(
        center,
        [radius; 2],
        0.0,
        &[
            (0.0, color),
            (0.7, with_alpha(color, color[3] * 0.8)),
            (0.9, with_alpha(color, color[3] * 0.45)),
            (1.0, with_alpha(color, 0.0)),
        ],
    );
}
