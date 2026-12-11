//! Painting the shared window frame in immediate mode.
//!
//! The measurements, the hit test and the button IDs all come from
//! [`crate::WindowChrome`], so an immediate host and a Dioxus host draw
//! the same window and emit the same actions. What is added here is only the
//! painting and the frame-to-frame press bookkeeping an immediate host needs.
use crate::{WindowAction, WindowChrome, WindowControl, WindowRegion};
use ui_kit_core::{Material, Point, Rect, Style, TextAlign, Theme};
use ui_kit_immediate::{
    Area, Axis, HorizontalAlignment, Insets, Layer, Side, Ui, VerticalAlignment,
};

/// The layer the window's buttons are painted on when the application draws
/// the bar: over whatever it drew there, under the window's outline.
pub(crate) const BUTTONS: Layer = Layer(i32::MAX - 1);

/// A window control's mark, drawn as lines 10px across in the middle of its
/// button rather than as a font's glyph.
fn paint_control(ui: &mut Ui, control: WindowControl, chrome: &WindowChrome, rect: Rect, color: ui_kit_core::Color) {
    let maximized = chrome.maximized;
    use ui_kit_immediate::vector::{line, polyline};
    let (cx, cy, h) = (rect.x + rect.width * 0.5, rect.y + rect.height * 0.5, 5.0);
    let square = |x: f32, y: f32, size: f32| {
        [
            Point::new(x, y),
            Point::new(x + size, y),
            Point::new(x + size, y + size),
            Point::new(x, y + size),
            Point::new(x, y),
        ]
    };
    match control {
        // Four corners, pointing out to take the screen, in to give it back.
        WindowControl::Fullscreen => {
            let arm = 3.5;
            for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                let (x, y) = (cx + sx * h, cy + sy * h);
                let corner = if chrome.fullscreen {
                    let (x, y) = (cx + sx * 1.5, cy + sy * 1.5);
                    [Point::new(x + sx * arm, y), Point::new(x, y), Point::new(x, y + sy * arm)]
                } else {
                    [Point::new(x - sx * arm, y), Point::new(x, y), Point::new(x, y - sy * arm)]
                };
                polyline(ui, &corner, 1.0, color);
            }
        }
        WindowControl::Minimize => line(ui, Point::new(cx - h, cy), Point::new(cx + h, cy), 1.0, color),
        WindowControl::Maximize if maximized => {
            polyline(ui, &square(cx - h, cy - h + 2.0, 2.0 * h - 2.0), 1.0, color);
            polyline(
                ui,
                &[Point::new(cx - h + 2.0, cy - h + 2.0), Point::new(cx - h + 2.0, cy - h), Point::new(cx + h, cy - h), Point::new(cx + h, cy + h - 2.0), Point::new(cx + h - 2.0, cy + h - 2.0)],
                1.0,
                color,
            );
        }
        WindowControl::Maximize => polyline(ui, &square(cx - h, cy - h, 2.0 * h), 1.0, color),
        WindowControl::Close => {
            line(ui, Point::new(cx - h, cy - h), Point::new(cx + h, cy + h), 1.0, color);
            line(ui, Point::new(cx + h, cy - h), Point::new(cx - h, cy + h), 1.0, color);
        }
    }
}

/// The colours a frame is painted with. Derived from a [`Theme`] by default;
/// override individual fields for an application with its own title bar look.
#[derive(Clone, Debug, PartialEq)]
pub struct WindowStyle {
    /// The window body. Its stroke is the window's outline, drawn over
    /// everything else in the window -- the bar, its buttons -- so it reads
    /// as one edge all the way round.
    pub frame: Style,
    pub bar: Style,
    pub title: Style,
    pub control: Style,
    /// The close button, which conventionally warns on hover.
    pub close: Style,
}
impl Default for WindowStyle {
    fn default() -> Self {
        Self::from_theme(&Theme::default())
    }
}
impl WindowStyle {
    pub fn from_theme(theme: &Theme) -> Self {
        // The bar is part of the body: the frame's outline goes round both.
        let bar = Style {
            radius: 0.0,
            material: Material::Solid,
            stroke_width: 0.0,
            ..theme.panel.clone()
        };
        let control = Style {
            fill: [0.0; 4],
            stroke: [0.0; 4],
            stroke_width: 0.0,
            radius: 0.0,
            text_padding: 0.0,
            text_align: TextAlign::Center,
            font_size: 14.0,
            ..theme.control.clone()
        };
        Self {
            frame: theme.panel.clone(),
            bar,
            title: Style {
                text_padding: 14.0,
                font_weight: 600,
                font_size: 13.0,
                ..theme.text.clone()
            },
            close: Style {
                accent: [0.90, 0.22, 0.22, 1.0],
                fill: [0.90, 0.22, 0.22, 0.0],
                ..control.clone()
            },
            control,
        }
    }
}

