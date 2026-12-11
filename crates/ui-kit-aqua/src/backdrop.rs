//! The Frutiger Aero backdrop: deep saturated sky over a glowing lagoon,
//! the sun's bloom, soft ribbons of light sweeping across, and bokeh.
//!
//! Behind menus where the 3D scene is not running (or over it, faded), this
//! is the wallpaper the look was known for. Like the bubbles it is a pure
//! function of time, so it animates without state.

use ui_kit_core::{Point, Rect};
use ui_kit_immediate::{Area, Ui};

use crate::bubbles::{bokeh, glint_mesh};
use crate::color::{rgb, white, DEEP_SEA, HORIZON, LAGOON, SKY, SKY_DEEP};
use crate::mesh::{eased, Mesh, Vertex};

/// The sky and lagoon gradient, sun, light ribbons, bokeh and glints over
/// `area` at `time` seconds. It borrows the area: it's the wallpaper under
/// what's cut from it after.
pub fn aero_backdrop(ui: &mut Ui, area: &Area, time: f32) {
    area.canvas(ui, |ui, rect| paint(ui, rect, time));
}

fn paint(ui: &mut Ui, rect: Rect, time: f32) {
    let (w, h) = (rect.width, rect.height);
    if w <= 0.0 || h <= 0.0 {
        return;
    }
    // A clock that has run back (a replay scrubbed backwards) or is not a
    // number still draws: the bokeh wrap with `rem_euclid`, not `%`, which
    // would push them off the left edge for negative times.
    let time = if time.is_finite() { time } else { 0.0 };
    let mut mesh = Mesh::new();
    let path = [
        Point::new(rect.x, rect.y),
        Point::new(rect.right(), rect.y),
        Point::new(rect.right(), rect.bottom()),
        Point::new(rect.x, rect.bottom()),
    ];
    // Sky down to a hazy horizon, then the lagoon: bright turquoise at
    // the horizon (sand under shallow water, seen at a grazing angle)
    // deepening towards the viewer.
    mesh.vertical(
        &path,
        rect.y,
        rect.bottom(),
        &[
            (0.0, SKY_DEEP),
            (0.32, SKY),
            (0.56, HORIZON),
            (0.585, rgb(0x7fe9f0)),
            (0.7, LAGOON),
            (1.0, DEEP_SEA),
        ],
    );
    // The sun's bloom.
    let sun = Point::new(rect.x + w * 0.78, rect.y + h * 0.16);
    mesh.radial(
        sun,
        [h * 0.55, h * 0.45],
        0.0,
        &eased(white(0.55), white(0.0), 8),
    );
    mesh.radial(sun, [h * 0.07; 2], 0.0, &eased(white(0.95), white(0.0), 5));
    // Ribbons of light sweeping across, Aero's signature.
    for (k, (y, amplitude, thickness, alpha)) in [
        (0.66, 0.06, 0.09, 0.45),
        (0.74, 0.05, 0.05, 0.35),
        (0.86, 0.07, 0.12, 0.25),
    ]
    .into_iter()
    .enumerate()
    {
        ribbon(
            &mut mesh,
            rect,
            rect.y + h * y,
            h * amplitude,
            h * thickness,
            alpha,
            time * 0.25 + k as f32 * 1.7,
        );
    }
    // Bokeh drifting over the water and sky.
    for i in 0..14 {
        let f = i as f32;
        let x = rect.x + (f * 0.618_034 + time * 0.01 * (1.0 + (f % 3.0))).rem_euclid(1.0) * w;
        let y = rect.y + h * (0.1 + ((f * 0.414_213 + 0.2) % 1.0) * 0.85);
        let r = h * (0.02 + 0.03 * ((f * 0.731) % 1.0));
        let a = 0.08 + 0.1 * ((f * 0.37) % 1.0);
        bokeh(&mut mesh, Point::new(x, y), r, white(a));
    }
    // Sun glitter on the water.
    for i in 0..7 {
        let f = i as f32;
        let x = rect.x + w * (0.52 + 0.4 * ((f * 0.618_034) % 1.0));
        let y = rect.y + h * (0.6 + 0.14 * ((f * 0.414_213) % 1.0));
        let twinkle = 0.5 + 0.5 * (time * 2.3 + f * 1.9).sin();
        glint_mesh(
            &mut mesh,
            Point::new(x, y),
            h * 0.05 * (0.6 + 0.4 * twinkle),
            0.0,
            twinkle,
            [0.9, 1.0, 1.0, 1.0],
        );
    }
    // The ribbons run a little past both sides so their thinned ends are
    // never seen; the area's clip keeps that overhang inside it.
    mesh.draw(ui);
}

/// A ribbon of light along a slow wave across `rect`: bright along its top
/// edge, fading below, thinning at both ends.
fn ribbon(
    mesh: &mut Mesh,
    rect: Rect,
    y: f32,
    amplitude: f32,
    thickness: f32,
    alpha: f32,
    phase: f32,
) {
    let steps = 48;
    let mut top = Vec::with_capacity(steps + 1);
    let mut edge = Vec::with_capacity(steps + 1);
    let mut bottom = Vec::with_capacity(steps + 1);
    for i in 0..=steps {
        let u = i as f32 / steps as f32;
        let x = rect.x - rect.width * 0.05 + u * rect.width * 1.1;
        let center = y
            + amplitude * (u * 3.4 + phase).sin()
            + amplitude * 0.5 * (u * 7.1 - phase * 1.3).sin();
        let t = thickness * (0.25 + 0.75 * (u * std::f32::consts::PI).sin());
        let a = alpha * (u * std::f32::consts::PI).sin().max(0.0).powf(0.6);
        let v = |yy: f32, a: f32| -> Vertex { [x, yy, 1.0, 1.0, 1.0, a] };
        top.push(v(center - t * 0.12, 0.0));
        edge.push(v(center, a));
        bottom.push(v(center + t, 0.0));
    }
    mesh.band_vertices(&top, &edge, false);
    mesh.band_vertices(&edge, &bottom, false);
}
