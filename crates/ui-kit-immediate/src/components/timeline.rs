//! A roadmap: projects, their milestones and tasks as bars across columns of time.
use super::button::{Button, ButtonVariant};
use super::card::fill_box;
use super::feedback::ProgressBar;
use super::Label;
use crate::icon::Icon;
use crate::vector::line;
use super::seen_at;
use crate::{Area, CursorIcon, Insets, Side, Ui};
use ui_kit_core::{Color, Point, Rect};

/// A span of the timeline, as fractions of its full width.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TimelineRange {
    pub start: f32,
    pub length: f32,
}

impl TimelineRange {
    pub fn new(start: f32, length: f32) -> Self {
        Self { start, length }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TimelineTask {
    pub id: String,
    pub title: String,
    pub range: TimelineRange,
    pub color: Color,
}

impl TimelineTask {
    pub fn new(
        id: impl Into<String>,
        title: impl Into<String>,
        range: TimelineRange,
        color: Color,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            range,
            color,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TimelineMilestone {
    pub id: String,
    pub title: String,
    pub range: TimelineRange,
    /// How far along the milestone is, from 0 to 1.
    pub progress: f32,
    pub expanded: bool,
    pub tasks: Vec<TimelineTask>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TimelineProject {
    pub id: String,
    pub title: String,
    pub expanded: bool,
    pub milestones: Vec<TimelineMilestone>,
    /// Tasks not part of any milestone.
    pub tasks: Vec<TimelineTask>,
}

/// Where a task being dragged is: `(project, milestone or None, task)`.
type TaskPath = (usize, Option<usize>, usize);

#[derive(Clone, Copy, Debug, PartialEq)]
struct TaskDrag {
    task: TaskPath,
    resize: bool,
    pointer: f32,
    range: TimelineRange,
}

/// What a [`Timeline`] keeps between frames: a task being moved or resized.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TimelineState {
    drag: Option<TaskDrag>,
}

impl TimelineState {
    pub fn cancel_drag(&mut self) {
        self.drag = None;
    }
}

const HEADER: f32 = 24.0;
const HEADER_GAP: f32 = 10.0;
const ROW: f32 = 32.0;
const ROW_GAP: f32 = 12.0;
const INDENT: f32 = 12.0;
/// How close to a bar's end a press resizes it instead of moving it.
const RESIZE_EDGE: f32 = 10.0;

enum Row {
    Project(usize),
    Milestone(usize, usize),
    Task(TaskPath),
}

/// Projects, milestones and tasks as rows of bars under columns of time.
/// Collapsed rows take no space.
#[derive(Clone, Debug, PartialEq)]
pub struct Timeline<'a> {
    columns: &'a [&'a str],
    names: f32,
    zoom: f32,
}

impl<'a> Timeline<'a> {
    pub fn new(columns: &'a [&'a str]) -> Self {
        Self {
            columns,
            names: 170.0,
            zoom: 1.0,
        }
    }

    /// How wide the column of names is.
    pub fn names_width(mut self, width: f32) -> Self {
        self.names = width;
        self
    }

    /// Stretch the time columns: 1 fits them in the width.
    pub fn zoom(mut self, zoom: f32) -> Self {
        self.zoom = zoom.max(0.1);
        self
    }

    fn rows(projects: &[TimelineProject]) -> Vec<(Row, usize)> {
        let mut rows = Vec::new();
        for (p, project) in projects.iter().enumerate() {
            rows.push((Row::Project(p), 0));
            if !project.expanded {
                continue;
            }
            for (m, milestone) in project.milestones.iter().enumerate() {
                rows.push((Row::Milestone(p, m), 1));
                if milestone.expanded {
                    for t in 0..milestone.tasks.len() {
                        rows.push((Row::Task((p, Some(m), t)), 2));
                    }
                }
            }
            for t in 0..project.tasks.len() {
                rows.push((Row::Task((p, None, t)), 1));
            }
        }
        rows
    }

    /// How tall the timeline is with the rows `projects` has expanded.
    pub fn height(&self, projects: &[TimelineProject]) -> f32 {
        let count = Self::rows(projects).len() as f32;
        HEADER + HEADER_GAP + count * ROW + (count - 1.0).max(0.0) * ROW_GAP
    }

    /// Draw the timeline; returns whether a task was moved or resized.
    pub fn show(
        &self,
        ui: &mut Ui,
        id: &str,
        mut area: Area,
        projects: &mut [TimelineProject],
        state: &mut TimelineState,
    ) -> bool {
        let p = ui.theme.palette;
        let height = self.height(projects);
        let mut board = area.take_at_most(Side::Top, height, 0.0);
        // The names down the left, and the tracks -- the days over them --
        // across the rest.
        let mut names = board.take_at_most(Side::Left, self.names, 0.0);
        names.skip(Side::Top, HEADER + HEADER_GAP);
        let mut tracks = board;
        let whole = tracks.rect();
        let (days_rect, bottom) = (whole.split_top(HEADER, 0.0).0, whole.bottom());
        // Columns fill the tracks with a little room at the end, times the zoom.
        let span = (whole.width - 10.0).max(0.0) * self.zoom;
        let columns = days_rect
            .split_left(span, 0.0)
            .0
            .columns(self.columns.len().max(1), 0.0);
        // A date wider than a day labels every second (or third...) day,
        // given those days' room, rather than run into the next.
        let heading = Label::muted().size(12.0).weight(500);
        let widest = self
            .columns
            .iter()
            .map(|label| heading.width(ui, label))
            .fold(0.0, f32::max);
        let each = columns.first().map_or(1.0, |day| day.width.max(1.0));
        let every = ((widest + 4.0) / each).ceil().max(1.0) as usize;
        // The days' rules down the whole board, under the bars.
        tracks.canvas(ui, |ui, _| {
            for day in &columns {
                if day.x < whole.right() {
                    line(
                        ui,
                        Point::new(day.x + 0.5, day.bottom()),
                        Point::new(day.x + 0.5, bottom),
                        1.0,
                        p.border,
                    );
                }
            }
        });
        let days = tracks.take_at_most(Side::Top, HEADER, HEADER_GAP);
        days.canvas(ui, |ui, _| {
            for (i, (label, day)) in self.columns.iter().zip(&columns).enumerate() {
                if day.x < whole.right() && i % every == 0 {
                    let room = days_rect
                        .split_left(day.x - days_rect.x, 0.0)
                        .1
                        .split_left(each * every as f32, 0.0)
                        .0;
                    heading.ellipsis().paint(ui, room, label);
                }
            }
        });

        let bar = |track: Rect, range: TimelineRange, height: f32| {
            Rect::new(
                track.x + span * range.start,
                track.y,
                span * range.length,
                track.height,
            )
            .center_vertically(height)
        };
        let pointer = ui.input().pointer;
        let down = ui.input().down;
        let mut changed = false;
        for (row, depth) in Self::rows(projects) {
            let name = names.take_at_most(Side::Top, ROW, ROW_GAP);
            let track = tracks.take_at_most(Side::Top, ROW, ROW_GAP);
            let indent = INDENT * depth as f32;
            let name = name
                .inset(Insets::new(indent, 0.0, 0.0, 0.0))
                .take_at_most(Side::Left, 160.0 - indent, 0.0);
            let expander = |expanded: bool| {
                if expanded {
                    Icon::ChevronDown
                } else {
                    Icon::ChevronRight
                }
            };
            match row {
                Row::Project(i) => {
                    let project = &mut projects[i];
                    if Button::new(&project.title)
                        .variant(ButtonVariant::Text)
                        .icon(expander(project.expanded))
                        .align(ui_kit_core::TextAlign::Left)
                        .padding(4.0)
                        .show(ui, &format!("{id}-{}", project.id), name)
                        .clicked
                    {
                        project.expanded = !project.expanded;
                    }
                }
                Row::Milestone(i, m) => {
                    let milestone = &mut projects[i].milestones[m];
                    if Button::new(&milestone.title)
                        .variant(ButtonVariant::Text)
                        .icon(expander(milestone.expanded))
                        .align(ui_kit_core::TextAlign::Left)
                        .padding(4.0)
                        .show(ui, &format!("{id}-{}", milestone.id), name)
                        .clicked
                    {
                        milestone.expanded = !milestone.expanded;
                    }
                    let room = bar(track.rect(), milestone.range, 24.0);
                    ProgressBar::new().show(ui, seen_at(&track, room), milestone.progress);
                }
                Row::Task(path) => {
                    let (i, m, t) = path;
                    let task = match m {
                        Some(m) => &mut projects[i].milestones[m].tasks[t],
                        None => &mut projects[i].tasks[t],
                    };
                    Label::new().size(12.0).show(
                        ui,
                        name.inset(Insets::new(4.0, 0.0, 0.0, 0.0)),
                        &task.title,
                    );
                    let rect = bar(track.rect(), task.range, 22.0);
                    let task_id = format!("{id}-{}", task.id);
                    let response = track.canvas(ui, |ui, _| ui.interact(&task_id, rect));
                    let near_end = pointer.is_some_and(|pt| pt.x > rect.right() - RESIZE_EDGE);
                    if response.hovered || state.drag.is_some_and(|d| d.task == path) {
                        let resizing = state.drag.map_or(near_end, |d| d.resize);
                        ui.set_cursor(if resizing {
                            CursorIcon::ResizeHorizontal
                        } else {
                            CursorIcon::Grab
                        });
                    }
                    if response.active && state.drag.is_none() {
                        if let Some(pt) = pointer {
                            state.drag = Some(TaskDrag {
                                task: path,
                                resize: near_end,
                                pointer: pt.x,
                                range: task.range,
                            });
                        }
                    }
                    if let (Some(drag), Some(pt), true) = (state.drag, pointer, down) {
                        if drag.task == path && span > 0.0 {
                            let delta = (pt.x - drag.pointer) / span;
                            let before = task.range;
                            if drag.resize {
                                task.range.length =
                                    (drag.range.length + delta).clamp(0.05, 1.0 - task.range.start);
                            } else {
                                task.range.start =
                                    (drag.range.start + delta).clamp(0.0, 1.0 - task.range.length);
                            }
                            changed |= task.range != before;
                        }
                    }
                    let color = task.color;
                    let rect = bar(track.rect(), task.range, 22.0);
                    track.canvas(ui, |ui, _| fill_box(ui, rect, color, [0.0; 4], 5.0));
                }
            }
        }
        if !down {
            state.drag = None;
        }
        changed
    }
}
