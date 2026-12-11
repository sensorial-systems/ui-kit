//! Node-and-edge graphs: a pipeline flow, a hub-and-spoke network and an
//! editable hierarchy, sharing a pannable, zoomable camera.
use super::button::{Button, ButtonVariant};
use super::card::fill_box;
use super::input::TextInput;
use super::side_scroll::SideScroll;
use super::theme::{on, with_alpha, INFO};
use super::Label;
use crate::icon::Icon;
use super::{in_view, seen_at};
use crate::layout::{HorizontalAlignment, VerticalAlignment};
use crate::vector::{center, fill_triangles, line};
use crate::{Area, Insets, Side, Ui};
use std::collections::HashMap;
use ui_kit_core::graph::{circle_connection, network_layout, NetworkNode};
use ui_kit_core::{Color, Point, Rect, TextAlign};

/// Zoom and pan over a graph, with buttons to zoom and fit and a drag to pan.
#[derive(Clone, Debug, PartialEq)]
pub struct GraphCamera {
    pub zoom: f32,
    pub pan: Point,
    drag: Option<(Point, Point)>,
}

impl Default for GraphCamera {
    fn default() -> Self {
        Self {
            zoom: 1.0,
            pan: Point::default(),
            drag: None,
        }
    }
}

impl GraphCamera {
    /// How wide the zoom buttons are together.
    pub const CONTROLS_WIDTH: f32 = 128.0;

    /// Zoom out, zoom in and fit buttons, right-aligned in `area`.
    pub fn controls(&mut self, ui: &mut Ui, id: &str, mut area: Area) {
        let mut buttons: Vec<Area> = (0..3)
            .map(|_| area.take_at_most(Side::Right, 40.0, 4.0))
            .collect();
        buttons.reverse();
        for (i, button) in buttons.into_iter().enumerate() {
            let control = match i {
                0 => Button::icon_only(Icon::Minus),
                1 => Button::icon_only(Icon::Plus),
                _ => Button::new("Fit").font_size(13.0).padding(2.0),
            };
            if control
                .variant(ButtonVariant::Secondary)
                .show(ui, &format!("{id}-zoom-{i}"), button)
                .clicked
            {
                match i {
                    0 => self.zoom = (self.zoom / 1.2).max(0.35),
                    1 => self.zoom = (self.zoom * 1.2).min(3.0),
                    _ => {
                        self.zoom = 1.0;
                        self.pan = Point::default();
                    }
                }
            }
        }
    }

    /// Follow a drag already under way, before anything is placed, so the
    /// graph moves with the pointer in the same frame.
    fn follow(&mut self, ui: &Ui) {
        match (self.drag, ui.input().pointer, ui.input().down) {
            (Some((start, pan)), Some(pt), true) => {
                self.pan = Point::new(pan.x + pt.x - start.x, pan.y + pt.y - start.y);
            }
            (_, _, false) => self.drag = None,
            _ => {}
        }
    }

    /// Pan by dragging the empty parts of `area`. Call after drawing the
    /// nodes, so they take presses first.
    fn drag(&mut self, ui: &mut Ui, id: &str, area: Rect) {
        let response = ui.interact(&format!("{id}-pan"), area);
        match (response.active, ui.input().pointer) {
            (true, Some(pt)) => {
                let (start, pan) = *self.drag.get_or_insert((pt, self.pan));
                self.pan = Point::new(pan.x + pt.x - start.x, pan.y + pt.y - start.y);
            }
            _ => self.drag = None,
        }
    }

    /// The least a graph is scaled down to fit its area: its smallest text
    /// (11) still 8 across. An area too small for the whole graph at that
    /// shows part of it, the rest a pan away, rather than all of it too
    /// small to read.
    const READABLE: f32 = 8.0 / 11.0;

