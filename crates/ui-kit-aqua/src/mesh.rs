//! Shapes and gradients as triangle meshes coloured per vertex.
//!
//! The stock renderer fills a rounded rect in one colour, or two along a
//! diagonal; everything glossy needs more: a vertical fall-off with a hard
//! step where a highlight ends, an elliptical glow, a rim that is bright on
//! top and dim below. All of it is drawn here as a [`Mesh`] whose vertices
//! carry their colour, which `ui_kit_wgpu::VectorRenderer` interpolates
//! across each triangle and antialiases at the mesh's outline.
//!
//! A gradient interpolated linearly across a triangle is exact only if no
//! stop falls inside the triangle, so the fills here cut a shape along the
//! lines (or rings) where the stops lie and give each piece's vertices the
//! gradient's colour at that point: a multi-stop gradient comes out exact,
//! however coarse the shape's own tessellation.

use ui_kit_core::{Color, Point, Rect};
use ui_kit_immediate::{vector, Insets, Ui};

/// A vertex: `[x, y, r, g, b, a]`.
pub type Vertex = [f32; 6];
/// A gradient stop: where along the gradient, 0 to 1, and the colour there.
pub type Stop = (f32, Color);

/// The colour `stops` give at `t`: the nearest stop's beyond either end,
/// linear in between. `stops` are in increasing order.
pub fn sample(stops: &[Stop], t: f32) -> Color {
    let Some(first) = stops.first() else {
        return [0.0; 4];
    };
    if t <= first.0 {
        return first.1;
    }
    for pair in stops.windows(2) {
        let ((a, ca), (b, cb)) = (pair[0], pair[1]);
        if t <= b {
            let s = if b - a > 1e-6 { (t - a) / (b - a) } else { 1.0 };
            return crate::color::mix(ca, cb, s);
        }
    }
    stops[stops.len() - 1].1
}

/// `steps + 1` stops from `from` to `to` along a smoothstep, for a fall-off
/// that starts and ends gently (a glow, a highlight's edge): a straight
/// two-stop gradient shows a visible crease at each end.
pub fn eased(from: Color, to: Color, steps: usize) -> Vec<Stop> {
    let steps = steps.max(1);
    (0..=steps)
        .map(|i| {
            let t = i as f32 / steps as f32;
            let s = t * t * (3.0 - 2.0 * t);
            (t, crate::color::mix(from, to, s))
        })
        .collect()
}

/// How many segments a quarter circle of `radius` is cut into: enough that
/// the chord never strays a quarter of a pixel from the arc.
pub fn arc_segments(radius: f32) -> usize {
    if radius <= 0.5 {
        return 1;
    }
    // Sagitta r (1 - cos(θ/2)) <= 0.25 px.
    let theta = 2.0 * (1.0 - 0.25 / radius).clamp(-1.0, 1.0).acos();
    ((std::f32::consts::FRAC_PI_2 / theta.max(0.01)).ceil() as usize).clamp(2, 32)
}

/// The outline of `rect` with corners rounded by `radii` (top left, top
/// right, bottom right, bottom left, as CSS lists them), clockwise on the
/// screen from the top left. Every corner has `segments + 1` points, even an
/// unrounded one, so two outlines of the same `segments` pair up point for
/// point (a rim is the band between them).
pub fn rounded_rect(rect: Rect, radii: [f32; 4], segments: usize) -> Vec<Point> {
    let limit = (rect.width.min(rect.height) * 0.5).max(0.0);
    let r = radii.map(|r| r.clamp(0.0, limit));
    let corners = [
        (rect.x + r[0], rect.y + r[0], r[0], std::f32::consts::PI),
        (
            rect.right() - r[1],
            rect.y + r[1],
            r[1],
            1.5 * std::f32::consts::PI,
        ),
        (rect.right() - r[2], rect.bottom() - r[2], r[2], 0.0),
        (
            rect.x + r[3],
            rect.bottom() - r[3],
            r[3],
            0.5 * std::f32::consts::PI,
        ),
    ];
    let segments = segments.max(1);
    let mut points = Vec::with_capacity(4 * (segments + 1));
    for (cx, cy, radius, start) in corners {
        for i in 0..=segments {
            let angle = start + i as f32 / segments as f32 * std::f32::consts::FRAC_PI_2;
            points.push(Point::new(
                cx + angle.cos() * radius,
                cy + angle.sin() * radius,
            ));
        }
    }
    points
}

