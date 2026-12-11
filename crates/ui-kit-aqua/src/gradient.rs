//! Gradient fills: linear at any angle with any number of stops, in a
//! rounded rect, and elliptical radial ones.

use ui_kit_core::{Point, Rect};
use ui_kit_immediate::Ui;

use crate::mesh::{arc_segments, rounded_rect, Mesh, Stop};

/// The gradient line CSS draws `linear-gradient(<angle>deg, ...)` along in
/// `rect`: through the middle, at `angle` degrees clockwise from "to top"
/// (90 is to the right, 180 down), and just long enough that the corners
/// get the end colours.
pub fn gradient_line(rect: Rect, angle: f32) -> (Point, Point) {
    let a = angle.to_radians();
    let (dx, dy) = (a.sin(), -a.cos());
    let length = (rect.width * dx).abs() + (rect.height * dy).abs();
    let (cx, cy) = (rect.x + rect.width * 0.5, rect.y + rect.height * 0.5);
    (
        Point::new(cx - dx * length * 0.5, cy - dy * length * 0.5),
        Point::new(cx + dx * length * 0.5, cy + dy * length * 0.5),
    )
}

/// The mesh of [`gradient_rect_radii`].
pub fn gradient_mesh(rect: Rect, radii: [f32; 4], angle: f32, stops: &[Stop]) -> Mesh {
    let mut mesh = Mesh::new();
    let largest = radii.iter().fold(0.0f32, |a, &b| a.max(b));
    let path = rounded_rect(
        rect,
        radii,
        arc_segments(largest.min(rect.width.min(rect.height) * 0.5)),
    );
    let (from, to) = gradient_line(rect, angle);
    mesh.linear(&path, from, to, stops);
    mesh
}

/// Fill `rect`, its corners rounded by `radius`, with a linear gradient at
/// `angle` degrees as CSS measures it (180 runs top to bottom, 90 left to
/// right), through `stops` at 0 to 1 along the gradient line.
///
/// ```ignore
/// gradient_rect(ui, rect, 12.0, 180.0, &[(0.0, SKY_DEEP), (0.6, SKY), (1.0, HORIZON)]);
/// ```
pub fn gradient_rect(ui: &mut Ui, rect: Rect, radius: f32, angle: f32, stops: &[Stop]) {
    gradient_rect_radii(ui, rect, [radius; 4], angle, stops);
}

/// [`gradient_rect`] with each corner's own radius: top left, top right,
/// bottom right, bottom left.
pub fn gradient_rect_radii(ui: &mut Ui, rect: Rect, radii: [f32; 4], angle: f32, stops: &[Stop]) {
    if rect.width <= 0.0 || rect.height <= 0.0 {
        return;
    }
    gradient_mesh(rect, radii, angle, stops).draw(ui);
}

/// An elliptical radial gradient: `stops` from `center` (0) out to the
/// ellipse of `radii` (1). Nothing is drawn beyond the ellipse.
pub fn radial_gradient(ui: &mut Ui, center: Point, radii: [f32; 2], stops: &[Stop]) {
    let mut mesh = Mesh::new();
    mesh.radial(center, radii, 0.0, stops);
    mesh.draw(ui);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_gradient_line_follows_css() {
        let rect = Rect::new(0.0, 0.0, 200.0, 100.0);
        let (from, to) = gradient_line(rect, 180.0);
        assert!((from.x - 100.0).abs() < 1e-3 && from.y.abs() < 1e-3);
        assert!((to.x - 100.0).abs() < 1e-3 && (to.y - 100.0).abs() < 1e-3);
        let (from, to) = gradient_line(rect, 90.0);
        assert!(from.x.abs() < 1e-3 && (to.x - 200.0).abs() < 1e-3);
    }
}