    /// Where a point of a `width` × `height` layout lands in `area`.
    fn transform(&self, area: Rect, width: f32, height: f32) -> (f32, impl Fn(Point) -> Point) {
        let fit = (area.width / width).min(area.height / height);
        let scale = fit.max(Self::READABLE) * self.zoom;
        // A graph that fits sits in the middle; one bigger than its area
        // starts at its start -- where its flow begins -- and pans to the rest.
        let start = |from: f32, room: f32, length: f32| {
            if length * scale > room {
                from
            } else {
                from + (room - length * scale) * 0.5
            }
        };
        let origin = Point::new(
            start(area.x, area.width, width),
            start(area.y, area.height, height),
        );
        let pan = self.pan;
        (scale, move |pt: Point| {
            Point::new(
                origin.x + pt.x * scale + pan.x,
                origin.y + pt.y * scale + pan.y,
            )
        })
    }
}

/// An arrowhead at `to`, pointing away from `from`.
pub fn arrow(ui: &mut Ui, from: Point, to: Point, color: Color) {
    let (dx, dy) = (to.x - from.x, to.y - from.y);
    let length = dx.hypot(dy);
    if length < 0.001 {
        return;
    }
    let (ux, uy) = (dx / length, dy / length);
    fill_triangles(
        ui,
        &[
            to,
            Point::new(to.x - ux * 8.0 - uy * 4.0, to.y - uy * 8.0 + ux * 4.0),
            Point::new(to.x - ux * 8.0 + uy * 4.0, to.y - uy * 8.0 - ux * 4.0),
        ],
        color,
    );
}

/// A line with dots travelling along it, `time` seconds in.
pub fn animated_line(ui: &mut Ui, a: Point, b: Point, color: Color, time: f32) {
    line(ui, a, b, 1.5, color);
    let length = (b.x - a.x).hypot(b.y - a.y);
    if length < 1.0 {
        return;
    }
    let offset = (time * 28.0).rem_euclid(18.0);
    for i in 0..(length / 18.0).ceil() as usize {
        let f = ((i as f32 * 18.0 + offset) / length).min(1.0);
        fill_box(
            ui,
            Rect::new(
                a.x + (b.x - a.x) * f - 1.5,
                a.y + (b.y - a.y) * f - 1.5,
                3.0,
                3.0,
            ),
            color,
            [0.0; 4],
            1.5,
        );
    }
}

/// An elbow connector: across from `from`, down or up at the midpoint, across to `to`.
pub fn elbow(ui: &mut Ui, from: Point, to: Point, width: f32, color: Color) {
    let mid = (from.x + to.x) * 0.5;
    line(ui, from, Point::new(mid, from.y), width, color);
    line(
        ui,
        Point::new(mid, from.y),
        Point::new(mid, to.y),
        width,
        color,
    );
    line(ui, Point::new(mid, to.y), to, width, color);
}

/// The outline of a [`GraphNode`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum NodeShape {
    #[default]
    Box,
    Circle,
    Pill,
    Diamond,
}

/// A selectable node with a label.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GraphNode {
    shape: NodeShape,
    selected: bool,
}