/// What the frame did this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WindowResponse {
    /// A title bar button was activated. Hosts map this onto their window.
    pub action: Option<WindowAction>,
    /// What the pointer is over, for cursor feedback.
    pub region: Option<WindowRegion>,
    /// The pointer went down on the bar: the host should start a system move.
    pub drag: bool,
    /// The pointer went down on an edge: the host should start a system resize.
    pub resize: Option<crate::ResizeEdge>,
    /// Where the application should draw. Below the title bar.
    pub client: Rect,
}

/// Paint the frame on `page`, the window's, and report what the pointer did
/// with it. The title bar is cut off the top of `page`, which is left the
/// client: what the application draws on.
///
/// Call this first in a frame, before the application content: it paints the
/// body the content sits on, and it claims the button IDs before anything under
/// the bar can take the press.
pub fn window_chrome(
    ui: &mut Ui,
    chrome: &WindowChrome,
    page: &mut Area,
    style: &WindowStyle,
) -> WindowResponse {
    let custom = chrome.custom_bar;
    window_chrome_with(ui, chrome, page, style, |ui, title| {
        // The application's own bar has no title of the window's.
        if !custom {
            title.show(ui, |ui, rect| ui.label(rect, &chrome.title));
        }
    })
}

/// Paint the frame with `content` in the title bar instead of the title.
///
/// `content` is given the part of the bar the window's buttons leave, and may
/// put anything there: a title of its own, breadcrumbs, tabs, a search field.
/// It starts out with the title's style.
///
/// Controls on the bar -- drawn here, or later in the frame -- keep their
/// presses: a press on one never also starts a window move. Only the bar's
/// empty space drags the window.
///
/// With a [custom bar](WindowChrome::custom_bar) no bar is painted: `content`
/// paints the application's own beside the buttons, which go on a layer of
/// their own, over whatever a host draws there later.
pub fn window_chrome_with(
    ui: &mut Ui,
    chrome: &WindowChrome,
    page: &mut Area,
    style: &WindowStyle,
    content: impl FnOnce(&mut Ui, Area),
) -> WindowResponse {
    let bounds = page.rect();
    // The outline is on the top layer, over all of it.
    window_outline(ui, chrome, page, style);
    let radius = chrome.effective_radius();
    let previous_style = std::mem::replace(
        &mut ui.style,
        Style {
            radius,
            stroke_width: 0.0,
            ..style.frame.clone()
        },
    );
    page.canvas(ui, |ui, rect| ui.panel(rect));
    let mut bar = page.take_at_most(Side::Top, chrome.title_bar(bounds).height, 0.0);
    if !chrome.custom_bar {
        ui.style = Style {
            radius,
            ..style.bar.clone()
        };
        // The bar runs on under its edge, cut there: it is the top of the
        // body, its bottom corners square, not a rounded rectangle on it.
        bar.canvas(ui, |ui, rect| {
            ui.panel(rect.inset_by(Insets::new(0.0, 0.0, 0.0, -radius)))
        });
    }
    let controls = bar.take_at_most(Side::Right, chrome.controls_width(), 0.0);
    let control_height = chrome
        .control_rect(bounds, chrome.controls.first().copied().unwrap_or(WindowControl::Close))
        .map_or(0.0, |r| r.height);

    let region = ui.input().pointer.map(|p| {
        let point = Point::new(p.x, p.y);
        match chrome.hit(bounds, point) {
            // Empty bar drags; a control somebody put on it does not. The
            // controls are the ones claimed on the last frame, so the ones the
            // application draws after this call count as well as `content`'s.
            WindowRegion::Drag if on_control(ui, chrome, bounds, point) => WindowRegion::Client,
            region => region,
        }
    });
    // The top few pixels of a button are also the window's top edge, and the
    // hit test hands those to the resize. The buttons have to agree, or one
    // press would both arm a button and start a resize: while the pointer is on
    // an edge they keep their IDs -- so focus and keyboard activation survive --
    // but shrink out of its way.
    let on_edge = matches!(region, Some(WindowRegion::Resize(_)));
    let mut action = None;
    let rooms = controls.even(Axis::Horizontal, chrome.controls.len(), 0.0);
    for (control, room) in chrome.controls.iter().zip(rooms) {
        ui.style = if *control == WindowControl::Close {
            style.close.clone()
        } else {
            style.control.clone()
        };
        // The hover tint the renderer applies is relative to the fill, so a
        // control that is transparent until hovered needs the fill to carry the
        // colour and the alpha to arrive with the pointer.
        if *control == WindowControl::Close {
            ui.style.fill = ui.style.accent;
            ui.style.fill[3] = 0.0;
        }
        let clicked = room.middle_band(control_height).show(ui, |ui, rect| {
            let hit = if on_edge {
                rect.align(0.0, 0.0, HorizontalAlignment::Left, VerticalAlignment::Top)
            } else {
                rect
            };
            let response = ui.interact(control.id(), hit);
            let painted = ui.commands.len();
            ui.paint("button", "", rect, 0.0, response, ui.focused(control.id()));
            let color = ui.style.foreground;
            paint_control(ui, *control, chrome, rect, color);
            if chrome.custom_bar {
                for command in &mut ui.commands[painted..] {
                    command.layer = BUTTONS;
                }
            }
            response.clicked
        });
        if clicked {
            action = Some(WindowAction::from(*control));
        }
    }
    // What's left of the bar: the title, or what the application puts there.
    ui.style = if chrome.custom_bar {
        previous_style.clone()
    } else {
        Style {
            radius: 0.0,
            ..style.title.clone()
        }
    };
    content(ui, bar);
    ui.style = previous_style;

    // A press that lands on a button belongs to the button, and a press that is
    // already dragging something else is not the frame's to take.
    let starting = ui.pressed();
    WindowResponse {
        action,
        region,
        drag: starting && region == Some(WindowRegion::Drag),
        resize: match region {
            Some(WindowRegion::Resize(edge)) if starting => Some(edge),
            _ => None,
        },
        client: chrome.client(bounds),
    }
}

