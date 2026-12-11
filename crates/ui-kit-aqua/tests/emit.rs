//! Every widget, drawn headlessly, emits the commands the stock renderer and
//! `VectorRenderer` draw: valid colour meshes, shadows, glass and labels.

use ui_kit_aqua::{
    self as aqua, Bubbles, Dial, Gel, GelButton, GlassPanel, GlossyText, Meter, Pill, Pips,
};
use ui_kit_core::{Material, Point, Rect};
use ui_kit_immediate::vector::COLORED_TRIANGLES;
use ui_kit_immediate::{Area, DrawCommand, Input, Side, Ui};

/// A frame on a page 1200 by 800, its commands.
fn frame(input: Input, draw: impl FnOnce(&mut Ui, Area)) -> Vec<DrawCommand> {
    let mut ui = Ui::default();
    ui.theme = aqua::theme();
    let page = Area::begin(
        &mut ui,
        Input {
            viewport: Some(Rect::new(0.0, 0.0, 1200.0, 800.0)),
            ..input
        },
    );
    draw(&mut ui, page);
    ui.end().to_vec()
}

/// `width` by `height` off the top left of `page`, the rest of its row
/// left out.
fn cut(page: &mut Area, width: f32, height: f32) -> Area {
    let mut row = page.take(Side::Top, height, 10.0).unwrap();
    row.take(Side::Left, width, 0.0).unwrap()
}

/// The meshes among `commands`, checked to be whole, finite triangles.
fn meshes(commands: &[DrawCommand]) -> usize {
    let mut count = 0;
    for command in commands {
        if let Material::Custom { name, parameters } = &command.style.material {
            assert_eq!(name, COLORED_TRIANGLES);
            assert_eq!(parameters.len() % 18, 0, "a mesh of whole triangles");
            assert!(
                parameters.iter().all(|v| v.is_finite()),
                "finite vertices in {:?}",
                command.rect
            );
            count += 1;
        }
    }
    count
}

fn kinds(commands: &[DrawCommand], kind: &str) -> usize {
    commands.iter().filter(|c| c.kind == kind).count()
}

#[test]
fn every_widget_emits_valid_commands() {
    let commands = frame(Input::default(), |ui, mut page| {
        aqua::aero_backdrop(ui, &page, 2.0);
        Bubbles::new(12).show(ui, &page, 3.0);
        let mut right = page.take(Side::Right, 400.0, 0.0).unwrap();
        aqua::gel_button(ui, "a", cut(&mut page, 200.0, 44.0), "PLAY");
        aqua::pill(ui, cut(&mut page, 90.0, 30.0), "1st", Gel::SUNSHINE);
        drop(aqua::glass_panel(ui, cut(&mut right, 300.0, 200.0)));
        aqua::dial(ui, cut(&mut right, 300.0, 300.0), 64.0, 120.0, "KM/H");
        aqua::glossy_text(ui, cut(&mut page, 600.0, 100.0), "AQUA RUSH", 64.0);
        aqua::meter(ui, cut(&mut page, 300.0, 24.0), 0.5, Gel::LIME);
        aqua::pips(ui, cut(&mut page, 200.0, 30.0), 5, 2.5, Gel::LIME);
        cut(&mut page, 100.0, 60.0).show(ui, |ui, rect| {
            aqua::gradient_rect(ui, rect, 12.0, 135.0, &[(0.0, [1.0; 4]), (1.0, aqua::SKY)]);
        });
        page.show(ui, |ui, rect| {
            let at = |x: f32| Point::new(rect.x + x, rect.y + 60.0);
            aqua::radial_gradient(
                ui,
                at(200.0),
                [50.0, 30.0],
                &[(0.0, [1.0; 4]), (1.0, [1.0, 1.0, 1.0, 0.0])],
            );
            aqua::bubble(ui, at(300.0), 30.0, [0.8, 0.95, 1.0, 1.0]);
            aqua::glint(ui, at(400.0), 40.0, 1.0);
            aqua::orb(ui, at(500.0), 20.0, Gel::CHERRY, 1.0);
        });
    });
    assert!(meshes(&commands) >= 14);
    assert!(kinds(&commands, "shadow") >= 5);
    assert!(kinds(&commands, "label") >= 10);
    assert!(
        commands
            .iter()
            .any(|c| matches!(c.style.material, Material::Glass { .. })),
        "the glass pane blurs what is behind it"
    );
}

#[test]
fn gel_buttons_answer_the_pointer_and_light_up() {
    // The gel is inside its reach: the button's room is larger.
    let (width, height) = (200.0 + 2.0 * aqua::gel_reach(44.0), aqua::gel_room(44.0));
    let draw = |pointer: Option<Point>, down: bool| {
        let mut response = None;
        let commands = frame(
            Input {
                pointer,
                down,
                ..Default::default()
            },
            |ui, mut page| {
                response = Some(GelButton::new("GO").show(ui, "go", cut(&mut page, width, height)))
            },
        );
        (response.unwrap(), commands)
    };
    let (idle, idle_commands) = draw(None, false);
    let (hover, hover_commands) = draw(Some(Point::new(100.0, 30.0)), false);
    assert!(!idle.hovered && hover.hovered);
    // Its reach is room for its light, not a place that takes the pointer.
    let (beside, _) = draw(Some(Point::new(3.0, 30.0)), false);
    assert!(!beside.hovered);
    let mesh = |commands: &[DrawCommand]| {
        commands
            .iter()
            .find_map(|c| match &c.style.material {
                Material::Custom { parameters, .. } => Some(parameters.clone()),
                _ => None,
            })
            .unwrap()
    };
    assert_ne!(
        mesh(&idle_commands),
        mesh(&hover_commands),
        "hovering lifts the gel"
    );
    // The label is centred on the button, white with an engraved shadow.
    let labels: Vec<_> = idle_commands.iter().filter(|c| c.kind == "label").collect();
    assert_eq!(labels.len(), 2);
    assert_eq!(labels[1].text, "GO");
    // Disabled buttons do not take the pointer.
    let mut response = None;
    frame(
        Input {
            pointer: Some(Point::new(100.0, 30.0)),
            ..Default::default()
        },
        |ui, mut page| {
            let room = cut(&mut page, width, height);
            response = Some(GelButton::new("GO").enabled(false).show(ui, "go", room))
        },
    );
    assert!(!response.unwrap().hovered);
}