/// [`rounded_rect`] with the same radius at every corner and as many
/// segments as it needs.
pub fn round_rect(rect: Rect, radius: f32) -> Vec<Point> {
    let radius = radius.min(rect.width.min(rect.height) * 0.5);
    rounded_rect(rect, [radius; 4], arc_segments(radius))
}

/// `rect` shrunk by `by` on every side.
pub fn inset(rect: Rect, by: f32) -> Rect {
    rect.inset(by)
}

/// `rect` moved `dx` across and `dy` down, its size kept: a shadow under
/// a shape, a label pressed in with its button.
pub fn moved(rect: Rect, dx: f32, dy: f32) -> Rect {
    rect.inset_by(Insets::new(dx, dy, -dx, -dy))
}

/// `rect` grown by `by` on every side: a halo round a shape.
pub fn grown(rect: Rect, by: f32) -> Rect {
    rect.inset_by(Insets::all(-by))
}

/// The box `2 * half[0]` wide and `2 * half[1]` tall round `center`: a
/// label set at a point, a round thing's box.
pub fn centred_on(center: Point, half: [f32; 2]) -> Rect {
    Rect::default().inset_by(Insets::new(
        center.x - half[0],
        center.y - half[1],
        -(center.x + half[0]),
        -(center.y + half[1]),
    ))
}

/// The square `2 * radius` across round `center`.
pub fn square(center: Point, radius: f32) -> Rect {
    centred_on(center, [radius; 2])
}

/// The band of `rect` from `top` to `bottom` down the page, reaching
/// `beyond` past its sides.
pub fn band(rect: Rect, top: f32, bottom: f32, beyond: f32) -> Rect {
    rect.inset_by(Insets::new(
        -beyond,
        top - rect.y,
        -beyond,
        rect.bottom() - bottom,
    ))
}

/// An ellipse of `radii` around `center`, turned by `rotation` radians,
/// clockwise on the screen.
pub fn ellipse(center: Point, radii: [f32; 2], rotation: f32, segments: usize) -> Vec<Point> {
    let (s, c) = rotation.sin_cos();
    (0..segments.max(3))
        .map(|i| {
            let angle = i as f32 / segments.max(3) as f32 * std::f32::consts::TAU;
            let (x, y) = (angle.cos() * radii[0], angle.sin() * radii[1]);
            Point::new(center.x + x * c - y * s, center.y + x * s + y * c)
        })
        .collect()
}

/// How many points an ellipse of `radii` needs to look round.
pub fn ellipse_segments(radii: [f32; 2]) -> usize {
    (arc_segments(radii[0].max(radii[1])) * 4).clamp(16, 128)
}

/// A filled circle's outline.
pub fn circle(center: Point, radius: f32) -> Vec<Point> {
    ellipse(center, [radius; 2], 0.0, ellipse_segments([radius; 2]))
}

/// Triangles coloured per vertex, drawn as one vector command.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mesh {
    pub vertices: Vec<Vertex>,
}

fn vertex(p: Point, c: Color) -> Vertex {
    [p.x, p.y, c[0], c[1], c[2], c[3]]
}

fn lerp_vertex(a: &Vertex, b: &Vertex, s: f32) -> Vertex {
    let mut v = [0.0; 6];
    for i in 0..6 {
        v[i] = a[i] + (b[i] - a[i]) * s;
    }
    v
}

/// A corner of a polygon being cut, and the edge of the original shape it
/// lies on, if it was made by a cut.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Corner {
    v: Vertex,
    edge: Option<(Vertex, Vertex)>,
}

impl Corner {
    fn new(v: Vertex) -> Self {
        Self { v, edge: None }
    }
}