/// The window's outline round `page`, the window's, over everything drawn in
/// it and above every layer, so a host can paint it after its content and
/// keep the edge whole where the content reaches it. [`window_chrome`]
/// paints it as well; a host that paints it again after its content gives
/// the frame a style without a stroke.
pub fn window_outline(ui: &mut Ui, chrome: &WindowChrome, page: &Area, style: &WindowStyle) {
    if style.frame.stroke_width <= 0.0 || style.frame.stroke[3] <= 0.0 {
        return;
    }
    let previous_style = std::mem::replace(
        &mut ui.style,
        Style {
            radius: chrome.effective_radius(),
            fill: [0.0; 4],
            gradient_end: None,
            material: Material::Solid,
            ..style.frame.clone()
        },
    );
    page.canvas(ui, |ui, rect| {
        ui.with_layer(Layer(i32::MAX), |ui| ui.panel(rect))
    });
    ui.style = previous_style;
}

/// Whether `point` is on a control on the title bar other than the window's
/// own buttons.
fn on_control(ui: &Ui, chrome: &WindowChrome, bounds: Rect, point: Point) -> bool {
    let bar = chrome.drag_area(bounds);
    ui.widget_rects().any(|(id, rect)| {
        WindowControl::from_id(id).is_none()
            && rect.contains(point)
            && bar.contains(Point::new(
                rect.x + rect.width * 0.5,
                rect.y + rect.height * 0.5,
            ))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ui_kit_immediate::Input;
    fn bounds() -> Rect {
        Rect {
            x: 0.0,
            y: 0.0,
            width: 800.0,
            height: 600.0,
        }
    }
    /// The window's page, the frame begun with the pointer at `point`.
    fn page(ui: &mut Ui, point: Point, down: bool) -> Area {
        Area::begin(
            ui,
            Input {
                viewport: Some(bounds()),
                pointer: Some(point),
                down,
                ..Default::default()
            },
        )
    }
    fn press(ui: &mut Ui, chrome: &WindowChrome, point: Point, down: bool) -> WindowResponse {
        let mut page = page(ui, point, down);
        let response = window_chrome(ui, chrome, &mut page, &WindowStyle::default());
        ui.end();
        response
    }
    #[test]
    fn a_button_press_and_release_produces_one_action() {
        let chrome = WindowChrome::new("Explorer");
        let rect = chrome
            .control_rect(bounds(), WindowControl::Maximize)
            .unwrap();
        let point = Point::new(rect.x + rect.width * 0.5, rect.y + rect.height * 0.5);
        let mut ui = Ui::default();
        assert_eq!(press(&mut ui, &chrome, point, true).action, None);
        assert_eq!(
            press(&mut ui, &chrome, point, false).action,
            Some(WindowAction::ToggleMaximize)
        );
    }
    #[test]
    fn pressing_the_bar_starts_a_move_and_pressing_an_edge_starts_a_resize() {
        let chrome = WindowChrome::new("Explorer");
        let mut ui = Ui::default();
        let drag = press(&mut ui, &chrome, Point::new(200.0, 18.0), true);
        assert!(drag.drag && drag.resize.is_none());
        // Held, not newly pressed: the host has the drag already.
        assert!(!press(&mut ui, &chrome, Point::new(200.0, 18.0), true).drag);
        let mut ui = Ui::default();
        let resize = press(&mut ui, &chrome, Point::new(799.0, 599.0), true);
        assert_eq!(resize.resize, Some(crate::ResizeEdge::SouthEast));
        assert!(!resize.drag);
    }
    #[test]
    fn a_button_press_is_not_also_a_window_drag() {
        let chrome = WindowChrome::new("Explorer");
        let rect = chrome.control_rect(bounds(), WindowControl::Close).unwrap();
        let mut ui = Ui::default();
        let response = press(
            &mut ui,
            &chrome,
            Point::new(rect.x + 4.0, rect.y + rect.height * 0.5),
            true,
        );
        assert!(!response.drag && response.resize.is_none());
        assert_eq!(
            response.region,
            Some(WindowRegion::Control(WindowControl::Close))
        );
    }
    /// The strip a button shares with the window's top edge belongs to the
    /// resize, and the button must not arm there as well.
    #[test]
    fn a_press_on_the_top_edge_of_a_button_resizes_instead_of_closing() {
        let chrome = WindowChrome::new("Explorer");
        let rect = chrome.control_rect(bounds(), WindowControl::Close).unwrap();
        let point = Point::new(rect.x + 4.0, 1.0);
        let mut ui = Ui::default();
        let down = press(&mut ui, &chrome, point, true);
        assert_eq!(down.resize, Some(crate::ResizeEdge::North));
        assert_eq!(press(&mut ui, &chrome, point, false).action, None);
    }
    /// Breadcrumbs, tabs or a button on the bar are pressed, not dragged by;
    /// the empty bar around them still moves the window.
    #[test]
    fn a_control_on_the_bar_takes_its_press_instead_of_moving_the_window() {
        let chrome = WindowChrome::new("Explorer");
        let crumb = Rect {
            x: 20.0,
            y: 8.0,
            width: 60.0,
            height: 22.0,
        };
        let frame = |ui: &mut Ui, point: Point, down: bool| {
            let mut page = page(ui, point, down);
            let mut given = None;
            let mut clicked = false;
            let response = window_chrome_with(
                ui,
                &chrome,
                &mut page,
                &WindowStyle::default(),
                |ui, area| {
                    given = Some(area.rect());
                    area.show(ui, |ui, _| clicked = ui.button("crumb", crumb, "Home").clicked);
                },
            );
            ui.end();
            assert_eq!(given, Some(chrome.drag_area(bounds())));
            (response, clicked)
        };
        let on = Point::new(40.0, 18.0);
        let mut ui = Ui::default();
        // The first frame learns where the control is.
        frame(&mut ui, on, false);
        let (pressed, _) = frame(&mut ui, on, true);
        assert!(
            !pressed.drag,
            "a press on the crumb must not move the window"
        );
        let (_, clicked) = frame(&mut ui, on, false);
        assert!(clicked);
        let (empty, _) = frame(&mut ui, Point::new(300.0, 18.0), true);
        assert!(empty.drag, "the bar around it still moves the window");
    }
    /// An application drawing the bar gets the whole window, and the buttons
    /// are painted over what it draws there.
    #[test]
    fn a_custom_bar_paints_only_the_buttons_and_puts_them_on_top() {
        let chrome = WindowChrome::new("Store").custom_bar(64.0);
        let mut ui = Ui::default();
        let response = press(&mut ui, &chrome, Point::new(400.0, 300.0), false);
        assert_eq!(response.client, bounds());
        let close = chrome.control_rect(bounds(), WindowControl::Close).unwrap();
        assert!(ui
            .commands
            .iter()
            .filter(|c| c.rect == close)
            .all(|c| c.layer == BUTTONS));
        assert!(
            !ui.commands.iter().any(|c| c.text == "Store"),
            "the application's bar has no title of the window's"
        );
    }
    #[test]
    fn the_client_area_starts_below_the_bar() {

        let chrome = WindowChrome::new("Explorer");
        let mut ui = Ui::default();
        let response = press(&mut ui, &chrome, Point::new(400.0, 300.0), false);
        assert_eq!(response.client.y, chrome.title_bar_height);
        assert_eq!(
            response.client.height,
            bounds().height - chrome.title_bar_height
        );
    }
}
