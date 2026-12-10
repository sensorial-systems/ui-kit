//! Interactive GPU implementation of the existing Dioxus gallery, built from
//! `ui_kit_immediate::components`. The Dioxus example remains an independent
//! DOM/CSS renderer.
#[cfg(test)]
mod tests;
use std::collections::HashMap;
use ui_kit_core::animation::{Animation, Interpolation, Keyframe, Track};
use ui_kit_core::morph::{Reel, REEL_BEATS};
use ui_kit_core::motion::BeatGrid;
use ui_kit_core::{Point, Rect, RichText, Style, TextAlign, TextFormat, TextRun};
use ui_kit_immediate::components::theme::{rgb, DANGER, INFO, SUCCESS, WARNING};
use ui_kit_immediate::components::{
    self as kit, section_heading, section_heading_height, Answer, Badge, BarGroup, Bill, BillItem, Browser, BrowserState,
    Button, ButtonVariant, Card, Checkbox, ColorField, ColorFieldState, ColorPicker,
    CurveEditor, CurveEditorState, DateTimePicker, DateTimePickerState, Dropdown, EditableText,
    FlowGraph, FlowNode, FormFlow, MorphReel,
    FormFlowEvent, FormFlowState, GraphCamera, GraphEdge, GraphNode, HierarchyGraph,
    HierarchyGraphModel, Label, Menu, MenuItem, MenuState, MetricCard, MetricChart, Modal,
    NetworkGraph, NetworkGraphNode, NodeShape, Notification, NumberField, OtpInput, PieChart,
    PieSlice,
    PipelineBoard, PipelineCard, PipelineColumn, PipelineState, ProgressBar, Question,
    QuestionKind, Slider, Sparkline, Spinner, StackedBarChart, StatusVariant, Switch, Table,
    TableCell, TableColumn, TableOptions, TableSort, TextInput, Timeline, TimelineMilestone,
    TimelineProject, TimelineRange, TimelineState, TimelineTask, TrackOption, TRACK_COLORS,
};
use ui_kit_immediate::icon::Icon;
use ui_kit_immediate::vector::line;
use ui_kit_immediate::{
    Area, Axis, Column, DrawCommand, Flex, Flow, Grid, HorizontalAlignment, Input, Insets, Side, Size, Stack, Strip, Ui,
    VerticalAlignment,
};
use ui_kit_sensorial::{Atmosphere, SharedAtmosphere};

/// A muted paragraph down the page, given as much room as it wraps to at
/// the page's width, so it never runs down over what's under it.
fn paragraph(ui: &mut Ui, page: &mut Stack, text: &str) {
    let label = Label::muted();
    let rect = page.row(label.height(ui, text, page.width()));
    label.show(ui, rect, text);
}

/// A form field: its caption beside its control where the row has room for
/// both, above it where it hasn't (`narrow`). Returns the control's room,
/// `height` tall.
fn field(ui: &mut Ui, rows: &mut Stack, narrow: bool, caption: &str, height: f32) -> Rect {
    let label = Label::new().size(13.0).weight(500);
    if narrow {
        label.ellipsis().show(ui, rows.row(18.0), caption);
        rows.row(height)
    } else {
        let (name, control) = rows.row(height).split_left(140.0, 0.0);
        label.show(ui, name.split_top(38.0, 0.0).0, caption);
        control.split_left(360.0, 0.0).0
    }
}

/// Room for two controls `height` tall: side by side, `widths` wide, or
/// where the row hasn't room for them (`narrow`), one under the other.
fn pair(rows: &mut Stack, narrow: bool, height: f32, widths: (f32, f32)) -> (Rect, Rect) {
    if narrow {
        (rows.row(height), rows.row(height))
    } else {
        let mut row = Strip::row(rows.row(height), 24.0);
        (row.leading(widths.0), row.leading(widths.1))
    }
}

/// How many states the morph reel's list jumps to, and how narrow a cell of
/// that list may be: as wide as its longest name.
const REEL_STATES: usize = 12;
const STATE_CELL: f32 = 128.0;

/// Space before each section's title, on top of the page's gap.
const SECTION_SPACE: f32 = 24.0;
/// Space between a group of controls and the next group's subheading.
const GROUP_SPACE: f32 = 14.0;
/// Space between the graph cards, on top of the page's gap.
const GRAPH_SPACE: f32 = 16.0;
pub const SECTIONS: &[&str] = &[
    "Navigation",
    "Browser Containers",
    "1. Buttons",
    "2. Form Controls",
    "3. Feedback & Badges",
    "4. Modals & Dynamic Form Flow Engine",
    "5. Metric & Data Visualization",
    "6. Table Component",
    "7. Planning Components",
    "8. Bill Component",
    "9. Graph Components",
    "10. Curve Editor",
    "11. Morph Reel",
];
pub const LANGUAGES: [&str; 4] = ["Rust", "TypeScript", "Python", "Go"];
const RATIOS: [&str; 5] = ["1:1", "16:9", "9:16", "4:3", "3:4"];
const ROLES: [&str; 3] = ["developer", "designer", "pm"];
const STACKS: [&str; 3] = ["rust", "ts", "python"];

/// A dialog over the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dialog {
    Modal,
    Survey,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SurveyResult {
    pub role: String,
    pub tech_stack: Vec<String>,
    pub feedback: String,
}

pub struct Gallery {
    ui: Ui,
    pub shift: bool,
    pub dark: bool,
    /// Drawn in Sensorial's look, over its living world: the theme
    /// dropdown's third choice.
    pub sensorial: bool,
    /// The world behind the Sensorial look, shared with its renderer.
    pub atmosphere: SharedAtmosphere,
    /// Pixels per point, for the Sensorial look's glass.
    pub scale: f32,
    pub scroll: f32,
    scrollbar_grab: Option<f32>,
    pub content_height: f32,
    viewport: f32,
    pub glass: f32,
    pub username: String,
    pub accepted: bool,
    pub notifications: bool,
    pub language: usize,
    pub otp: String,
    pub slider: f32,
    /// The number typed into the form's number field.
    pub number: f32,
    pub date: String,
    pub date_picker: DateTimePickerState,
    pub color: String,
    pub color_field: ColorFieldState,
    pub inline_color: ColorPicker,
    pub loading: bool,
    pub timeout: Option<f32>,
    pub selectable: bool,
    pub aspect: usize,
    pub interactions: u32,
    pub browser: BrowserState,
    pub dialog: Option<Dialog>,
    pub horizontal_menu: MenuState,
    pub vertical_menu: MenuState,
    pub selected: String,
    pub table: TableOptions,
    pub sort: Option<TableSort>,
    pub pipeline: Vec<PipelineCard>,
    pub pipeline_state: PipelineState,
    timeline_zoom: f32,
    pub timeline: Vec<TimelineProject>,
    timeline_state: TimelineState,
    pub curves: Animation,
    curves_state: CurveEditorState,
    /// The playhead of the curve editor, in the same seconds its tracks are
    /// keyed in.
    pub curve_time: f32,
    curve_options: Vec<TrackOption>,
    pub tree_edit: bool,
    pub tree: HierarchyGraphModel,
    pub rich: EditableText,
    rich_metrics: ui_kit_wgpu::ShapedRichText,
    network_camera: GraphCamera,
    pub flow_camera: GraphCamera,
    network_selected: String,
    flow_selected: String,
    pub survey: FormFlowState,
    survey_questions: Vec<Question>,
    pub survey_result: Option<SurveyResult>,
    pub section_positions: HashMap<String, f32>,
    time: f32,
    /// Whether the pointer was down last frame: a press flashes the
    /// Sensorial world.
    was_down: bool,
    pub reel: Reel,
    /// Where the reel is, in seconds from its first downbeat.
    pub reel_time: f32,
    pub reel_playing: bool,
    pub reel_accent: bool,
    /// The gallery time the reel's playhead was at zero, while it plays.
    reel_anchor: f32,
}

/// How long the curve editor's example animation runs for, and how many
/// frames a second it counts in.
const CURVE_SECONDS: f32 = 6.0;
const CURVE_FPS: f32 = 24.0;

/// The numbers the example offers to animate. An application builds these
/// from whatever it is willing to have keyed; nothing in the editor knows
/// what any of them are.
fn curve_options() -> Vec<TrackOption> {
    vec![
        TrackOption::new("camera.distance", "Camera distance", 3.0)
            .range(0.5, 12.0)
            .unit("m")
            .decimals(2),
        TrackOption::new("camera.fov", "Field of view", 50.0)
            .range(10.0, 120.0)
            .unit(" deg")
            .decimals(1),
        TrackOption::new("light.intensity", "Key light", 1.0)
            .range(0.0, 4.0)
            .unit("x")
            .decimals(2),
        TrackOption::new("grade.exposure", "Exposure", 0.0)
            .range(-3.0, 3.0)
            .unit(" EV")
            .decimals(2),
        TrackOption::new("fog.density", "Fog", 0.1).range(0.0, 1.0).decimals(3),
    ]
}

/// Two curves to open on: a camera pushing in and easing out, and a light
/// that holds and then jumps.
fn shot_curves() -> Animation {
    let mut animation = Animation::new();
    animation.add(
        Track::new("camera.distance", "Camera distance")
            .with_range(0.5, 12.0)
            .with_unit("m")
            .with_color(TRACK_COLORS[0])
            .with_keys([
                Keyframe::new(0.0, 8.0).with_interpolation(Interpolation::Smooth),
                Keyframe::new(2.5, 3.0).with_interpolation(Interpolation::Bezier),
                Keyframe::new(6.0, 2.2),
            ]),
    );
    animation.add(
        Track::new("light.intensity", "Key light")
            .with_range(0.0, 4.0)
            .with_unit("x")
            .with_color(TRACK_COLORS[1])
            .with_keys([
                Keyframe::new(0.0, 0.6).with_interpolation(Interpolation::Hold),
                Keyframe::new(3.0, 2.4).with_interpolation(Interpolation::Linear),
                Keyframe::new(6.0, 1.2),
            ]),
    );
    animation
}