impl GraphNode {
    pub fn new(shape: NodeShape) -> Self {
        Self {
            shape,
            selected: false,
        }
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// The room the node takes for a label `width` × `height`: a circle
    /// is as tall as the label plus half its height again, and as wide; a
    /// diamond's points reach 16 above and below the label.
    pub fn outline(&self, width: f32, height: f32) -> (f32, f32) {
        match self.shape {
            NodeShape::Circle => (height * 1.55, height * 1.55),
            NodeShape::Diamond => (width, height + 32.0),
            _ => (width, height),
        }
    }

    /// Draw the node filling `area` (see [`GraphNode::outline`]); returns
    /// whether it was clicked.
    pub fn show(&self, ui: &mut Ui, id: &str, area: Area, label: &str) -> bool {
        let variant = if self.selected {
            ButtonVariant::Selected
        } else {
            ButtonVariant::Outline
        };
        match self.shape {
            NodeShape::Diamond => {
                let selected = self.selected;
                area.show(ui, |ui, rect| {
                    let response = ui.interact(id, rect);
                    let p = ui.theme.palette;
                    let c = center(rect);
                    let top = Point::new(c.x, rect.y);
                    let left = Point::new(rect.x, c.y);
                    let bottom = Point::new(c.x, rect.bottom());
                    let right = Point::new(rect.right(), c.y);
                    fill_triangles(
                        ui,
                        &[top, left, bottom, top, bottom, right],
                        if selected { p.accent } else { p.raised },
                    );
                    Label::new()
                        .weight(500)
                        .color(if selected { on(p.accent) } else { p.text })
                        .align(TextAlign::Center)
                        .paint(ui, rect, label);
                    response.clicked
                })
            }
            NodeShape::Circle => {
                let side = area.width().min(area.height());
                let room = area.place_at_most(
                    side,
                    side,
                    HorizontalAlignment::Center,
                    VerticalAlignment::Center,
                );
                Button::new(label)
                    .variant(variant)
                    .circular()
                    .font_size(13.0)
                    .padding(4.0)
                    .show(ui, id, room)
                    .clicked
            }
            NodeShape::Pill => {
                Button::new(label)
                    .variant(variant)
                    .circular()
                    .show(ui, id, area)
                    .clicked
            }
            NodeShape::Box => {
                Button::new(label)
                    .variant(variant)
                    .show(ui, id, area)
                    .clicked
            }
        }
    }
}

/// A step of a [`FlowGraph`], placed at `position` in the layout's units.
#[derive(Clone, Debug, PartialEq)]
pub struct FlowNode {
    pub id: String,
    pub title: String,
    pub description: String,
    pub position: Point,
    pub color: Color,
}

impl FlowNode {
    pub fn new(
        id: impl Into<String>,
        title: impl Into<String>,
        description: impl Into<String>,
        position: Point,
        color: Color,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            description: description.into(),
            position,
            color,
        }
    }
}

/// A connection between two nodes, by index.
#[derive(Clone, Debug, PartialEq)]
pub struct GraphEdge {
    pub from: usize,
    pub to: usize,
    pub color: Color,
    pub animated: bool,
    pub label: String,
}

impl GraphEdge {
    pub fn new(from: usize, to: usize, color: Color) -> Self {
        Self {
            from,
            to,
            color,
            animated: false,
            label: String::new(),
        }
    }

    pub fn animated(mut self) -> Self {
        self.animated = true;
        self
    }

    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }
}

/// Steps joined left to right by elbow connectors.
#[derive(Clone, Debug, PartialEq)]
pub struct FlowGraph<'a> {
    nodes: &'a [FlowNode],
    edges: &'a [GraphEdge],
    size: (f32, f32),
}

impl<'a> FlowGraph<'a> {
    /// `nodes` placed in a layout `width` × `height`, scaled to fit.
    pub fn new(nodes: &'a [FlowNode], edges: &'a [GraphEdge], width: f32, height: f32) -> Self {
        Self {
            nodes,
            edges,
            size: (width, height),
        }
    }

