//! A frame's commands put in an order that draws in fewer steps, for the
//! phones whose drivers take long over each: the same picture, what is of a
//! kind drawn together where nothing between covers it.
use ui_kit_core::{Material, Rect};
use ui_kit_immediate::vector::{COLORED_TRIANGLES, TRIANGLES};
use ui_kit_immediate::DrawCommand;

/// Several vector meshes as one command, which
/// [`VectorRenderer`](crate::VectorRenderer) draws at once. Its parameters
/// are each mesh's [`HEAD`], then its vertices.
pub(crate) const MESHES: &str = "ui-kit.meshes";
/// Whether the mesh is coloured by vertex, how many parameters it has, where
/// it is and its colour.
pub(crate) const HEAD: usize = 8;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Shape,
    Text,
    Mesh,
    /// Anything else: it may read what is under it, so it keeps its place.
    Apart,
}

/// Commands of a kind drawn together, and where they are.
struct Group<'a> {
    kind: Kind,
    commands: Vec<&'a DrawCommand>,
    areas: Vec<Rect>,
    bounds: Rect,
}

fn kind(command: &DrawCommand) -> Kind {
    match &command.style.material {
        Material::Custom { name, .. } if name == TRIANGLES || name == COLORED_TRIANGLES => Kind::Mesh,
        Material::Solid if command.kind == "clear" => Kind::Apart,
        Material::Solid if command.kind == "label" => Kind::Text,
        Material::Solid => Kind::Shape,
        _ => Kind::Apart,
    }
}

fn grown(r: Rect, by: f32) -> Rect {
    Rect::new(r.x - by, r.y - by, r.width + 2.0 * by, r.height + 2.0 * by)
}

fn overlap(a: Rect, b: Rect) -> bool {
    a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height
}

fn union(a: Rect, b: Rect) -> Rect {
    let (x, y) = (a.x.min(b.x), a.y.min(b.y));
    Rect::new(x, y, (a.x + a.width).max(b.x + b.width) - x, (a.y + a.height).max(b.y + b.height) - y)
}

/// The pixels `command` may touch, its smoothed edges and shadow included.
fn area(command: &DrawCommand) -> Rect {
    let blur = if command.kind == "shadow" { command.value.max(0.0) } else { 0.0 };
    let area = grown(command.rect, blur + 1.5);
    command.clip.map_or(area, |clip| area.intersect(grown(clip, 1.0)))
}

/// Whether `command` draws nothing: a plain box all see-through.
fn unseen(command: &DrawCommand) -> bool {
    let style = &command.style;
    matches!(command.kind.as_ref(), "panel" | "shadow")
        && matches!(style.material, Material::Solid)
        && style.fill[3] <= 0.0
        && style.gradient_end.is_none_or(|c| c[3] <= 0.0)
        && (style.stroke_width <= 0.0 || style.stroke[3] <= 0.0)
        && !command.focused
        && command.text.is_empty()
        && command.rich_text.is_none()
}

/// `commands`, in the target's pixels, as the same picture in fewer steps.
pub fn gather(commands: &[DrawCommand]) -> Vec<DrawCommand> {
    let mut groups: Vec<Group> = Vec::new();
    for command in commands {
        let (kind, area) = (kind(command), area(command));
        if area.width <= 0.0 || area.height <= 0.0 || unseen(command) {
            continue;
        }
        // Back to the last group of its kind, past those it does not touch.
        let mut place = None;
        if kind != Kind::Apart {
            for (i, group) in groups.iter().enumerate().rev() {
                if group.kind == kind {
                    place = Some(i);
                    break;
                }
                let touches = || overlap(group.bounds, area) && group.areas.iter().any(|a| overlap(*a, area));
                if group.kind == Kind::Apart || touches() {
                    break;
                }
            }
        }
        match place {
            Some(i) => {
                let group = &mut groups[i];
                group.commands.push(command);
                group.areas.push(area);
                group.bounds = union(group.bounds, area);
            }
            None => groups.push(Group { kind, commands: vec![command], areas: vec![area], bounds: area }),
        }
    }
    let mut gathered = Vec::with_capacity(commands.len());
    for group in &groups {
        if group.kind == Kind::Mesh {
            join(&group.commands, &mut gathered);
        } else {
            gathered.extend(group.commands.iter().map(|c| (*c).clone()));
        }
    }
    gathered
}

/// Where `command` is cut, unless it all shows.
fn cut(command: &DrawCommand) -> Option<Rect> {
    let area = grown(command.rect, 1.5);
    command.clip.filter(|c| {
        area.x < c.x || area.y < c.y || area.x + area.width > c.x + c.width || area.y + area.height > c.y + c.height
    })
}

/// Meshes drawn one after the other, those cut alike as one command.
fn join(meshes: &[&DrawCommand], into: &mut Vec<DrawCommand>) {
    let mut rest = meshes;
    while let Some(first) = rest.first() {
        let clip = cut(first);
        let run = rest.iter().take_while(|c| cut(c) == clip).count();
        let (together, after) = rest.split_at(run);
        rest = after;
        if run == 1 {
            into.push((*first).clone());
            continue;
        }
        let mut parameters = Vec::new();
        let mut rect = first.rect;
        for mesh in together {
            let Material::Custom { name, parameters: vertices } = &mesh.style.material else { continue };
            let [r, g, b, a] = mesh.style.fill;
            let colored = (name == COLORED_TRIANGLES) as u32 as f32;
            parameters.extend([colored, vertices.len() as f32, mesh.rect.x, mesh.rect.y, r, g, b, a]);
            parameters.extend_from_slice(vertices);
            rect = union(rect, mesh.rect);
        }
        let mut joined = (*first).clone();
        (joined.rect, joined.clip) = (rect, clip);
        joined.style.material = Material::Custom { name: MESHES.into(), parameters };
        into.push(joined);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ui_kit_immediate::{vector, Input, Ui};
    use ui_kit_core::Point;

    /// Cards, each a panel, a label and a mesh, apart from each other, are
    /// drawn in three steps; one laid over another is not drawn under it.
    #[test]
    fn what_does_not_overlap_is_drawn_together() {
        let mut ui = Ui::default();
        ui.begin(Input { viewport: Some(Rect::new(0.0, 0.0, 1000.0, 1000.0)), ..Default::default() });
        let card = |ui: &mut Ui, x: f32| {
            let r = Rect::new(x, 10.0, 80.0, 80.0);
            ui.panel(r);
            ui.label(r, "label");
            let at = |dx: f32, dy: f32| Point::new(x + dx, 10.0 + dy);
            vector::fill_triangles(ui, &[at(0.0, 0.0), at(80.0, 0.0), at(0.0, 80.0)], [1.0; 4]);
        };
        for x in [0.0, 100.0, 200.0, 40.0] {
            card(&mut ui, x);
        }
        let commands = ui.end().to_vec();
        let kinds: Vec<Kind> = gather(&commands).iter().map(kind).collect();
        let gathered = gather(&commands);
        // The panels, the labels, the meshes as one; then the last card,
        // which covers the first.
        assert_eq!(gathered.len(), 3 + 3 + 1 + 3, "{}", gathered.len());
        assert!(kinds[..3].iter().all(|k| *k == Kind::Shape) && kinds[3..6].iter().all(|k| *k == Kind::Text));
        assert_eq!(gathered[9].rect.x, 40.0);
        let Material::Custom { name, parameters } = &gathered[6].style.material else { panic!() };
        assert_eq!((name.as_str(), parameters.len()), (MESHES, 3 * (HEAD + 6)));
    }
}