fn rich_text_sample() -> RichText {
    let mut text = RichText::default();
    for (run, bold, italic) in [
        ("Hello ", false, false),
        ("World", true, false),
        ("! This is a ", false, false),
        ("WYSIWYG", false, true),
        (
            " editor.\nDouble-click this text block to edit formatting.",
            false,
            false,
        ),
    ] {
        text.runs.push(TextRun {
            text: run.into(),
            format: TextFormat {
                bold,
                italic,
                ..Default::default()
            },
        });
    }
    text
}

fn survey_questions() -> Vec<Question> {
    let options = |items: &[&str]| items.iter().map(|s| s.to_string()).collect();
    vec![
        Question::new(
            "Welcome to the Dynamic Form Demo",
            "Experience intuitive step-by-step interactive forms with logical conditional branching.",
            QuestionKind::Info,
        ),
        Question::new(
            "What is your primary role?",
            "We customize your onboarding flow according to your background.",
            QuestionKind::Single(options(&[
                "Software Engineer / Developer",
                "UI/UX Designer",
                "Product Manager",
            ])),
        )
        .required(),
        Question::new(
            "Which languages or frameworks do you use daily?",
            "Select all that apply.",
            QuestionKind::Multiple(options(&[
                "Rust & Dioxus",
                "TypeScript & React",
                "Python & AI Stack",
            ])),
        )
        .when(1, 0),
        Question::new(
            "How can we make Sensorial UI Kit better for you?",
            "Tell us about features, components, or improvements you'd like to see.",
            QuestionKind::Text {
                placeholder: "Type your thoughts and suggestions here...".into(),
            },
        ),
    ]
}

fn timeline_projects() -> Vec<TimelineProject> {
    vec![TimelineProject {
        id: "design-system".into(),
        title: "Design system".into(),
        expanded: true,
        milestones: vec![TimelineMilestone {
            id: "foundation".into(),
            title: "Foundation".into(),
            range: TimelineRange::new(0.07, 0.73),
            progress: 0.6,
            expanded: true,
            tasks: vec![
                TimelineTask::new(
                    "tokens",
                    "Semantic tokens",
                    TimelineRange::new(0.07, 0.58),
                    INFO,
                ),
                TimelineTask::new(
                    "alpha",
                    "Publish alpha",
                    TimelineRange::new(0.70, 0.15),
                    SUCCESS,
                ),
            ],
        }],
        tasks: vec![TimelineTask::new(
            "docs",
            "Component docs",
            TimelineRange::new(0.42, 0.38),
            WARNING,
        )],
    }]
}

fn nav_items() -> Vec<MenuItem> {
    vec![
        MenuItem::new("products", "Products").with_children(vec![
            MenuItem::new("platform", "Platform").with_children(vec![
                MenuItem::new("analytics", "Analytics"),
                MenuItem::new("automation", "Automation"),
            ]),
            MenuItem::new("integrations", "Integrations").with_children(vec![
                MenuItem::new("api-keys", "API Keys"),
                MenuItem::new("webhooks", "Webhooks"),
            ]),
        ]),
        MenuItem::new("solutions", "Solutions").with_children(vec![MenuItem::new(
            "enterprise",
            "Enterprise",
        )
        .with_children(vec![MenuItem::new("security", "Security & Compliance")])]),
        MenuItem::new("pricing", "Pricing"),
        MenuItem::new("docs", "Documentation"),
    ]
}

impl Default for Gallery {
    fn default() -> Self {
        let pipeline = [
            "Research customer needs",
            "Prepare implementation brief",
            "Define semantic tokens",
            "Review component docs",
            "Publish alpha release",
        ]
        .iter()
        .enumerate()
        .map(|(i, title)| PipelineCard::new(format!("card-{i}"), *title, i))
        .collect();
        Self {
            ui: Ui::default(),
            shift: false,
            dark: false,
            sensorial: false,
            atmosphere: ui_kit_sensorial::shared(Atmosphere::new(0.55)),
            scale: 1.0,
            scroll: 0.0,
            scrollbar_grab: None,
            content_height: 10000.0,
            viewport: 850.0,
            glass: 1.0,
            username: String::new(),
            accepted: false,
            notifications: true,
            language: 0,
            otp: String::new(),
            slider: 50.0,
            number: 2.5,
            date: "2026-07-16 18:00".into(),
            date_picker: DateTimePickerState::default(),
            color: "#3b82f6".into(),
            color_field: ColorFieldState::default(),
            inline_color: ColorPicker::new("#10b981"),
            loading: false,
            timeout: None,
            selectable: true,
            aspect: 0,
            interactions: 0,
            browser: BrowserState::new(vec![
                "overview.local".into(),
                "components.local".into(),
                "api.local".into(),
            ]),
            dialog: None,
            horizontal_menu: MenuState::default(),
            vertical_menu: MenuState::default(),
            selected: "build".into(),
            table: TableOptions {
                striped: true,
                hoverable: true,
                ..Default::default()
            },
            sort: Some(TableSort {
                column: 1,
                ..Default::default()
            }),
            pipeline,
            pipeline_state: PipelineState::default(),
            timeline_zoom: 1.0,
            timeline: timeline_projects(),
            timeline_state: TimelineState::default(),
            curves: shot_curves(),
            curves_state: CurveEditorState::new(CURVE_SECONDS),
            curve_time: 1.2,
            curve_options: curve_options(),
            tree_edit: false,
            tree: HierarchyGraphModel::new(&[
                ("Core App", None),
                ("UI Layer", Some(0)),
                ("Database", Some(0)),
                ("GraphQL API", Some(0)),
                ("Views & Pages", Some(1)),
                ("Shared Parts", Some(1)),
                ("Web Views", Some(4)),
                ("Mobile Views", Some(4)),
                ("Form Controls", Some(5)),
                ("Navigation", Some(5)),
            ]),
            rich: EditableText::new(rich_text_sample()),
            rich_metrics: Default::default(),
            network_camera: Default::default(),
            flow_camera: Default::default(),
            network_selected: "db".into(),
            flow_selected: "build".into(),
            survey: FormFlowState::default(),
            survey_questions: survey_questions(),
            survey_result: None,
            section_positions: HashMap::new(),
            time: 0.0,
            was_down: false,
            reel: Reel::default(),
            reel_time: 0.0,
            reel_playing: true,
            reel_accent: false,
            reel_anchor: 0.0,
        }
    }
}

/// A subheading and the row of content under it, `height` tall.
fn group(ui: &mut Ui, rows: &mut Stack, title: &str, height: f32) -> Rect {
    subheading(ui, rows, title);
    rows.row(height)
}

/// A subheading down `rows`, as tall as it wraps to (one line at least).
fn subheading(ui: &mut Ui, rows: &mut Stack, title: &str) {
    let label = Label::subheading();
    let rect = rows.row(label.height(ui, title, rows.width()).max(20.0));
    label.show(ui, rect, title);
}

impl Gallery {
    pub fn background(&self) -> wgpu::Color {
        let c = if self.sensorial {
            ui_kit_sensorial::palette().background
        } else {
            kit::theme::palette(self.dark).background
        };
        wgpu::Color {
            r: c[0] as f64,
            g: c[1] as f64,
            b: c[2] as f64,
            a: 1.0,
        }
    }

    /// Measure text with the renderer's fonts, so content-sized controls fit.
    pub fn set_text_measure(
        &mut self,
        measure: impl Fn(&str, &Style) -> f32 + Send + Sync + 'static,
    ) {
        self.ui.set_text_measure(measure);
    }

    pub fn scroll_by(&mut self, delta: f32) {
        if self.dialog.is_none() {
            self.scroll =
                (self.scroll + delta).clamp(0.0, (self.content_height - self.viewport).max(0.0));
        }
    }

    pub fn dismiss(&mut self) {
        if self.dialog.is_none() && self.rich.editing {
            self.rich.cancel();
        }
        self.dialog = None;
        self.horizontal_menu.close();
        self.vertical_menu.close();
        self.cancel_drag();
    }

    pub fn cancel_drag(&mut self) {
        self.pipeline_state.cancel_drag();
        self.timeline_state.cancel_drag();
    }

    pub fn frame(
        &mut self,
        mut input: Input,
        width: f32,
        height: f32,
        time: f32,
    ) -> Vec<DrawCommand> {
        self.viewport = height;
        let dt = (time - self.time).clamp(0.0, 0.1);
        self.time = time;
        if self.timeout.is_some_and(|t| time >= t) {
            self.timeout = None;
        }
        let window = Rect::new(0.0, 0.0, width, height);
        input.viewport = Some(input.viewport.unwrap_or(window));
        let scrollbar = window.split_right(14.0, 0.0).1;
        let mut ui = std::mem::take(&mut self.ui);
        ui.theme = if self.sensorial {
            ui_kit_sensorial::theme()
        } else {
            kit::theme::theme(self.dark)
        };
        ui.begin(input.clone());
        if self.sensorial {
            let mut atmosphere = self.atmosphere.borrow_mut();
            let scrolled = self.scroll;
            let velocity = if dt > 0.0 {
                (scrolled - atmosphere.scroll) / dt
            } else {
                0.0
            };
            atmosphere.advance(dt, [width, height], self.scale, input.pointer);
            atmosphere.scrolled(scrolled, velocity);
            if input.down && !self.was_down {
                atmosphere.flash();
            }
            ui_kit_sensorial::paint_backdrop(&mut ui, window);
        }
        self.was_down = input.down;
        // Capture before content so a drag cannot activate an underlying control.
        if self.content_height > height && self.dialog.is_none() {
            let thumb = (height * height / self.content_height)
                .max(24.0)
                .min(height);
            let travel = (height - thumb).max(1.0);
            let range = (self.content_height - height).max(0.0);
            let offset = self.scroll / range.max(1.0) * travel;
            let response = ui.interact("gallery-scrollbar", scrollbar);
            match (response.active, input.pointer) {
                (true, Some(pt)) => {
                    let grab = *self.scrollbar_grab.get_or_insert_with(|| {
                        if pt.y >= offset && pt.y <= offset + thumb {
                            pt.y - offset
                        } else {
                            thumb * 0.5
                        }
                    });
                    self.scroll = ((pt.y - grab) / travel).clamp(0.0, 1.0) * range;
                }
                _ => self.scrollbar_grab = None,
            }
        } else {
            self.scrollbar_grab = None;
        }
        ui.clip = Some(window);
        // The page is a column at most 960 wide, kept 20 from the window's
        // edges, laid out where it is on screen.
        let column = Rect::new(0.0, 40.0 - self.scroll, width.max(320.0), 0.0)
            .inset_by(Insets::symmetric(20.0, 0.0))
            .center_horizontally(960.0);
        let mut page = Stack::new(column, 16.0);
        self.header(&mut ui, &mut page);
        self.navigation(&mut ui, &mut page);
        self.browser(&mut ui, &mut page);
        self.buttons(&mut ui, &mut page);
        self.forms(&mut ui, &mut page);
        self.feedback(&mut ui, &mut page);
        self.metrics(&mut ui, &mut page);
        self.table(&mut ui, &mut page);
        self.planning(&mut ui, &mut page);
        self.bills(&mut ui, &mut page);
        self.graphs(&mut ui, &mut page);
        self.curve_editor(&mut ui, &mut page);
        self.morph_reel(&mut ui, &mut page);
        self.content_height = 40.0 + page.height() + 80.0;
        if self.content_height > height {
            let thumb = (height * height / self.content_height).max(24.0);
            let offset = self.scroll / (self.content_height - height).max(1.0) * (height - thumb);
            let track = scrollbar.inset_by(Insets::new(5.0, 0.0, 2.0, 0.0));
            let border = ui.theme.palette.border;
            kit::panel(
                &mut ui,
                track.split_top(offset, 0.0).1.split_top(thumb, 0.0).0,
                border,
                [0.0; 4],
                4.0,
            );
        }
        self.dialog(&mut ui, window);
        let mut commands = ui.end().to_vec();
        if self.sensorial {
            commands = ui_kit_sensorial::lower(commands, &ui.theme.palette);
        }
        self.ui = ui;
        commands
    }