    /// Draw the graph in `area`; `selected` is the id of the selected node.
    pub fn show(
        &self,
        ui: &mut Ui,
        id: &str,
        area: Area,
        camera: &mut GraphCamera,
        selected: &mut String,
        time: f32,
    ) {
        let p = ui.theme.palette;
        camera.follow(ui);
        let (scale, transform) = camera.transform(area.rect(), self.size.0, self.size.1);
        let rects: Vec<Rect> = self
            .nodes
            .iter()
            .map(|node| {
                let c = transform(node.position);
                Rect::new(
                    c.x - 85.0 * scale,
                    c.y - 32.0 * scale,
                    170.0 * scale,
                    64.0 * scale,
                )
            })
            .collect();
        area.canvas(ui, |ui, _| {
            for edge in self.edges {
                let (a, b) = (rects[edge.from], rects[edge.to]);
                let from = Point::new(a.right(), a.y + a.height * 0.5);
                let to = Point::new(b.x, b.y + b.height * 0.5);
                let mid = (from.x + to.x) * 0.5;
                let segments = [
                    (from, Point::new(mid, from.y)),
                    (Point::new(mid, from.y), Point::new(mid, to.y)),
                    (Point::new(mid, to.y), to),
                ];
                for (start, end) in segments {
                    if edge.animated {
                        animated_line(ui, start, end, edge.color, time);
                    } else {
                        line(ui, start, end, 1.5, edge.color);
                    }
                }
                arrow(ui, Point::new(mid, to.y), to, edge.color);
                if !edge.label.is_empty() {
                    Label::muted().size(10.0).weight(500).paint(
                        ui,
                        Rect::new(mid - 20.0, to.y - 22.0, 48.0, 20.0),
                        &edge.label,
                    );
                }
            }
        });
        for (node, rect) in self.nodes.iter().zip(&rects) {
            let chosen = *selected == node.id;
            let room = seen_at(&area, *rect);
            if !in_view(&room) {
                continue;
            }
            let clicked = room.show(ui, |ui, rect| {
                let clicked = ui
                    .interact(&format!("{id}-node-{}", node.id), rect)
                    .clicked;
                let stroke = if chosen { p.accent } else { node.color };
                fill_box(ui, rect, p.surface, stroke, 8.0 * scale);
                let inner = rect.inset_by(Insets::new(10.0 * scale, 8.0 * scale, 10.0 * scale, 0.0));
                let (title, rest) = inner.split_top(24.0 * scale, 2.0 * scale);
                let description = rest.split_top(20.0 * scale, 0.0).0;
                Label::new()
                    .size(13.0 * scale)
                    .weight(600)
                    .paint(ui, title, &node.title);
                Label::muted()
                    .size(11.0 * scale)
                    .paint(ui, description, &node.description);
                fill_box(
                    ui,
                    rect.inset_by(Insets::new(0.0, 10.0 * scale, 7.0 * scale, 0.0))
                        .align(
                            5.0 * scale,
                            5.0 * scale,
                            HorizontalAlignment::Right,
                            VerticalAlignment::Top,
                        ),
                    node.color,
                    [0.0; 4],
                    2.5 * scale,
                );
                clicked
            });
            if clicked {
                *selected = node.id.clone();
            }
        }
        area.canvas(ui, |ui, rect| camera.drag(ui, id, rect));
    }
}

/// A node of a [`NetworkGraph`].
#[derive(Clone, Debug, PartialEq)]
pub struct NetworkGraphNode {
    pub id: String,
    pub label: String,
    pub color: Color,
}

impl NetworkGraphNode {
    pub fn new(id: impl Into<String>, label: impl Into<String>, color: Color) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            color,
        }
    }
}

/// Round nodes around the most connected one, joined by straight links.
#[derive(Clone, Debug, PartialEq)]
pub struct NetworkGraph<'a> {
    nodes: &'a [NetworkGraphNode],
    edges: &'a [GraphEdge],
}

impl<'a> NetworkGraph<'a> {
    pub fn new(nodes: &'a [NetworkGraphNode], edges: &'a [GraphEdge]) -> Self {
        Self { nodes, edges }
    }

