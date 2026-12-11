//! Ready-made components: the immediate counterparts of the Dioxus ones in
//! `ui-kit`, drawn in the colours of the [`Ui`](crate::Ui)'s theme palette.
//!
//! Stateless components are small builders with a `show` method. Stateful
//! ones keep their state in a value the application owns and passes back
//! every frame. Popups, menus and dialogs draw over the page on their own
//! layers, so they can be shown from anywhere in a frame.
mod button;
mod card;
mod charts;
mod color_picker;
mod containers;
mod curve_editor;
mod dashboard;
mod date_time_picker;
mod editable_text;
mod feedback;
mod form_flow;
mod graph;
mod input;
mod instruments;
mod job_list;
mod label;
mod menu;
mod morph_reel;
mod navigation;
mod pipeline;
pub mod popup;
mod radial_menu;
mod segmented_bar;
mod side_scroll;
mod table;
pub mod theme;
mod timeline;

pub use button::{Button, ButtonVariant};
pub use card::{panel, popup_surface, Card};
pub use charts::{
    arc, AreaChart, Bar, BarChart, BarGroup, ChartOrientation, Gauge, PieChart, PieSlice, SlotLane,
    Sparkline, StackedBarChart, TimeSeries, SERIES,
};
pub use color_picker::{
    hsv, parse_hex, ColorField, ColorFieldState, ColorPicker, ColorPickerMode, PRESETS,
};
pub use containers::{
    card_header, empty_state, section_heading, section_heading_height, stat_row, Bill, BillItem, Browser, BrowserEvent,
    BrowserState, MetricCard, MetricChart, Modal,
};
pub use curve_editor::{
    shown, CurveEditor, CurveEditorResponse, CurveEditorState, CurveView, TrackOption, TRACK_COLORS,
};
pub use dashboard::{
    divider, Breadcrumbs, Delta, LinkList, ListRow, PropertyList, Segmented, Stat, StatGrid,
    StatPart, Surface, TabBar, TabBarState,
};
pub use date_time_picker::{days_in_month, Calendar, DateTimePicker, DateTimePickerState};
pub use editable_text::{EditableText, RichTextMetrics};
pub use feedback::{Badge, Notification, ProgressBar, Spinner, StatusDot, StatusVariant};
pub use form_flow::{
    Answer, Condition, FormFlow, FormFlowEvent, FormFlowState, Question, QuestionKind,
};
pub use graph::{
    animated_line, arrow, elbow, FlowGraph, FlowNode, GraphCamera, GraphEdge, GraphNode,
    HierarchyGraph, HierarchyGraphModel, HierarchyNode, NetworkGraph, NetworkGraphNode, NodeShape,
};
pub use input::{swatch, Checkbox, NumberField, OtpInput, Select, Slider, Switch, TextInput};
pub use instruments::{centered_text, Dial, Indicator, InstrumentPanel, Oscilloscope};
pub use job_list::{Job, JobAction, JobBadge, JobGroup, JobList, JobStatus};
pub use label::Label;
pub use menu::{popup_height, search_matches, Dropdown, Menu, MenuItem, MenuLayout, MenuState};
pub use morph_reel::{fill_mesh, paint_scene, stroke_mesh, MorphReel};
pub use navigation::{Sidebar, SidebarItem};
pub use pipeline::{PipelineBoard, PipelineCard, PipelineColumn, PipelineResponse, PipelineState};
pub use radial_menu::{RadialIcon, RadialItem, RadialMenu, RadialMenuResponse};
pub use segmented_bar::{BarSegment, SegmentedBar};
pub use table::{
    SortDirection, Table, TableCell, TableColumn, TableOptions, TableResponse, TableSort,
};
pub use timeline::{
    Timeline, TimelineMilestone, TimelineProject, TimelineRange, TimelineState, TimelineTask,
};

/// `area` whole, and an empty area of the same frame left after it: what a
/// component keeps to float a popup from once `area` itself is shown.
pub(crate) fn with_handle(mut area: crate::Area) -> (crate::Area, crate::Area) {
    let length = area.height();
    let all = area.take_at_most(crate::Side::Top, length, 0.0);
    (all, area)
}

/// A mark's room at `rect` on the canvas `area` -- a graph's node, a
/// curve's handle -- seen through the canvas: cut from content laid over
/// it (as a view's scrolled content is), so what of it lies past the
/// canvas is cut at the canvas's edge rather than squeezed into it.
pub(crate) fn seen_at(area: &crate::Area, rect: ui_kit_core::Rect) -> crate::Area {
    use crate::{Axis, Side};
    let room = area.rect();
    let (left, top) = (room.x.min(rect.x), room.y.min(rect.y));
    let (right, bottom) = (
        room.right().max(rect.right()),
        room.bottom().max(rect.bottom()),
    );
    let mut over = area
        .scrolled(Axis::Horizontal, right - left, room.x - left)
        .scrolled(Axis::Vertical, bottom - top, room.y - top);
    over.skip(Side::Left, rect.x - left);
    over.skip(Side::Top, rect.y - top);
    let mut column = over.take_at_most(Side::Left, rect.width, 0.0);
    column.take_at_most(Side::Top, rect.height, 0.0)
}

/// Whether any of `area` can be seen: a piece of scrolled content wholly
/// outside its view isn't drawn at all, as nothing of it would show.
pub(crate) fn in_view(area: &crate::Area) -> bool {
    let visible = area.visible();
    visible.width > 0.0 && visible.height > 0.0
}