    fn section(&mut self, ui: &mut Ui, page: &mut Stack, title: &str) {
        page.space(SECTION_SPACE);
        let row = page.row(section_heading_height(ui, title, page.width()));
        self.section_positions
            .insert(title.into(), row.y + self.scroll);
        section_heading(ui, row, title);
    }

    fn card(&self, ui: &mut Ui, rect: Rect) {
        Card::new().glass(self.glass).show(ui, rect);
    }

    fn header(&mut self, ui: &mut Ui, page: &mut Stack) {
        // A wide page puts the theme controls beside the title, a narrow one under it.
        let wide = page.width() >= 920.0;
        // The title and the line under it, as tall as they wrap to.
        const TITLE: &str = "Dioxus Component Gallery";
        const INTRO: &str = "A premium collection of reusable and highly customizable components.";
        let (title, intro_label) = (Label::heading(28.0).weight(700), Label::muted());
        let width = if wide { page.width() - 460.0 } else { page.width() }.min(480.0);
        let title_height = title.height(ui, TITLE, width).max(34.0);
        let line_height = intro_label.height(ui, INTRO, width).max(22.0);
        let words = (title_height + 8.0 + line_height).max(84.0);
        // Too narrow for the two controls side by side, at 180 each, they
        // go one under the other.
        let stacked = !wide && page.width() < 2.0 * 180.0 + 20.0;
        let header = page.row(if wide {
            words
        } else if stacked {
            words + 84.0 + 16.0 + 84.0
        } else {
            words + 84.0
        });
        let (intro, controls) = if wide {
            header.split_right(460.0, 0.0)
        } else {
            header.split_top(words, 0.0)
        };
        let mut intro = Strip::column(intro.split_left(480.0, 0.0).0, 8.0);
        title.show(ui, intro.leading(title_height), TITLE);
        intro_label.show(ui, intro.leading(line_height), INTRO);
        let [theme, glass] = if stacked {
            let (theme, glass) = controls.split_top(84.0, 16.0);
            [theme, glass]
        } else {
            let each = ((controls.width - 20.0) / 2.0).min(220.0);
            Flex::row(20.0).split(controls, [Size::Fixed(each); 2])
        };
        let mut theme = Strip::column(theme, 6.0);
        Label::new()
            .size(13.0)
            .weight(500)
            .show(ui, theme.leading(20.0), "Select Theme");
        let mut choice = if self.sensorial {
            2
        } else {
            usize::from(self.dark)
        };
        if Dropdown::new(&["White", "Black", "Sensorial"])
            .show(ui, "theme", theme.leading(38.0), &mut choice)
            .changed
        {
            self.dark = choice >= 1;
            self.sensorial = choice == 2;
        }
        let (caption, slider) = glass.split_top(32.0, 0.0);
        let [caption, value] = Flex::row(4.0).split(
            caption.split_bottom(20.0, 0.0).1,
            [Size::FILL, Size::Fixed(56.0)],
        );
        Label::new()
            .size(13.0)
            .weight(500)
            .show(ui, caption, "Glass Strength");
        Label::muted()
            .size(13.0)
            .weight(600)
            .align(TextAlign::Right)
            .show(ui, value, &format!("{}%", (self.glass * 100.0) as i32));
        Slider::new(0.0, 2.0).step(0.05).show(
            ui,
            "glass",
            slider.split_top(38.0, 0.0).0,
            &mut self.glass,
        );
        let border = ui.theme.palette.border;
        line(
            ui,
            Point::new(header.x, header.bottom()),
            Point::new(header.right(), header.bottom()),
            1.0,
            border,
        );
    }

    fn navigation(&mut self, ui: &mut Ui, page: &mut Stack) {
        self.section(ui, page, "Navigation");
        let items = nav_items();
        let widths = [112.0, 116.0, 76.0, 120.0];
        let menu = Menu::horizontal(&items).widths(&widths);
        // Narrower than its items, the bar scrolls sideways, and is taller
        // by its scrollbar.
        let inner = page.width() - 40.0;
        let bar_height = menu.height(ui, inner);
        let card = page.row(332.0 + bar_height - 38.0);
        self.card(ui, card);
        let mut rows = Stack::new(card.inset(20.0), 12.0);
        subheading(ui, &mut rows, "Horizontal Menu");
        let bar = rows
            .row(bar_height)
            .split_left(menu.extent(ui).min(inner), 0.0)
            .0;
        if let Some(id) = menu.show(ui, "nav", bar, &mut self.horizontal_menu) {
            self.selected = id;
        }
        rows.space(6.0);
        subheading(ui, &mut rows, "Vertical Menu");
        let menu = Menu::vertical(&items);
        let list = rows.row(menu.extent(ui)).split_left(240.0, 0.0).0;
        if let Some(id) = menu.show(ui, "vertical", list, &mut self.vertical_menu) {
            self.selected = id;
        }
    }

    fn browser(&mut self, ui: &mut Ui, page: &mut Stack) {
        self.section(ui, page, "Browser Containers");
        paragraph(ui, page, "Presentation-only browser chrome and controlled tabs. The caller supplies addresses, panels, state, and behavior.");
        let card = page.row(430.0);
        self.card(ui, card);
        let (heading, browser) = card
            .inset_by(Insets::new(20.0, 16.0, 20.0, 26.0))
            .split_top(30.0, 14.0);
        // The badge keeps its width; the heading has what's left beside it.
        let (title, badge) = heading.split_right(135.0, 12.0);
        Label::heading(18.0).ellipsis().show(
            ui,
            title.split_left(400.0, 0.0).0,
            "Browser + TabbedContainer",
        );
        Badge::new(StatusVariant::Info).show(
            ui,
            badge.align(
                135.0,
                26.0,
                HorizontalAlignment::Right,
                VerticalAlignment::Bottom,
            ),
            &format!("{} interactions", self.interactions),
        );
        let (events, content) = Browser.show(ui, "browser", browser, &mut self.browser);
        self.interactions += events.len() as u32;
        let mut text = Strip::column(content.inset_by(Insets::new(16.0, 74.0, 16.0, 0.0)), 10.0);
        let current = match self.browser.current() {
            "" => "Open a page",
            page => page,
        };
        Label::heading(32.0)
            .weight(700)
            .align(TextAlign::Center)
            .ellipsis()
            .show(ui, text.leading(44.0), current);
        let hint = if self.browser.address.is_empty() {
            "Type an address above and press Enter."
        } else {
            "The application can load this address into any renderer it owns."
        };
        let label = Label::muted().align(TextAlign::Center);
        let height = label.height(ui, hint, text.rest().width).max(48.0);
        label.show(ui, text.leading(height), hint);
    }