    pub fn show(
        &self,
        ui: &mut Ui,
        id: &str,
        area: Area,
        camera: &mut GraphCamera,
        selected: &mut String,
        time: f32,
    ) {
        let p = ui.theme.palette;
        camera.follow(ui);
        let layout = network_layout(
            &self
                .nodes
                .iter()
                .map(|n| NetworkNode {
                    id: n.id.clone(),
                    position: None,
                })
                .collect::<Vec<_>>(),
            &self
                .edges
                .iter()
                .map(|e| (self.nodes[e.from].id.clone(), self.nodes[e.to].id.clone()))
                .collect::<Vec<_>>(),
            Point::new(450.0, 210.0),
            135.0,
        );
        let (scale, transform) = camera.transform(area.rect(), 900.0, 420.0);
        let points: Vec<Point> = self
            .nodes
            .iter()
            .map(|n| transform(layout.positions[&n.id]))
            .collect();
        area.canvas(ui, |ui, _| {
            for edge in self.edges {
                let (a, b) = (points[edge.from], points[edge.to]);
                let from = circle_connection(a, b, 35.0 * scale);
                let to = circle_connection(b, a, 35.0 * scale);
                if edge.animated {
                    animated_line(ui, from, to, edge.color, time);
                    arrow(ui, to, from, edge.color);
                } else {
                    line(ui, from, to, 1.5, edge.color);
                }
                arrow(ui, from, to, edge.color);
                if !edge.label.is_empty() {
                    let middle = Point::new((from.x + to.x) * 0.5, (from.y + to.y) * 0.5);
                    // As wide as its label, and never narrower than 48.
                    let label = Label::new()
                        .size(11.0)
                        .weight(500)
                        .color(edge.color)
                        .align(TextAlign::Center);
                    let width = (label.width(ui, &edge.label).ceil() + 12.0).max(48.0);
                    let tag = Rect::new(middle.x - width * 0.5, middle.y - 10.0, width, 20.0);
                    fill_box(ui, tag, p.surface, [0.0; 4], 4.0);
                    label.paint(ui, tag, &edge.label);
                }
            }
        });
        {
            for (node, point) in self.nodes.iter().zip(&points) {
                let size = 70.0 * scale;
                let rect = Rect::new(point.x - size * 0.5, point.y - size * 0.5, size, size);
                let chosen = *selected == node.id;
                let button = Button::new(&node.label)
                    .variant(if chosen {
                        ButtonVariant::Selected
                    } else {
                        ButtonVariant::Outline
                    })
                    .circular()
                    .font_size(12.0 * scale)
                    .padding(3.0 * scale);
                let mark = ui.mark();
                if button
                    .show(ui, &format!("{id}-node-{}", node.id), seen_at(&area, rect))
                    .clicked
                {
                    *selected = node.id.clone();
                }
                // Its ring in its own colour -- if it was drawn at all: one
                // scrolled out of the view draws nothing, and the last
                // command is then another node's.
                if ui.mark() > mark {
                    if let Some(command) = ui.last_command_mut() {
                        command.style.stroke = node.color;
                    }
                }
            }
        }
        area.canvas(ui, |ui, rect| camera.drag(ui, id, rect));
    }
}

/// A node of a [`HierarchyGraphModel`].
#[derive(Clone, Debug, PartialEq)]
pub struct HierarchyNode {
    pub id: u64,
    pub parent: Option<u64>,
    pub label: String,
}

/// A tree of labelled nodes with one selected, and a draft label for editing it.
#[derive(Clone, Debug, PartialEq)]
pub struct HierarchyGraphModel {
    pub nodes: Vec<HierarchyNode>,
    pub selected: u64,
    pub draft: String,
    next: u64,
    /// How far the tree is scrolled sideways, when it's too wide to show.
    scroll: SideScroll,
}

impl HierarchyGraphModel {
    /// A tree from `(label, parent index)` pairs; the first is the root.
    pub fn new(nodes: &[(&str, Option<usize>)]) -> Self {
        let nodes: Vec<HierarchyNode> = nodes
            .iter()
            .enumerate()
            .map(|(id, (label, parent))| HierarchyNode {
                id: id as u64,
                parent: parent.map(|p| p as u64),
                label: (*label).into(),
            })
            .collect();
        Self {
            draft: nodes.first().map(|n| n.label.clone()).unwrap_or_default(),
            next: nodes.len() as u64,
            nodes,
            selected: 0,
            scroll: SideScroll::default(),
        }
    }