/// The original edge the side `p`-`q` of a cut polygon lies along: the one
/// either corner was cut from, or the side itself if both are original
/// corners. Its ends come in one fixed order.
fn original_edge(p: &Corner, q: &Corner) -> (Vertex, Vertex) {
    let ends = |e: (Vertex, Vertex), v: &Vertex| e.0 == *v || e.1 == *v;
    let edge = match (p.edge, q.edge) {
        (Some(e), Some(f)) if e == f => e,
        (Some(e), _) if ends(e, &q.v) => e,
        (_, Some(f)) if ends(f, &p.v) => f,
        _ => (p.v, q.v),
    };
    if (edge.0[0], edge.0[1]) <= (edge.1[0], edge.1[1]) {
        edge
    } else {
        (edge.1, edge.0)
    }
}

/// The part of the convex polygon `polygon` where `side` is not negative,
/// its new corners interpolated (colours too) along the edges it cuts.
///
/// A cut point is always found on the *original* edge it lies on, from that
/// edge's ends in one fixed order, never from a piece of the edge an earlier
/// cut left. So two pieces either side of a cut, or two triangles sharing an
/// edge, get bit-identical points there, however many cuts each went
/// through first: the renderer then sees the edge as shared and does not
/// fringe it, which would draw a faint seam through the middle of a fill.
fn clip(polygon: &[Corner], side: impl Fn(&Vertex) -> f32) -> Vec<Corner> {
    let n = polygon.len();
    let mut out = Vec::with_capacity(n + 2);
    for i in 0..n {
        let (p, q) = (&polygon[i], &polygon[(i + 1) % n]);
        let (fp, fq) = (side(&p.v), side(&q.v));
        if fp >= 0.0 {
            out.push(*p);
        }
        if (fp >= 0.0) != (fq >= 0.0) {
            let (a, b) = original_edge(p, q);
            let (fa, fb) = (side(&a), side(&b));
            let s = if fa != fb {
                (fa / (fa - fb)).clamp(0.0, 1.0)
            } else {
                0.5
            };
            out.push(Corner {
                v: lerp_vertex(&a, &b, s),
                edge: Some((a, b)),
            });
        }
    }
    out
}

fn vertices(corners: &[Corner]) -> Vec<Vertex> {
    corners.iter().map(|c| c.v).collect()
}

/// Twice the signed area of `points`: positive when clockwise on the screen.
fn winding(points: &[Point]) -> f32 {
    let n = points.len();
    (0..n)
        .map(|i| {
            let (a, b) = (points[i], points[(i + 1) % n]);
            a.x * b.y - b.x * a.y
        })
        .sum()
}

impl Mesh {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_empty(&self) -> bool {
        self.vertices.is_empty()
    }

    pub fn triangle(&mut self, a: Vertex, b: Vertex, c: Vertex) {
        self.vertices.extend_from_slice(&[a, b, c]);
    }

    /// A convex polygon, as a fan from its first corner.
    pub fn fan(&mut self, polygon: &[Vertex]) {
        for i in 1..polygon.len().saturating_sub(1) {
            self.triangle(polygon[0], polygon[i], polygon[i + 1]);
        }
    }

    /// The convex outline `path` in one colour.
    pub fn fill(&mut self, path: &[Point], color: Color) {
        let polygon: Vec<Vertex> = path.iter().map(|&p| vertex(p, color)).collect();
        self.fan(&polygon);
    }