    fn buttons(&mut self, ui: &mut Ui, page: &mut Stack) {
        self.section(ui, page, "1. Buttons");
        // Each group's buttons run on to another line where one hasn't room
        // for them, and the card grows by those lines.
        let width = page.width() - 40.0;
        let variants = Flow::new(&[98.0, 116.0, 94.0, 126.0], 38.0, 12.0);
        let sizes = Flow::new(&[110.0; 3], 46.0, 12.0);
        let states = Flow::new(&[106.0, 108.0, 144.0, 78.0, 186.0], 38.0, 12.0);
        let circles = Flow::new(&[46.0; 9], 46.0, 12.0);
        let tags = Flow::new(&[130.0, 136.0, 130.0, 100.0], 38.0, 12.0);
        let aspect = Flow::new(&[150.0, 238.0, 150.0], 38.0, 16.0);
        let flows = [variants, sizes, states, circles, tags, aspect];
        let extra: f32 = flows
            .iter()
            .zip([38.0, 46.0, 38.0, 46.0, 38.0, 38.0])
            .map(|(flow, line)| flow.height(width) - line)
            .sum();
        let card = page.row(572.0 + extra);
        self.card(ui, card);
        let mut rows = Stack::new(card.inset(20.0), 10.0);
        let mut row = variants
            .place(group(ui, &mut rows, "Variants", variants.height(width)))
            .into_iter();
        for (i, (label, _, variant)) in [
            ("Primary", 98.0, ButtonVariant::Primary),
            ("Secondary", 116.0, ButtonVariant::Secondary),
            ("Outline", 94.0, ButtonVariant::Outline),
            ("Text Button", 126.0, ButtonVariant::Text),
        ]
        .into_iter()
        .enumerate()
        {
            let room = row.next().unwrap_or_default();
            Button::new(label)
                .variant(variant)
                .show(ui, &format!("variant-{i}"), room);
        }
        rows.space(GROUP_SPACE);
        let mut row = sizes
            .place(group(ui, &mut rows, "Sizes", sizes.height(width)))
            .into_iter();
        for (i, (label, h, w, size)) in [
            ("Small", 30.0, 76.0, 13.0),
            ("Medium", 38.0, 102.0, 14.0),
            ("Large", 46.0, 110.0, 16.0),
        ]
        .into_iter()
        .enumerate()
        {
            let rect = row.next().unwrap_or_default().align(
                w,
                h,
                HorizontalAlignment::Left,
                VerticalAlignment::Center,
            );
            Button::new(label)
                .font_size(size)
                .show(ui, &format!("size-{i}"), rect);
        }
        rows.space(GROUP_SPACE);
        let mut row = states
            .place(group(ui, &mut rows, "States", states.height(width)))
            .into_iter();
        let mut next = || row.next().unwrap_or_default();
        Button::new("Disabled")
            .disabled(true)
            .show(ui, "disabled", next());
        Button::new("Loading")
            .icon(Icon::Loader)
            .disabled(true)
            .show(ui, "loading", next());
        let loading = if self.loading {
            Button::new("Loading").icon(Icon::Loader)
        } else {
            Button::new("Click to Load")
        };
        if loading
            .disabled(self.loading)
            .show(ui, "start-loading", next())
            .clicked
        {
            self.loading = true;
        }
        // Reset only shows while loading, but keeps its place either way.
        let reset = next();
        if self.loading
            && Button::new("Reset")
                .variant(ButtonVariant::Text)
                .show(ui, "reset-loading", reset)
                .clicked
        {
            self.loading = false;
        }
        let timeout_room = next();
        let timeout = if self.timeout.is_some() {
            Button::new("Loading").icon(Icon::Loader)
        } else {
            Button::new("Load (3s Timeout)")
        };
        if timeout
            .disabled(self.timeout.is_some())
            .show(ui, "timeout", timeout_room)
            .clicked
        {
            self.timeout = Some(self.time + 3.0);
        }
        rows.space(GROUP_SPACE);
        let mut row = circles
            .place(group(ui, &mut rows, "Circular Buttons", circles.height(width)))
            .into_iter();
        for (i, (content, size, variant, disabled)) in [
            (Err("S"), 30.0, ButtonVariant::Primary, false),
            (Err("M"), 38.0, ButtonVariant::Primary, false),
            (Err("L"), 46.0, ButtonVariant::Primary, false),
            (Ok(Icon::Plus), 38.0, ButtonVariant::Secondary, false),
            (Ok(Icon::Check), 38.0, ButtonVariant::Outline, false),
            (Ok(Icon::ChevronRight), 38.0, ButtonVariant::Text, false),
            (Err("D"), 38.0, ButtonVariant::Primary, true),
            (Ok(Icon::Loader), 38.0, ButtonVariant::Primary, true),
            (Ok(Icon::Close), 38.0, ButtonVariant::Danger, false),
        ]
        .into_iter()
        .enumerate()
        {
            let rect = row.next().unwrap_or_default().align(
                size,
                size,
                HorizontalAlignment::Left,
                VerticalAlignment::Center,
            );
            let button = match content {
                Ok(icon) => Button::icon_only(icon),
                Err(label) => Button::new(label),
            };
            button
                .variant(variant)
                .circular()
                .padding(0.0)
                .disabled(disabled)
                .show(ui, &format!("circle-{i}"), rect);
        }
        rows.space(GROUP_SPACE);
        let mut row = tags
            .place(group(
                ui,
                &mut rows,
                "Selectable Buttons (Tags / Filters)",
                tags.height(width),
            ))
            .into_iter();
        let mut next = || row.next().unwrap_or_default();
        let tag = |selected: bool, label: &'static str| {
            let button = Button::new(label);
            if selected {
                button.icon(Icon::Check).variant(ButtonVariant::Selected)
            } else {
                button.variant(ButtonVariant::Secondary)
            }
        };
        if tag(self.selectable, "Selectable")
            .show(ui, "selectable", next())
            .clicked
        {
            self.selectable = !self.selectable;
        }
        tag(false, "Not selected").show(ui, "not-selected", next());
        tag(true, "Selected").show(ui, "selected", next());
        tag(false, "Disabled")
            .disabled(true)
            .show(ui, "tag-disabled", next());
        rows.space(GROUP_SPACE);
        let mut row = aspect
            .place(group(ui, &mut rows, "Aspect Ratio Selector", aspect.height(width)))
            .into_iter();
        let mut next = || row.next().unwrap_or_default();
        Dropdown::new(&RATIOS).show(ui, "aspect", next(), &mut self.aspect);
        Label::muted().size(13.0).show(
            ui,
            next(),
            &format!("{} aspect ratio", RATIOS[self.aspect]),
        );
        let mut disabled = 2;
        Dropdown::new(&RATIOS).disabled(true).show(
            ui,
            "aspect-disabled",
            next(),
            &mut disabled,
        );
    }

    fn forms(&mut self, ui: &mut Ui, page: &mut Stack) {
        self.section(ui, page, "2. Form Controls");
        // Under 500 wide, a caption goes above its control rather than
        // beside it, and paired controls one under the other.
        let inner = page.width() - 40.0;
        let narrow = inner < 500.0;
        const HINT: &str = "Must be at least 3 characters long.";
        let hint_label = Label::muted().size(12.0);
        let hint_height = hint_label
            .height(ui, HINT, if narrow { inner } else { 360.0 })
            .max(22.0);
        let stacked = if narrow {
            3.0 * (18.0 + 8.0) + 2.0 * (32.0 + 8.0)
        } else {
            0.0
        };
        // The text editor is as tall as its text wraps to, 40 in from the right.
        let rich_height = self.rich.height_in(ui, inner - 40.0);
        let card = page.row(1396.0 + rich_height + (hint_height - 22.0) + stacked);
        self.card(ui, card);
        let mut rows = Stack::new(card.inset(20.0), 8.0);
        // The username's hint sits right under its field.
        let (username, hint) = field(ui, &mut rows, narrow, "Username", 40.0 + hint_height)
            .split_top(38.0, 2.0);
        TextInput::new("Enter username...").show(ui, "username", username, &mut self.username);
        let short = !self.username.is_empty() && self.username.chars().count() < 3;
        let hint_label = if short {
            hint_label.color(DANGER)
        } else {
            hint_label
        };
        hint_label.show(ui, hint, HINT);
        let control = field(ui, &mut rows, narrow, "Email", 38.0);
        let mut email = "user@example.com".to_string();
        TextInput::new("").show(ui, "email", control, &mut email);
        rows.space(16.0);
        let control = field(ui, &mut rows, narrow, "Preferred Language", 38.0);
        Dropdown::new(&LANGUAGES).show(ui, "language", control, &mut self.language);
        rows.space(16.0);
        let (first, second) = pair(&mut rows, narrow, 32.0, (300.0, 320.0));
        Checkbox::new().show(
            ui,
            "terms",
            first,
            "Accept terms and conditions",
            &mut self.accepted,
        );
        let mut yes = true;
        Checkbox::new().disabled(true).show(
            ui,
            "terms-disabled",
            second,
            "Disabled Checkbox (Checked)",
            &mut yes,
        );
        rows.space(GROUP_SPACE);
        let (first, second) = pair(&mut rows, narrow, 32.0, (280.0, 260.0));
        Switch::new().show(
            ui,
            "notifications",
            first,
            "Enable notifications",
            &mut self.notifications,
        );
        let mut no = false;
        Switch::new().disabled(true).show(
            ui,
            "switch-disabled",
            second,
            "Disabled Switch",
            &mut no,
        );
        rows.space(GROUP_SPACE);
        // The rest of the form is 500 wide.
        let divider = rows.row(0.0).split_left(500.0, 0.0).0;
        let border = ui.theme.palette.border;
        line(
            ui,
            Point::new(divider.x, divider.y),
            Point::new(divider.right(), divider.y),
            1.0,
            border,
        );
        rows.space(8.0);
        let otp = OtpInput::new(6);
        let (code, value) = group(ui, &mut rows, "One-Time Password (OTP)", 70.0)
            .split_left(500.0, 0.0)
            .0
            .split_top(44.0, 4.0);
        otp.show(
            ui,
            "otp",
            code.split_left(otp.width(), 0.0).0,
            &mut self.otp,
        );
        Label::muted().size(12.0).show(
            ui,
            value,
            &format!("Current value in parent state: '{}'", self.otp),
        );
        rows.space(GROUP_SPACE);
        let title = format!("Slider (Value: {:.1})", self.slider);
        let slider = group(ui, &mut rows, &title, 24.0).split_left(500.0, 0.0).0;
        Slider::new(0.0, 100.0)
            .step(0.5)
            .show(ui, "form-slider", slider, &mut self.slider);
        rows.space(GROUP_SPACE);
        let slider = group(ui, &mut rows, "Disabled Slider", 24.0)
            .split_left(500.0, 0.0)
            .0;
        let mut value = 30.0;
        Slider::new(0.0, 100.0).step(1.0).disabled(true).show(
            ui,
            "slider-disabled",
            slider,
            &mut value,
        );
        rows.space(GROUP_SPACE);
        // What a slider cannot say: the number written out, to the decimal.
        let title = format!("Number Field (Value: {:.2})", self.number);
        let (typed, fixed) = group(ui, &mut rows, &title, 32.0)
            .split_left(500.0, 0.0)
            .0
            .split_left(160.0, 16.0);
        NumberField::new(-20.0, 20.0)
            .decimals(2)
            .show(ui, "form-number", typed, &mut self.number);
        let mut held = 1.5;
        NumberField::new(0.0, 10.0).decimals(1).disabled(true).show(
            ui,
            "number-disabled",
            fixed.split_left(160.0, 0.0).0,
            &mut held,
        );
        rows.space(24.0);
        let date = group(ui, &mut rows, "Appointment Date & Time", 38.0)
            .split_left(500.0, 0.0)
            .0;
        DateTimePicker::new().show(ui, "date", date, &mut self.date, &mut self.date_picker);
        rows.space(GROUP_SPACE);
        let date = group(ui, &mut rows, "Disabled Date & Time Picker", 38.0)
            .split_left(500.0, 0.0)
            .0;
        let mut fixed = "2026-07-16 14:00".to_string();
        DateTimePicker::new().disabled(true).show(
            ui,
            "date-disabled",
            date,
            &mut fixed,
            &mut DateTimePickerState::default(),
        );
        rows.space(GROUP_SPACE);
        let color = group(ui, &mut rows, "Accent Color Picker (Popover)", 38.0)
            .split_left(260.0, 0.0)
            .0;
        ColorField.show(ui, "color", color, &mut self.color, &mut self.color_field);
        rows.space(GROUP_SPACE);
        let picker = group(ui, &mut rows, "Inline Color Picker", ColorPicker::HEIGHT)
            .split_left(320.0, 0.0)
            .0;
        self.inline_color.show(ui, "inline", picker);
        rows.space(GROUP_SPACE);
        let editor = group(ui, &mut rows, "Editable Text / WYSIWYG", rich_height)
            .inset_by(Insets::new(0.0, 0.0, 40.0, 0.0));
        self.rich
            .show(ui, "rich", editor, &mut self.rich_metrics, self.time);
    }

    fn feedback(&mut self, ui: &mut Ui, page: &mut Stack) {
        self.section(ui, page, "3. Feedback & Badges");
        // Badges and spinners run on to another line where one hasn't room,
        // and the card grows by those lines.
        let inner = page.width() - 40.0;
        let badge_rows = [
            ("Normal:", 70.0, 26.0, false),
            ("Large & Borderless (Metrics Style):", 255.0, 32.0, true),
        ];
        let badge_widths = badge_rows.map(|(_, caption, _, _)| [caption, 88.0, 88.0, 88.0, 88.0, 88.0]);
        let badge_flows = [
            Flow::new(&badge_widths[0], 36.0, 10.0),
            Flow::new(&badge_widths[1], 36.0, 10.0),
        ];
        let spinners = Flow::new(&[144.0; 3], 32.0, 11.0);
        let notes = [
            (
                "System Update",
                "A new software update is available. Please upgrade.",
                StatusVariant::Info,
            ),
            (
                "Operation Successful",
                "Your settings have been saved correctly.",
                StatusVariant::Success,
            ),
            (
                "Low Disk Space",
                "Your storage is almost full. Clean some space.",
                StatusVariant::Warning,
            ),
            (
                "Connection Failed",
                "Unable to connect to the database. Please try again.",
                StatusVariant::Error,
            ),
        ];
        let extra = badge_flows
            .iter()
            .map(|flow| flow.height(inner) - 36.0)
            .sum::<f32>()
            + spinners.height(inner)
            - 32.0;
        let card = page.row(620.0 + extra);
        self.card(ui, card);
        let mut rows = Stack::new(card.inset(20.0), 12.0);
        subheading(ui, &mut rows, "Badges (Variants, Sizes & Styles)");
        for ((caption, _, height, large), flow) in badge_rows.into_iter().zip(&badge_flows) {
            let mut row = flow.place(rows.row(flow.height(inner))).into_iter();
            let mut next = || row.next().unwrap_or_default();
            Label::muted()
                .size(13.0)
                .ellipsis()
                .show(ui, next().split_top(30.0, 0.0).0, caption);
            for (label, variant) in [
                ("Default", StatusVariant::Default),
                ("Success", StatusVariant::Success),
                ("Warning", StatusVariant::Warning),
                ("Error", StatusVariant::Error),
                ("Info", StatusVariant::Info),
            ] {
                let badge = Badge::new(variant);
                let badge = if large { badge.large() } else { badge };
                badge.show(ui, next().split_top(height, 0.0).0, label);
            }
        }
        subheading(ui, &mut rows, "Notifications");
        for (title, body, variant) in notes {
            let note = Notification::new(variant);
            let height = note.height(ui, title, body, rows.width());
            note.show(ui, Area::root(rows.row(height)), title, body);
        }
        subheading(ui, &mut rows, "Spinners (Sizes & Variants)");
        let mut row = spinners.place(rows.row(spinners.height(inner))).into_iter();
        for (size, label) in [(16.0, "Small"), (24.0, "Medium"), (32.0, "Large")] {
            let (spinner, caption) = row.next().unwrap_or_default().split_left(32.0, 12.0);
            Spinner::new(size).show(ui, spinner, self.time);
            Label::muted().size(13.0).show(ui, caption, label);
        }

        self.section(ui, page, "4. Modals & Dynamic Form Flow Engine");
        const ABOUT: &str = "Explore modal dialogs as well as dynamic, conditional step-by-step survey flows with real-time branching logic and validation.";
        let inner = page.width() - 40.0;
        let about = Label::muted().height(ui, ABOUT, inner).max(44.0);
        let buttons = Flow::new(&[210.0, 250.0], 38.0, 12.0);
        let card = page.row(16.0 + about + 10.0 + buttons.height(inner) + 20.0);
        self.card(ui, card);
        let mut rows = Stack::new(card.inset_by(Insets::new(20.0, 16.0, 20.0, 20.0)), 10.0);
        Label::muted().show(ui, rows.row(about), ABOUT);
        let mut row = buttons.place(rows.row(buttons.height(inner))).into_iter();
        if Button::new("Open Standard Modal")
            .show(ui, "modal", row.next().unwrap_or_default())
            .clicked
        {
            self.dialog = Some(Dialog::Modal);
        }
        if Button::new("Launch Dynamic Form Demo")
            .variant(ButtonVariant::Outline)
            .show(ui, "survey", row.next().unwrap_or_default())
            .clicked
        {
            self.survey.reset();
            self.dialog = Some(Dialog::Survey);
        }
    }

    fn metrics(&mut self, ui: &mut Ui, page: &mut Stack) {
        self.section(ui, page, "5. Metric & Data Visualization");
        let time = self.time;
        let values = [
            format!("{} reqs", 1234 + (time as u32) * 10),
            format!("{:.1} %", 75.4 + time.sin() * 4.0),
            "Healthy".into(),
            format!("{:.1} GB", 4.2 + time.sin() * 0.2),
        ];
        let memory = [1.2, 1.5, 2.0, 1.8, 2.4, 3.1, 2.8, 3.5, 4.2];
        let cards = [
            MetricCard {
                label: "Requests Count",
                value: &values[0],
                ..Default::default()
            },
            MetricCard {
                label: "CPU Usage",
                value: &values[1],
                chart: MetricChart::Progress(0.754),
                ..Default::default()
            },
            MetricCard {
                label: "System Status",
                value: &values[2],
                color: Some(SUCCESS),
                ..Default::default()
            },
            MetricCard {
                label: "Memory Load",
                value: &values[3],
                chart: MetricChart::Sparkline(&memory),
                ..Default::default()
            },
        ];
        // The card is as tall as what's in it at this width: each line is
        // measured once, and the same heights size the card and lay it out.
        let width = page.width() - 40.0;
        let heading = |ui: &Ui, title: &str| Label::subheading().height(ui, title, width).max(20.0);
        let mut column = Column::new();
        let subheading = |ui: &Ui, column: &mut Column, above: f32, title: &'static str| {
            let height = heading(ui, title);
            column.push(above, height, move |ui, area| {
                Label::subheading().show(ui, area.rect(), title);
            });
        };
        subheading(ui, &mut column, 0.0, "Metric Cards (Directly using Card)");
        let columns = if page.width() >= 750.0 { 3 } else { 2 };
        // Each row as tall as its tallest card is at the cells' width.
        let cell = (width - 20.0 * (columns - 1) as f32) / columns as f32;
        let tallest = cards.iter().map(|c| c.height(ui, cell)).fold(0.0, f32::max);
        let lines = cards.len().div_ceil(columns);
        let glass = self.glass;
        column.push(
            20.0,
            lines as f32 * (tallest + 20.0) - 20.0,
            move |ui, area| {
                let mut cards = cards.iter();
                for line in area.even(Axis::Vertical, lines, 20.0) {
                    for tile in line.even(Axis::Horizontal, columns, 20.0) {
                        if let Some(metric) = cards.next() {
                            metric.show(ui, tile, glass);
                        }
                    }
                }
            },
        );
        subheading(ui, &mut column, 42.0, "Progress Bars");
        column.push(12.0, 72.0, |ui, area| {
            let progress = area.rect().split_left(400.0, 0.0).0;
            let mut bars = Stack::new(progress, 30.0);
            ProgressBar::new().show(ui, bars.row(8.0), 0.3);
            let (bar, captions) = bars.row(34.0).split_top(8.0, 6.0);
            ProgressBar::new().show(ui, bar, 0.65);
            let [start, goal] = Flex::row(0.0).split(captions, [Size::FILL; 2]);
            Label::muted().size(12.0).show(ui, start, "Start");
            Label::muted()
                .size(12.0)
                .align(TextAlign::Right)
                .show(ui, goal, "Goal");
        });
        subheading(ui, &mut column, 22.0, "Sparklines (Trend Lines)");
        column.push(12.0, 55.0, |ui, area| {
            let [first, second] = Flex::row(24.0).split(area.rect(), [Size::FILL; 2]);
            Sparkline::new().show(ui, first, &[10.0, 15.0, 8.0, 25.0, 18.0, 30.0]);
            Sparkline::new().color(SUCCESS).show(
                ui,
                second,
                &[30.0, 25.0, 40.0, 35.0, 50.0, 45.0, 60.0],
            );
        });
        subheading(ui, &mut column, 16.0, "Units (Reusable Values)");
        // 200 apart where there's room; else as wide as each is, and one
        // under the other if they don't fit side by side.
        const UNITS: [(&str, f32); 3] = [("1,245 reqs", 14.0), ("75.4 %", 20.0), ("4.2 GB", 28.0)];
        let unit = |size: f32| Label::new().size(size).weight(500);
        let natural: Vec<f32> = UNITS
            .iter()
            .map(|(v, size)| unit(*size).width(ui, v).ceil() + 4.0)
            .collect();
        let roomy = width >= 620.0;
        let side_by_side = roomy || natural.iter().sum::<f32>() + 20.0 <= width;
        let tall = |size: f32| (size * 1.25).ceil().max(20.0);
        let units_height = if side_by_side {
            36.0
        } else {
            UNITS.iter().map(|(_, size)| tall(*size)).sum::<f32>() + 8.0
        };
        column.push(12.0, units_height, move |ui, area| {
            let rect = area.rect();
            let mut row = Strip::row(rect, 10.0);
            let mut lines = Strip::column(rect, 4.0);
            for ((v, size), natural) in UNITS.iter().zip(natural) {
                let room = if side_by_side {
                    row.leading(if roomy { 200.0 } else { natural })
                } else {
                    lines.leading(tall(*size))
                };
                unit(*size).show(ui, room, v);
            }
        });
        let card = page.row(column.height() + 40.0);
        self.card(ui, card);
        column.show(ui, Area::root(card.inset(20.0)));
    }

    fn table(&mut self, ui: &mut Ui, page: &mut Stack) {
        self.section(ui, page, "6. Table Component");
        // The options run on to another line where one hasn't room for them.
        const OPTIONS: usize = 5;
        let inner = page.width() - 40.0;
        let per_line = (((inner + 4.0) / 140.0).floor() as usize).clamp(1, OPTIONS);
        let lines = OPTIONS.div_ceil(per_line);
        let options_height = lines as f32 * 36.0 - 8.0;
        let each = ((inner - 4.0 * (per_line - 1) as f32) / per_line as f32).min(156.0);
        let card = page.row(options_height + 366.0);
        self.card(ui, card);
        let flags: [(&str, &mut bool); OPTIONS] = [
            ("Striped", &mut self.table.striped),
            ("Hoverable", &mut self.table.hoverable),
            ("Compact", &mut self.table.compact),
            ("Borderless", &mut self.table.borderless),
            ("Loading", &mut self.table.loading),
        ];
        let (options, area) = card.inset(20.0).split_top(options_height, 20.0);
        let mut options = Stack::new(options, 8.0);
        let mut line = Strip::row(options.row(28.0), 4.0);
        for (i, (label, value)) in flags.into_iter().enumerate() {
            if i > 0 && i % per_line == 0 {
                line = Strip::row(options.row(28.0), 4.0);
            }
            Checkbox::new().show(
                ui,
                &format!("table-option-{i}"),
                line.leading(each),
                label,
                value,
            );
        }
        let columns = [
            TableColumn::new("ID", 0.08),
            TableColumn::new("Name", 0.24),
            TableColumn::new("Email", 0.32),
            TableColumn::new("Role", 0.18),
            TableColumn::new("Status", 0.18),
        ];
        let rows: Vec<Vec<TableCell>> = [
            [
                "1",
                "Danilo Guanabara",
                "danilo@sensorial.systems",
                "Admin",
                "Active",
            ],
            ["2", "Alice Smith", "alice@example.com", "User", "Inactive"],
            ["3", "Bob Jones", "bob@example.com", "Editor", "Active"],
            [
                "4",
                "Charlie Brown",
                "charlie@example.com",
                "User",
                "Inactive",
            ],
        ]
        .iter()
        .map(|[id, name, email, role, status]| {
            vec![
                TableCell::Strong(id.to_string()),
                TableCell::text(*name),
                TableCell::Muted(email.to_string()),
                TableCell::Badge {
                    text: role.to_string(),
                    color: None,
                    variant: StatusVariant::Info,
                    large: true,
                },
                TableCell::badge(
                    *status,
                    if *status == "Active" {
                        StatusVariant::Success
                    } else {
                        StatusVariant::Default
                    },
                ),
            ]
        })
        .collect();
        Table::new(&columns, &rows).options(self.table).show(
            ui,
            "table",
            area,
            &mut self.sort,
            self.time,
        );
    }

    fn planning(&mut self, ui: &mut Ui, page: &mut Stack) {
        self.section(ui, page, "7. Planning Components");
        paragraph(ui, page, "Reusable workflow and scheduling views. Drag pipeline cards between columns; use Shift-click for multi-selection.");
        let columns = [
            PipelineColumn::new("backlog", "Backlog"),
            PipelineColumn::new("planned", "Planned"),
            PipelineColumn::new("progress", "In progress"),
            PipelineColumn::new("review", "Review"),
            PipelineColumn::new("done", "Done"),
        ];
        let board = PipelineBoard::new(&columns);
        let card = page.row(20.0 + 26.0 + 20.0 + board.height(&self.pipeline, page.width() - 40.0) + 20.0);
        self.card(ui, card);
        let (title, area) = card.inset(20.0).split_top(26.0, 20.0);
        Label::heading(18.0).show(ui, title, "PipelineBoard");
        let response = board.show(
            ui,
            "pipeline",
            Area::root(area),
            &mut self.pipeline,
            &mut self.pipeline_state,
            self.shift,
        );
        if let Some(card) = response.pressed {
            self.selected = self.pipeline[card].title.clone();
        }

        page.space(8.0);
        const DAYS: [&str; 6] = ["Aug 11", "Aug 12", "Aug 13", "Aug 14", "Aug 15", "Aug 16"];
        let timeline = Timeline::new(&DAYS).zoom(self.timeline_zoom);
        let card = page.row(66.0 + timeline.height(&self.timeline) + 32.0);
        self.card(ui, card);
        let mut header = Strip::row(
            card.inset_by(Insets::new(20.0, 16.0, 20.0, 0.0))
                .split_top(32.0, 0.0)
                .0,
            12.0,
        );
        // Where the title hasn't room beside two "Zoom" buttons, they are
        // only their icons.
        let title = Label::heading(18.0);
        let wide = header.rest().width >= 98.0 + 96.0 + 24.0 + title.width(ui, "Timeline");
        let zoom = |icon| {
            if wide {
                Button::new("Zoom").icon(icon)
            } else {
                Button::icon_only(icon)
            }
        };
        let (plus, minus) = if wide { (98.0, 96.0) } else { (40.0, 40.0) };
        if zoom(Icon::Plus)
            .variant(ButtonVariant::Secondary)
            .show(ui, "zoom-in", header.trailing(plus))
            .clicked
        {
            self.timeline_zoom = (self.timeline_zoom * 1.16).min(1.6);
        }
        if zoom(Icon::Minus)
            .variant(ButtonVariant::Secondary)
            .show(ui, "zoom-out", header.trailing(minus))
            .clicked
        {
            self.timeline_zoom = (self.timeline_zoom / 1.16).max(0.6);
        }
        title.ellipsis().show(ui, header.rest(), "Timeline");
        timeline.show(
            ui,
            "timeline",
            card.inset_by(Insets::new(20.0, 66.0, 20.0, 32.0)),
            &mut self.timeline,
            &mut self.timeline_state,
        );
    }

    fn curve_editor(&mut self, ui: &mut Ui, page: &mut Stack) {
        self.section(ui, page, "10. Curve Editor");
        paragraph(
            ui,
            page,
            "Any number over time. Drag a key to move it, double-click a curve to add one, \
             Delete to take one away; the toolbar reshapes the segment leaving the selected \
             key, and \"Add parameter\" turns one of the application's own numbers into a track.",
        );
        let editor = CurveEditor::new(CURVE_SECONDS)
            .fps(CURVE_FPS)
            .options(&self.curve_options);
        let width = page.width() - 40.0;
        let height = CurveEditor::height_in(self.curves.tracks.len(), 6, width);
        // The camera's value beside the title, or under it where the two
        // haven't room side by side.
        let heading_label = Label::heading(18.0);
        let beside = width >= heading_label.width(ui, "CurveEditor") + 12.0 + 220.0;
        let title_height = if beside { 26.0 } else { 26.0 + 4.0 + 20.0 };
        let card = page.row(20.0 + title_height + 16.0 + height + 20.0);
        self.card(ui, card);
        let (title, area) = card.inset(20.0).split_top(title_height, 16.0);
        let (heading, readout) = if beside {
            title.split_right(220.0, 12.0)
        } else {
            let (heading, readout) = title.split_top(26.0, 4.0);
            (heading, readout)
        };
        heading_label.show(ui, heading, "CurveEditor");
        Label::muted().align(if beside { TextAlign::Right } else { TextAlign::Left }).show(
            ui,
            readout,
            &self
                .curves
                .value_at("camera.distance", self.curve_time)
                .map_or_else(
                    || "no camera curve".to_string(),
                    |value| format!("camera distance {value:.2}m"),
                ),
        );
        editor.show(
            ui,
            "gallery-curves",
            area.split_top(height, 0.0).0,
            &mut self.curves,
            &mut self.curves_state,
            &mut self.curve_time,
        );
    }

    fn morph_reel(&mut self, ui: &mut Ui, page: &mut Stack) {
        self.section(ui, page, "11. Morph Reel");
        paragraph(
            ui,
            page,
            "One shape through twelve UI states in seven bars at 120 BPM, driven by a cursor. Every frame is a pure function of time -- springs solved in closed form, drags computed from where the cursor is -- so it scrubs, steps and loops without a seam. The Dioxus gallery draws the same scene as SVG.",
        );
        let beat_length = self.reel.grid().beat_length();
        if self.reel_playing {
            self.reel_time = (self.time - self.reel_anchor).rem_euclid(self.reel.duration());
            ui.output_mut().repaint_within(0.0);
        }
        // The stage beside the controls; under 520 wide, above them, so
        // neither is squeezed. The card is as tall as what's in it.
        let width = page.width() - 40.0;
        let stacked = width < 520.0;
        let stage_size = if stacked { width.min(360.0) } else { 520.0_f32.min(width * 0.6) };
        let side_width = if stacked { width } else { width - stage_size - 24.0 };
        // As `Grid::fit` lays the states out at that width.
        let per_row = ((side_width + 6.0) / (STATE_CELL + 6.0)).floor().max(1.0);
        let state_rows = (REEL_STATES as f32 / per_row).ceil();
        let states_height = state_rows * 30.0 + (state_rows - 1.0) * 6.0;
        let side_height = 194.0 + 7.0 * 10.0 + 8.0 + GROUP_SPACE + states_height;
        let card = page.row(
            40.0 + if stacked {
                stage_size + 24.0 + side_height
            } else {
                side_height.max(520.0)
            },
        );
        self.card(ui, card);
        let inner = card.inset(20.0);
        let (stage, side) = if stacked {
            let (stage, side) = inner.split_top(stage_size, 24.0);
            (stage.center_horizontally(stage_size), side)
        } else {
            inner.split_left(stage_size, 24.0)
        };
        MorphReel::new(&self.reel).show(ui, stage, self.reel_time);

        let mut rows = Stack::new(side, 10.0);
        Label::heading(18.0).show(ui, rows.row(26.0), "MorphReel");
        let beat = self.reel_time / beat_length;
        let whole = (beat.floor() as usize).min(REEL_BEATS as usize - 1);
        Label::new().weight(600).show(
            ui,
            rows.row(20.0),
            &format!(
                "Bar {}, beat {}: {}",
                whole / 4 + 1,
                whole % 4 + 1,
                self.reel.state_at(self.reel_time).name()
            ),
        );
        Label::muted().show(ui, rows.row(20.0), Reel::beat_caption(whole));
        rows.space(4.0);
        let mut scrub = beat;
        if Slider::new(0.0, REEL_BEATS)
            .show(ui, "reel-scrub", rows.row(38.0), &mut scrub)
            .changed
        {
            self.reel_playing = false;
            self.reel_time = scrub.clamp(0.0, REEL_BEATS - 1e-3) * beat_length;
        }
        let mut controls = Strip::row(rows.row(38.0), 8.0);
        if Button::icon_only(Icon::ChevronLeft)
            .variant(ButtonVariant::Secondary)
            .show(ui, "reel-back", controls.leading(38.0))
            .clicked
        {
            self.reel_playing = false;
            let previous = (beat - 0.01).floor().rem_euclid(REEL_BEATS);
            self.reel_time = previous * beat_length;
        }
        let (label, icon) = if self.reel_playing {
            ("Pause", Icon::Pause)
        } else {
            ("Play", Icon::Play)
        };
        if Button::new(label)
            .icon(icon)
            .show(ui, "reel-play", controls.leading(96.0))
            .clicked
        {
            self.reel_playing = !self.reel_playing;
            self.reel_anchor = self.time - self.reel_time;
        }
        if Button::icon_only(Icon::ChevronRight)
            .variant(ButtonVariant::Secondary)
            .show(ui, "reel-forward", controls.leading(38.0))
            .clicked
        {
            self.reel_playing = false;
            self.reel_time = ((beat + 1.0).floor() % REEL_BEATS) * beat_length;
        }
        rows.space(4.0);
        if Switch::new()
            .show(ui, "reel-accent", rows.row(32.0), "Accent colour", &mut self.reel_accent)
            .changed
        {
            self.reel = Reel::new(BeatGrid::default(), self.reel_accent.then_some(INFO));
        }
        rows.space(GROUP_SPACE);
        // Jump to a state: the beat it begins on.
        subheading(ui, &mut rows, "States");
        let states: Vec<(f32, &str)> = std::iter::once((0.0, "Button"))
            .chain(
                Reel::timeline()
                    .take(REEL_STATES - 1)
                    .map(|(beat, state)| (beat, state.name())),
            )
            .collect();
        let grid = Grid::fit(side, STATE_CELL, 6.0).with_cell_height(30.0);
        let area = rows.row(grid.height(states.len()));
        let grid = Grid::fit(area, STATE_CELL, 6.0).with_cell_height(30.0);
        for (i, (start, name)) in states.iter().enumerate() {
            let current = self.reel.state_at(self.reel_time).name() == *name;
            let variant = if current {
                ButtonVariant::Primary
            } else {
                ButtonVariant::Outline
            };
            if Button::new(name)
                .variant(variant)
                .font_size(13.0)
                .padding(8.0)
                .show(ui, &format!("reel-state-{i}"), grid.cell(i))
                .clicked
            {
                self.reel_playing = false;
                self.reel_time = (start + 0.5) * beat_length;
            }
        }
    }

    fn bills(&mut self, ui: &mut Ui, page: &mut Stack) {
        self.section(ui, page, "8. Bill Component");
        paragraph(ui, page, "Streamlined, display-only bill component displaying item breakdown, quantity, unit cost, and aligned total sum.");
        let active = [
            BillItem::new(
                "Cloud Server Cluster (Monthly - 8 Nodes)",
                "8 x $125.00",
                "$1,000.00",
            ),
            BillItem::new(
                "UI Kit Enterprise License & Support",
                "1 x $500.00, less $50.00",
                "$450.00",
            ),
            BillItem::new(
                "Promotional Refund / Service Credit",
                "1 x -$150.00",
                "-$150.00",
            ),
            BillItem::new("Included Tier Support", "1 x $0.00", "$0.00"),
        ];
        let secondary = [
            BillItem::new(
                "Design System Audit & Review",
                "1 x 0.004251 SOL",
                "0.004251 SOL",
            ),
            BillItem::new(
                "Custom Theme Token Preset",
                "2 x 0.000125 SOL",
                "0.000250 SOL",
            ),
        ];
        let bills = [
            Bill {
                kicker: "ACTIVE BILL WIDGET",
                number: "INV-2026-8801",
                status: ("Pending", StatusVariant::Warning),
                items: &active,
                total: "$1,420.00",
                note: "Payment is due within 15 days of invoice date.",
            },
            Bill {
                kicker: "SECONDARY INVOICE SUMMARY",
                number: "INV-2026-9042",
                status: ("Pending", StatusVariant::Warning),
                items: &secondary,
                total: "0.004501 SOL",
                note: "Approximately 0.342976 USDC",
            },
        ];
        // Two invoices side by side where there's room for two, one over the
        // other where there isn't, each at most 380 wide and as tall as its
        // lines wrap to.
        let insets = Insets::new(20.0, 20.0, 20.0, 30.0);
        let inner = page.width() - insets.horizontal();
        let columns = if inner >= 600.0 { 2 } else { 1 };
        let width = (inner / columns as f32 - 12.0).min(380.0);
        let rows: Vec<f32> = bills
            .chunks(columns)
            .map(|row| row.iter().map(|b| b.height(ui, width)).fold(0.0, f32::max))
            .collect();
        let gaps = 20.0 * rows.len().saturating_sub(1) as f32;
        let card = page.row(rows.iter().sum::<f32>() + gaps + insets.vertical());
        self.card(ui, card);
        let mut inside = Area::root(card).inset(insets);
        for (row, height) in bills.chunks(columns).zip(rows) {
            let Some(band) = inside.take(Side::Top, height, 20.0) else {
                break;
            };
            for (bill, half) in row.iter().zip(band.even(Axis::Horizontal, columns, 0.0)) {
                let at = half.place_at_most(
                    width,
                    height,
                    HorizontalAlignment::Left,
                    VerticalAlignment::Top,
                );
                bill.show(ui, at);
            }
        }
    }

    fn graphs(&mut self, ui: &mut Ui, page: &mut Stack) {
        let time = self.time;
        self.section(ui, page, "9. Graph Components");
        paragraph(ui, page, "Interactive graph visualization components utilizing custom CSS grids, animated SVGs, and level-based auto-layout. Click nodes to select/focus.");

        let muted = ui.theme.palette.muted;
        let card = page.row(410.0);
        let area = self.graph_card(ui, card, "Flow Graph (CI/CD Pipeline)", None);
        let nodes = [
            FlowNode::new(
                "checkout",
                "1. Checkout",
                "Source Code",
                Point::new(90.0, 160.0),
                SUCCESS,
            ),
            FlowNode::new(
                "lint",
                "2a. Lint & Format",
                "Cargo clippy",
                Point::new(320.0, 80.0),
                SUCCESS,
            ),
            FlowNode::new(
                "test",
                "2b. Unit Tests",
                "Cargo test",
                Point::new(320.0, 240.0),
                SUCCESS,
            ),
            FlowNode::new(
                "build",
                "3. Build Artifact",
                "Cargo build --release",
                Point::new(550.0, 160.0),
                INFO,
            ),
            FlowNode::new(
                "deploy",
                "4. Deploy",
                "Deploy to AWS",
                Point::new(780.0, 160.0),
                muted,
            ),
        ];
        let edges = [
            GraphEdge::new(0, 1, SUCCESS).animated(),
            GraphEdge::new(0, 2, SUCCESS).animated(),
            GraphEdge::new(1, 3, INFO).label("Passed"),
            GraphEdge::new(2, 3, INFO).label("Passed"),
            GraphEdge::new(3, 4, INFO),
        ];
        self.flow_camera.controls(ui, "flow", controls(card));
        FlowGraph::new(&nodes, &edges, 900.0, 320.0).show(
            ui,
            "flow",
            area,
            &mut self.flow_camera,
            &mut self.flow_selected,
            time,
        );
        page.space(GRAPH_SPACE);

        let card = page.row(460.0);
        self.card(ui, card);
        let mut column = Strip::column(card.inset_by(Insets::new(20.0, 18.0, 20.0, 24.0)), 18.0);
        let mut header = Strip::row(column.leading(30.0), 40.0);
        Checkbox::new().show(
            ui,
            "tree-edit",
            header.trailing(110.0),
            "Editable",
            &mut self.tree_edit,
        );
        Label::heading(18.0).ellipsis().show(
            ui,
            header.rest(),
            "Hierarchy Graph (Mind Map / Org Structure)",
        );
        HierarchyGraph::new().editable(self.tree_edit).show(
            ui,
            "tree",
            column.rest(),
            &mut self.tree,
        );
        page.space(GRAPH_SPACE);

        let card = page.row(528.0);
        let area = self.graph_card(
            ui,
            card,
            "Network Graph (Mesh Topology)",
            Some("Hub-and-spoke automatic circular projection with direct straight mesh links."),
        );
        let nodes = [
            NetworkGraphNode::new("gateway", "Gateway", INFO),
            NetworkGraphNode::new("auth", "Auth Svc", SUCCESS),
            NetworkGraphNode::new("payment", "Billing", DANGER),
            NetworkGraphNode::new("db", "Shared DB", WARNING),
            NetworkGraphNode::new("cache", "Redis", INFO),
        ];
        let edges = [
            GraphEdge::new(0, 1, INFO).animated().label("Active"),
            GraphEdge::new(0, 2, DANGER),
            GraphEdge::new(1, 3, SUCCESS),
            GraphEdge::new(2, 3, WARNING),
            GraphEdge::new(3, 4, INFO).animated().label("Sync"),
            GraphEdge::new(0, 4, muted),
        ];
        self.network_camera.controls(ui, "network", controls(card));
        NetworkGraph::new(&nodes, &edges).show(
            ui,
            "network",
            area,
            &mut self.network_camera,
            &mut self.network_selected,
            time,
        );
        page.space(GRAPH_SPACE);

        let card = page.row(370.0);
        self.card(ui, card);
        Label::heading(18.0).ellipsis().show(
            ui,
            card.inset_by(Insets::new(20.0, 18.0, 20.0, 0.0))
                .split_top(30.0, 0.0)
                .0,
            "Node & Edge Shapes Playground",
        );
        // Nodes sit at fractions of the stage, by their top-left corner.
        // Where the stage has room for the four side by side they're spread
        // across it; where it hasn't, they step down it one under another.
        let spread = card.width - 170.0 >= 550.0;
        let stage = card
            .inset_by(Insets::new(28.0, 70.0, if spread { 142.0 } else { 20.0 }, 0.0))
            .split_top(220.0, 0.0)
            .0;
        let step = (stage.width - 124.0).max(0.0) / 3.0;
        let shapes: Vec<(Rect, &str, NodeShape)> = [
            (0.04, 0.35, "Box", NodeShape::Box),
            (0.28, 0.65, "Circle", NodeShape::Circle),
            (0.53, 0.35, "Pill", NodeShape::Pill),
            (0.78, 0.65, "Diamond", NodeShape::Diamond),
        ]
        .into_iter()
        .enumerate()
        .map(|(i, (fx, fy, label, shape))| {
            let (x, y) = if spread {
                (fx * stage.width, fy * stage.height)
            } else {
                (i as f32 * step, i as f32 * (stage.height - 44.0) / 3.0)
            };
            (
                // Cut from the stage, so a node never runs off it.
                stage
                    .split_left(x, 0.0)
                    .1
                    .split_top(y, 0.0)
                    .1
                    .split_left(124.0, 0.0)
                    .0
                    .split_top(44.0, 0.0)
                    .0,
                label,
                shape,
            )
        })
        .collect();
        for pair in shapes.windows(2) {
            let (from, to) = (pair[0].0, pair[1].0);
            kit::elbow(
                ui,
                Point::new(from.right(), from.y + from.height * 0.5),
                Point::new(to.x, to.y + to.height * 0.5),
                2.0,
                INFO,
            );
        }
        for (i, (rect, label, shape)) in shapes.iter().enumerate() {
            if GraphNode::new(*shape)
                .selected(self.selected == *label)
                .show(ui, &format!("graph-3-{i}"), *rect, label)
            {
                self.selected = label.to_string();
            }
        }
        page.space(GRAPH_SPACE);

        let card = page.row(400.0);
        self.card(ui, card);
        let slices = [
            PieSlice::new("Direct", 0.45, INFO),
            PieSlice::new("Referral", 0.33, SUCCESS),
            PieSlice::new("Social", 0.22, WARNING),
        ];
        for (i, half) in card
            .inset_by(Insets::new(20.0, 20.0, 20.0, 42.0))
            .columns(2, 0.0)
            .into_iter()
            .enumerate()
        {
            let mut column = Strip::column(half.split_left(400.0, 0.0).0, 0.0);
            Label::heading(18.0).ellipsis().show(
                ui,
                column.leading(28.0),
                ["Pie Chart", "Donut Chart (Center Info)"][i],
            );
            let legend = column.trailing(30.0);
            column.skip_leading(16.0);
            let chart = column
                .rest()
                .split_left(320.0, 0.0)
                .0
                .centered(216.0, 216.0);
            let pie = PieChart::new(&slices);
            let pie = if i == 1 {
                pie.donut().center_label("75%")
            } else {
                pie
            };
            pie.show(ui, chart);
            pie.legend(ui, legend);
        }
        page.space(GRAPH_SPACE);

        let card = page.row(390.0);
        self.card(ui, card);
        let mut rows = Strip::column(card.inset(20.0), 18.0);
        Label::heading(18.0)
            .ellipsis()
            .show(ui, rows.leading(28.0), "Stacked Bar Charts");
        Label::subheading().ellipsis().show(
            ui,
            rows.leading(20.0),
            "Horizontal Stacked Bar Chart (Normalized 100%)",
        );
        let quarters = [
            BarGroup::new("Q1 2026", vec![400.0, 300.0, 200.0]),
            BarGroup::new("Q2 2026", vec![550.0, 250.0, 350.0]),
        ];
        let horizontal = StackedBarChart::new(&quarters);
        horizontal.show(
            ui,
            rows.leading(horizontal.extent())
                .inset_by(Insets::new(0.0, 0.0, 16.0, 0.0)),
        );
        // The columns stand on the bottom of the card, their heading just above the tallest.
        let years = [
            BarGroup::new("2024", vec![18.0; 3]),
            BarGroup::new("2025", vec![28.0; 3]),
            BarGroup::new("2026", vec![38.0; 3]),
        ];
        let colors = [INFO, rgb(0x06b6d4), WARNING];
        let vertical = StackedBarChart::new(&years)
            .colors(&colors)
            .vertical()
            .bars(44.0, 136.0);
        let chart = rows.trailing(vertical.extent());
        Label::subheading().ellipsis().show(
            ui,
            rows.trailing(20.0),
            "Vertical Stacked Bar Chart (Absolute Values)",
        );
        vertical.show(ui, chart.inset_by(Insets::new(44.0, 0.0, 0.0, 0.0)));
    }

    /// A graph card with its title and optional subtitle; returns the area
    /// under them for the graph.
    fn graph_card(&self, ui: &mut Ui, card: Rect, title: &str, subtitle: Option<&str>) -> Rect {
        self.card(ui, card);
        let mut column = Strip::column(card.inset_by(Insets::new(20.0, 18.0, 20.0, 20.0)), 4.0);
        // The title keeps clear of the zoom controls; it and the subtitle
        // are as tall as they wrap to, and the graph has what's left.
        let width = column.rest().width;
        let heading = Label::heading(18.0);
        let height = heading.height(ui, title, width - 160.0).max(30.0);
        heading.show(
            ui,
            column
                .leading(height)
                .inset_by(Insets::new(0.0, 0.0, 160.0, 0.0)),
            title,
        );
        match subtitle {
            Some(subtitle) => {
                let line = Label::muted().size(13.0);
                let height = line.height(ui, subtitle, width).max(24.0);
                line.show(ui, column.leading(height), subtitle);
                column.skip_leading(8.0);
            }
            None => column.skip_leading(16.0),
        }
        column.rest()
    }

    fn dialog(&mut self, ui: &mut Ui, window: Rect) {
        let Some(dialog) = self.dialog else {
            return;
        };
        let modal = Modal::new(540.0, 380.0).glass(self.glass);
        let questions = std::mem::take(&mut self.survey_questions);
        let survey = &mut self.survey;
        let (closed, finished) = modal.show(ui, "dialog", window, |ui, rect| match dialog {
            Dialog::Modal => {
                let mut column =
                    Strip::column(rect.inset_by(Insets::new(24.0, 20.0, 24.0, 28.0)), 28.0);
                Label::heading(20.0).show(
                    ui,
                    column.leading(32.0).split_left(440.0, 0.0).0,
                    "Confirm Action",
                );
                Label::new().size(16.0).show(ui, column.leading(68.0), "Are you sure you want to perform this action? This operation will affect the active configuration.");
                let (title, body) = ("Warning", "This operation cannot be undone.");
                let note = Notification::new(StatusVariant::Warning);
                let height = note.height(ui, title, body, column.rest().width);
                note.show(ui, Area::root(column.leading(height)), title, body);
                let mut buttons = Strip::row(column.trailing(38.0), 12.0);
                let confirm = buttons.trailing(118.0);
                let cancel = buttons.trailing(110.0);
                let cancelled = Button::new("Cancel")
                    .variant(ButtonVariant::Outline)
                    .show(ui, "cancel", cancel)
                    .clicked;
                let confirmed = Button::new("Confirm").show(ui, "confirm", confirm).clicked;
                cancelled || confirmed
            }
            Dialog::Survey => {
                FormFlow::new(&questions).show(ui, "survey", rect, survey)
                    == Some(FormFlowEvent::Submitted)
            }
        });
        self.survey_questions = questions;
        if finished && dialog == Dialog::Survey {
            self.survey_result = Some(self.survey_result());
        }
        if closed || finished {
            self.dialog = None;
        }
    }

    fn survey_result(&self) -> SurveyResult {
        let role = match self.survey.answers.get(1) {
            Some(Answer::Single(role)) => *role,
            _ => 0,
        };
        let tech_stack = match self.survey.answers.get(2) {
            Some(Answer::Multiple(chosen)) if role == 0 => STACKS
                .iter()
                .zip(chosen)
                .filter(|(_, on)| **on)
                .map(|(s, _)| s.to_string())
                .collect(),
            _ => Vec::new(),
        };
        let feedback = match self.survey.answers.get(3) {
            Some(Answer::Text(text)) => text.clone(),
            _ => String::new(),
        };
        SurveyResult {
            role: ROLES[role].into(),
            tech_stack,
            feedback,
        }
    }
}

/// Where a graph card's zoom controls go: its top-right corner.
fn controls(card: Rect) -> Rect {
    card.inset_by(Insets::new(0.0, 14.0, 14.0, 0.0))
        .split_top(30.0, 0.0)
        .0
}