    pub fn select(&mut self, id: u64) {
        if let Some(n) = self.nodes.iter().find(|n| n.id == id) {
            self.selected = id;
            self.draft = n.label.clone();
        }
    }

    /// Add a child under the selected node and select it; returns its id.
    pub fn add(&mut self) -> u64 {
        let id = self.next;
        self.next += 1;
        self.nodes.push(HierarchyNode {
            id,
            parent: Some(self.selected),
            label: "New node".into(),
        });
        self.select(id);
        id
    }

    /// Give the selected node the draft label.
    pub fn rename(&mut self) -> bool {
        let label = self.draft.trim();
        if label.is_empty() {
            return false;
        }
        match self.nodes.iter_mut().find(|n| n.id == self.selected) {
            Some(n) => {
                n.label = label.into();
                true
            }
            None => false,
        }
    }

    /// Delete the selected node and everything under it; the root stays.
    pub fn delete(&mut self) -> bool {
        if self.selected == 0 {
            return false;
        }
        let parent = self
            .nodes
            .iter()
            .find(|n| n.id == self.selected)
            .and_then(|n| n.parent)
            .unwrap_or(0);
        let mut removed = vec![self.selected];
        let mut i = 0;
        while i < removed.len() {
            let current = removed[i];
            removed.extend(
                self.nodes
                    .iter()
                    .filter(|n| n.parent == Some(current))
                    .map(|n| n.id),
            );
            i += 1;
        }
        self.nodes.retain(|n| !removed.contains(&n.id));
        self.select(parent);
        true
    }

    /// Each node's `(id, depth, row)`: parents centred on their children.
    pub fn positions(&self) -> Vec<(u64, usize, f32)> {
        fn walk(
            tree: &HierarchyGraphModel,
            id: u64,
            depth: usize,
            row: &mut f32,
            out: &mut Vec<(u64, usize, f32)>,
        ) -> f32 {
            let children: Vec<_> = tree
                .nodes
                .iter()
                .filter(|n| n.parent == Some(id))
                .map(|n| n.id)
                .collect();
            let y = if children.is_empty() {
                let y = *row;
                *row += 1.0;
                y
            } else {
                let ys: Vec<_> = children
                    .into_iter()
                    .map(|child| walk(tree, child, depth + 1, row, out))
                    .collect();
                (ys[0] + ys[ys.len() - 1]) * 0.5
            };
            out.push((id, depth, y));
            y
        }
        let mut out = Vec::new();
        walk(self, 0, 0, &mut 0.0, &mut out);
        out
    }
}

/// The narrowest a node of a [`HierarchyGraph`] gets, and the gap from
/// one level of the tree to the next.
const NODE_MIN: f32 = 110.0;
const LEVEL_GAP: f32 = 24.0;

/// A tree laid out left to right, with an optional toolbar to rename, add
/// and delete nodes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HierarchyGraph {
    editable: bool,
}

impl HierarchyGraph {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn editable(mut self, editable: bool) -> Self {
        self.editable = editable;
        self
    }