    /// The convex outline `path` with a linear gradient: `stops` from `from`
    /// (0) to `to` (1), constant beyond them, as CSS's `linear-gradient`.
    pub fn linear(&mut self, path: &[Point], from: Point, to: Point, stops: &[Stop]) {
        if path.len() < 3 || stops.is_empty() {
            return;
        }
        let d = Point::new(to.x - from.x, to.y - from.y);
        let length2 = (d.x * d.x + d.y * d.y).max(1e-6);
        let t = |x: f32, y: f32| ((x - from.x) * d.x + (y - from.y) * d.y) / length2;
        let (low, high) = path
            .iter()
            .fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), p| {
                let v = t(p.x, p.y);
                (lo.min(v), hi.max(v))
            });
        // Cut along every stop inside the shape.
        let mut cuts: Vec<f32> = stops
            .iter()
            .map(|s| s.0)
            .filter(|&c| c > low + 1e-5 && c < high - 1e-5)
            .collect();
        cuts.sort_by(f32::total_cmp);
        cuts.dedup_by(|a, b| (*a - *b).abs() < 1e-5);
        let polygon: Vec<Corner> = path
            .iter()
            .map(|&p| Corner::new(vertex(p, [0.0; 4])))
            .collect();
        let mut bounds = vec![None];
        bounds.extend(cuts.into_iter().map(Some));
        bounds.push(None);
        for pair in bounds.windows(2) {
            let mut piece = polygon.clone();
            if let Some(lo) = pair[0] {
                piece = clip(&piece, |v| t(v[0], v[1]) - lo);
            }
            if let Some(hi) = pair[1] {
                piece = clip(&piece, |v| -(t(v[0], v[1]) - hi));
            }
            if piece.len() < 3 {
                continue;
            }
            let mut piece = vertices(&piece);
            for v in &mut piece {
                let c = sample(stops, t(v[0], v[1]));
                v[2..].copy_from_slice(&c);
            }
            self.fan(&piece);
        }
    }

    /// A vertical gradient over the convex `path`, `stops` running from
    /// `top` (0) down to `bottom` (1).
    pub fn vertical(&mut self, path: &[Point], top: f32, bottom: f32, stops: &[Stop]) {
        self.linear(path, Point::new(0.0, top), Point::new(0.0, bottom), stops);
    }

    /// An elliptical radial gradient: `stops` from the centre (0) to the
    /// ellipse of `radii` (1), turned by `rotation`. Nothing is drawn beyond
    /// the ellipse, so its last stop is usually transparent.
    pub fn radial(&mut self, center: Point, radii: [f32; 2], rotation: f32, stops: &[Stop]) {
        if stops.is_empty() || radii[0] <= 0.0 || radii[1] <= 0.0 {
            return;
        }
        let segments = ellipse_segments(radii);
        // A ring at every stop, and enough between for the falloff to be
        // smooth where the stops are far apart.
        let mut rings: Vec<f32> = stops
            .iter()
            .map(|s| s.0)
            .filter(|&t| t > 1e-4 && t < 1.0)
            .collect();
        rings.push(1.0);
        rings.sort_by(f32::total_cmp);
        rings.dedup_by(|a, b| (*a - *b).abs() < 1e-4);
        let ring = |t: f32| -> Vec<Vertex> {
            let c = sample(stops, t);
            ellipse(center, [radii[0] * t, radii[1] * t], rotation, segments)
                .into_iter()
                .map(|p| vertex(p, c))
                .collect()
        };
        let middle = vertex(center, sample(stops, 0.0));
        let mut inner = ring(rings[0]);
        for i in 0..segments {
            self.triangle(middle, inner[i], inner[(i + 1) % segments]);
        }
        for &t in &rings[1..] {
            let outer = ring(t);
            self.band_vertices(&inner, &outer, true);
            inner = outer;
        }
    }

    /// The band between two outlines of as many points each, `inner` inside
    /// `outer`, coloured by `color` at each point: a rim, a bevel, a ring.
    pub fn band(&mut self, outer: &[Point], inner: &[Point], color: impl Fn(Point) -> Color) {
        let o: Vec<Vertex> = outer.iter().map(|&p| vertex(p, color(p))).collect();
        let i: Vec<Vertex> = inner.iter().map(|&p| vertex(p, color(p))).collect();
        self.band_vertices(&i, &o, true);
    }

    /// The strip between two rows of vertices, closed into a loop or not.
    pub fn band_vertices(&mut self, a: &[Vertex], b: &[Vertex], closed: bool) {
        let n = a.len().min(b.len());
        if n < 2 {
            return;
        }
        let count = if closed { n } else { n - 1 };
        for k in 0..count {
            let j = (k + 1) % n;
            self.triangle(a[k], b[k], b[j]);
            self.triangle(a[k], b[j], a[j]);
        }
    }

    /// A ring arc around `center` between `radii[0]` and `radii[1]`, from
    /// angle `start` through `sweep` radians (clockwise on the screen from
    /// three o'clock), coloured by `color` at each fraction of the sweep.
    pub fn arc(
        &mut self,
        center: Point,
        radii: [f32; 2],
        start: f32,
        sweep: f32,
        color: impl Fn(f32) -> Color,
    ) {
        let steps = ((sweep.abs() / std::f32::consts::FRAC_PI_2) * arc_segments(radii[1]) as f32)
            .ceil()
            .max(1.0) as usize;
        let row = |r: f32| -> Vec<Vertex> {
            (0..=steps)
                .map(|i| {
                    let f = i as f32 / steps as f32;
                    let a = start + sweep * f;
                    vertex(
                        Point::new(center.x + a.cos() * r, center.y + a.sin() * r),
                        color(f),
                    )
                })
                .collect()
        };
        let (inner, outer) = (row(radii[0]), row(radii[1]));
        self.band_vertices(&inner, &outer, false);
    }

    /// Another mesh, drawn over what is here.
    pub fn append(&mut self, other: Mesh) {
        self.vertices.extend(other.vertices);
    }

    /// This mesh cut to the inside of the convex outline `path`.
    pub fn clipped(&self, path: &[Point]) -> Mesh {
        let sign = if winding(path) >= 0.0 { 1.0 } else { -1.0 };
        let n = path.len();
        let mut out = Mesh::new();
        for triangle in self.vertices.chunks_exact(3) {
            let mut polygon: Vec<Corner> = triangle.iter().map(|&v| Corner::new(v)).collect();
            for k in 0..n {
                let (a, b) = (path[k], path[(k + 1) % n]);
                let (ex, ey) = (b.x - a.x, b.y - a.y);
                if ex.abs() + ey.abs() < 1e-5 {
                    continue;
                }
                polygon = clip(&polygon, |v| sign * (ex * (v[1] - a.y) - ey * (v[0] - a.x)));
                if polygon.len() < 3 {
                    break;
                }
            }
            if polygon.len() >= 3 {
                out.fan(&vertices(&polygon));
            }
        }
        out
    }

    /// Every vertex's opacity scaled by `factor`.
    pub fn faded(mut self, factor: f32) -> Self {
        for v in &mut self.vertices {
            v[5] *= factor;
        }
        self
    }

    /// Draw the mesh, as one vector command.
    ///
    /// `VectorRenderer` refuses a mesh with a single non-finite number or a
    /// partial triangle, and the refusal fails the whole frame's render. A
    /// widget fed a NaN (a speed from a physics step that blew up, a
    /// division by a zero-length rect) must cost at most its own triangles,
    /// never the frame, so any triangle that is not whole and finite is left
    /// out here.
    pub fn draw(&self, ui: &mut Ui) {
        let finite = |t: &[Vertex]| t.iter().all(|v| v.iter().all(|x| x.is_finite()));
        if self.vertices.len().is_multiple_of(3) && self.vertices.chunks_exact(3).all(finite) {
            if !self.vertices.is_empty() {
                vector::fill_colored_triangles(ui, &self.vertices);
            }
            return;
        }
        let kept: Vec<Vertex> = self
            .vertices
            .chunks_exact(3)
            .filter(|t| finite(t))
            .flatten()
            .copied()
            .collect();
        if !kept.is_empty() {
            vector::fill_colored_triangles(ui, &kept);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn color_at(mesh: &Mesh, x: f32, y: f32) -> Option<Color> {
        // Barycentric lookup of the first triangle holding (x, y).
        for t in mesh.vertices.chunks_exact(3) {
            let (a, b, c) = (t[0], t[1], t[2]);
            let det = (b[1] - c[1]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[1] - c[1]);
            if det.abs() < 1e-9 {
                continue;
            }
            let l1 = ((b[1] - c[1]) * (x - c[0]) + (c[0] - b[0]) * (y - c[1])) / det;
            let l2 = ((c[1] - a[1]) * (x - c[0]) + (a[0] - c[0]) * (y - c[1])) / det;
            let l3 = 1.0 - l1 - l2;
            if l1 >= -1e-4 && l2 >= -1e-4 && l3 >= -1e-4 {
                let mut out = [0.0; 4];
                for k in 0..4 {
                    out[k] = a[2 + k] * l1 + b[2 + k] * l2 + c[2 + k] * l3;
                }
                return Some(out);
            }
        }
        None
    }

    /// The midpoints of the edges only one triangle has.
    fn unshared(mesh: &Mesh) -> Vec<(f32, f32)> {
        let mut edges = std::collections::HashMap::new();
        for t in mesh.vertices.chunks_exact(3) {
            for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                let ka = (a[0].to_bits(), a[1].to_bits());
                let kb = (b[0].to_bits(), b[1].to_bits());
                let key = if ka < kb { (ka, kb) } else { (kb, ka) };
                edges.entry(key).or_insert((a, b, 0)).2 += 1;
            }
        }
        edges
            .values()
            .filter(|e| e.2 == 1)
            .map(|(a, b, _)| ((a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5))
            .collect()
    }

    fn on_path(path: &[Point], x: f32, y: f32) -> bool {
        (0..path.len()).any(|i| {
            let (p, q) = (path[i], path[(i + 1) % path.len()]);
            let (dx, dy) = (q.x - p.x, q.y - p.y);
            let s = (((x - p.x) * dx + (y - p.y) * dy) / (dx * dx + dy * dy).max(1e-12))
                .clamp(0.0, 1.0);
            (p.x + dx * s - x).hypot(p.y + dy * s - y) < 1e-3
        })
    }

    #[test]
    fn linear_gradients_are_exact_at_every_stop() {
        let mut mesh = Mesh::new();
        let rect = Rect::new(0.0, 0.0, 100.0, 50.0);
        let stops = [
            (0.0, [1.0, 0.0, 0.0, 1.0]),
            (0.5, [0.0, 1.0, 0.0, 1.0]),
            (0.51, [0.0, 0.0, 1.0, 1.0]),
            (1.0, [1.0, 1.0, 1.0, 1.0]),
        ];
        mesh.vertical(&round_rect(rect, 12.0), 0.0, 50.0, &stops);
        for (y, expected) in [
            (10.0, sample(&stops, 0.2)),
            (24.9, sample(&stops, 0.498)),
            (40.0, sample(&stops, 0.8)),
        ] {
            let got = color_at(&mesh, 50.0, y).unwrap();
            for k in 0..4 {
                assert!(
                    (got[k] - expected[k]).abs() < 1e-3,
                    "{y}: {got:?} vs {expected:?}"
                );
            }
        }
    }

    #[test]
    fn pieces_share_their_cut_points() {
        // Every cut edge must appear twice, so the renderer does not fringe it.
        let mut mesh = Mesh::new();
        let stops = [
            (0.0, [1.0; 4]),
            (0.3, [0.5; 4]),
            (0.7, [0.2; 4]),
            (1.0, [0.0; 4]),
        ];
        mesh.linear(
            &round_rect(Rect::new(3.3, 7.1, 91.7, 33.9), 16.9),
            Point::new(10.0, 7.0),
            Point::new(60.0, 40.0),
            &stops,
        );
        // Only edges along the outline are unshared: none cuts through.
        let outline = round_rect(Rect::new(3.3, 7.1, 91.7, 33.9), 16.9);
        for (x, y) in unshared(&mesh) {
            assert!(
                on_path(&outline, x, y),
                "an unshared edge inside the fill at {x}, {y}"
            );
        }
    }

    #[test]
    fn clipping_keeps_a_mesh_inside_its_outline() {
        let mut mesh = Mesh::new();
        mesh.radial(
            Point::new(50.0, 50.0),
            [80.0, 30.0],
            0.0,
            &[(0.0, [1.0; 4]), (1.0, [1.0, 1.0, 1.0, 0.0])],
        );
        let clipped = mesh.clipped(&circle(Point::new(50.0, 50.0), 40.0));
        assert!(!clipped.is_empty());
        for v in &clipped.vertices {
            assert!((v[0] - 50.0).hypot(v[1] - 50.0) <= 40.01);
        }
        // No seams: what is unshared lies on the circle or the ellipse.
        let clip = circle(Point::new(50.0, 50.0), 40.0);
        let rim = ellipse(
            Point::new(50.0, 50.0),
            [80.0, 30.0],
            0.0,
            ellipse_segments([80.0, 30.0]),
        );
        for (x, y) in unshared(&clipped) {
            assert!(
                on_path(&clip, x, y) || on_path(&rim, x, y),
                "a seam at {x}, {y}"
            );
        }
    }
}