#[test]
fn selected_buttons_glow() {
    let shadows = |selected: bool| {
        let commands = frame(Input::default(), |ui, mut page| {
            let room = cut(&mut page, 240.0, aqua::gel_room(44.0));
            GelButton::new("GO").selected(selected).show(ui, "go", room);
        });
        kinds(&commands, "shadow")
    };
    assert_eq!(shadows(true), shadows(false) + 1);
}

#[test]
fn bubbles_rise() {
    frame(Input::default(), |_, mut page| {
        let area = cut(&mut page, 400.0, 600.0);
        let rect = area.rect();
        let field = Bubbles::new(8).seed(3);
        for i in 0..8 {
            let (a, ra, _) = field.bubble(&area, 1.0, i);
            let (b, _, _) = field.bubble(&area, 1.1, i);
            // Up the screen, unless it wrapped round to the bottom.
            assert!(b.y < a.y || b.y > rect.bottom() - 2.0 * ra - 10.0);
        }
        drop(area);
    });
}

#[test]
fn widgets_draw_nothing_into_nothing() {
    let commands = frame(Input::default(), |ui, mut page| {
        let mut empty = || cut(&mut page, 0.0, 0.0);
        drop(GlassPanel::new().show(ui, empty()));
        Meter::new().show(ui, empty(), 0.5);
        Dial::new(100.0).show(ui, empty(), 50.0);
        Pips::new(0).show(ui, empty(), 0.0);
        Pill::new("").show(ui, empty());
        GlossyText::new("", 40.0).show(ui, empty());
    });
    assert_eq!(meshes(&commands), 0);
}

#[test]
fn bad_numbers_never_reach_the_renderer() {
    // VectorRenderer fails the whole frame on one non-finite vertex, so a
    // NaN or infinite input may cost a widget its triangles, never the frame.
    let commands = frame(Input::default(), |ui, mut page| {
        let nan = f32::NAN;
        Bubbles::new(6).show(ui, &page, nan);
        aqua::aero_backdrop(ui, &page, -7.5);
        aqua::aero_backdrop(ui, &page, nan);
        aqua::dial(ui, cut(&mut page, 300.0, 300.0), nan, 120.0, "KM/H");
        aqua::dial(ui, cut(&mut page, 300.0, 300.0), f32::INFINITY, 120.0, "");
        aqua::pips(ui, cut(&mut page, 200.0, 30.0), 5, nan, Gel::LIME);
        aqua::meter(ui, cut(&mut page, 300.0, 24.0), nan, Gel::LIME);
        page.show(ui, |ui, _| {
            aqua::orb(ui, Point::new(nan, 10.0), 12.0, Gel::AQUA, 1.0);
            aqua::glint(ui, Point::new(10.0, 10.0), nan, 1.0);
            // A hand-made mesh with a partial triangle is trimmed, not sent.
            let mut mesh = aqua::Mesh::new();
            mesh.fill(&aqua::mesh::circle(Point::new(50.0, 50.0), 10.0), [1.0; 4]);
            mesh.vertices.push([0.0; 6]);
            mesh.draw(ui);
        });
    });
    // `meshes` asserts every mesh is whole and finite.
    assert!(meshes(&commands) >= 6);
    // The NaN dial reads 0, not "NaN".
    assert!(commands.iter().all(|c| !c.text.contains("NaN")));
}

#[test]
fn bokeh_stays_on_screen_for_negative_times() {
    // With `%` a negative clock put the bokeh up to a screen's width left
    // of the backdrop; wrapped with `rem_euclid` they stay over it. On the
    // left (the sun's bloom spills right) nothing reaches further out than
    // the light ribbons' 5% overhang.
    let mut rect = Rect::default();
    let commands = frame(Input::default(), |ui, mut page| {
        page.skip(Side::Left, 100.0);
        let area = cut(&mut page, 400.0, 300.0);
        rect = area.rect();
        aqua::aero_backdrop(ui, &area, -123.0);
    });
    let mut checked = 0;
    for command in &commands {
        if let Material::Custom { parameters, .. } = &command.style.material {
            for vertex in parameters.chunks_exact(6) {
                let x = command.rect.x + vertex[0];
                assert!(x >= rect.x - 0.05 * rect.width - 1.0, "a vertex at x = {x}");
                checked += 1;
            }
            // And the overhang is clipped to the backdrop's rect.
            let clip = command.clip.expect("the backdrop is clipped to its rect");
            assert!(clip.x >= rect.x - 1e-3 && clip.right() <= rect.right() + 1e-3);
        }
    }
    assert!(checked > 0);
}