    /// Draw the tree in `area`, the toolbar along its top when editable.
    pub fn show(&self, ui: &mut Ui, id: &str, mut area: Area, model: &mut HierarchyGraphModel) {
        if self.editable {
            let mut tools = area.take_at_most(Side::Top, 34.0, 18.0);
            let delete = tools.take_at_most(Side::Right, 112.0, 12.0);
            let add = tools.take_at_most(Side::Right, 112.0, 12.0);
            let rename = tools.take_at_most(Side::Right, 100.0, 12.0);
            TextInput::new("Node label").show(
                ui,
                &format!("{id}-label"),
                tools,
                &mut model.draft,
            );
            if Button::new("Rename")
                .variant(ButtonVariant::Secondary)
                .disabled(model.draft.trim().is_empty())
                .show(ui, &format!("{id}-rename"), rename)
                .clicked
            {
                model.rename();
            }
            if Button::new("Add child")
                .icon(Icon::Plus)
                .show(ui, &format!("{id}-add"), add)
                .clicked
            {
                model.add();
            }
            if Button::new("Delete")
                .variant(ButtonVariant::Danger)
                .disabled(model.selected == 0)
                .show(ui, &format!("{id}-delete"), delete)
                .clicked
            {
                model.delete();
            }
        }
        let positions = model.positions();
        let depth = positions.iter().map(|(_, d, _)| *d).max().unwrap_or(0);
        let rows = positions.iter().map(|(_, _, y)| *y).fold(0.0, f32::max) + 1.0;
        let levels = (depth + 1) as f32;
        // Each level is a node and the gap to the next. A tree too wide for
        // its nodes to be read scrolls sideways rather than squeeze them.
        let mut view = area.inset(Insets::symmetric(4.0, 0.0));
        let scrolls = view.width() / levels - LEVEL_GAP < NODE_MIN;
        let bar = scrolls.then(|| SideScroll::take_bar(&mut view)).flatten();
        let room = view.rect();
        let content = if scrolls {
            (NODE_MIN + LEVEL_GAP) * levels
        } else {
            room.width
        };
        model.scroll.follow(ui, room, content);
        let tree = model.scroll.content(&view, content);
        let area = tree.rect();
        let node_w = (area.width / levels - LEVEL_GAP).clamp(24.0, 134.0);
        let node_h = (area.height / rows - 8.0).clamp(18.0, 40.0);
        let places: HashMap<u64, Rect> = positions
            .iter()
            .map(|(node, d, row)| {
                let x = *d as f32 * (area.width - node_w) / depth.max(1) as f32;
                let y = (row + 0.5) * area.height / rows - node_h * 0.5;
                // Cut from the tree's room, so a node never leaves it.
                let place = area
                    .split_left(x, 0.0)
                    .1
                    .split_left(node_w, 0.0)
                    .0
                    .split_top(y, 0.0)
                    .1
                    .split_top(node_h, 0.0)
                    .0;
                (*node, place)
            })
            .collect();
        let edge = with_alpha(INFO, 1.0);
        let mut select = None;
        tree.canvas(ui, |ui, _| {
            for node in &model.nodes {
                if let Some(parent) = node.parent {
                    let (a, b) = (places[&parent], places[&node.id]);
                    elbow(
                        ui,
                        Point::new(a.right(), a.y + a.height * 0.5),
                        Point::new(b.x, b.y + b.height * 0.5),
                        1.5,
                        edge,
                    );
                }
            }
        });
        for node in &model.nodes {
            if GraphNode::new(NodeShape::Box)
                .selected(model.selected == node.id)
                .show(
                    ui,
                    &format!("{id}-node-{}", node.id),
                    seen_at(&tree, places[&node.id]),
                    &node.label,
                )
            {
                select = Some(node.id);
            }
        }
        if let Some(bar) = bar {
            model
                .scroll
                .finish(ui, id, &view, bar, content, false);
        }
        if let Some(node) = select {
            model.select(node);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deleting_keeps_ids_and_removes_subtrees() {
        let mut tree = HierarchyGraphModel::new(&[("Root", None), ("A", Some(0)), ("B", Some(1))]);
        tree.select(1);
        tree.draft = "Renamed".into();
        assert!(tree.rename());
        assert_eq!(tree.nodes[1].label, "Renamed");
        assert!(tree.delete());
        assert_eq!(tree.nodes.len(), 1);
        assert_eq!(tree.selected, 0);
        assert!(!tree.delete());
        assert_eq!(tree.add(), 3);
        assert_eq!(tree.positions().len(), tree.nodes.len());
    }
}
