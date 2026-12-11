//! Every piece of the Aqua look on one screen, rendered headlessly to a PNG.
//!
//! ```text
//! cargo run --release -p ui-kit-aqua --example aqua-gallery -- out.png [--time 1.5] [--size 1600x1000]
//! ```
//!
//! The UI is drawn the way a game draws it: the stock `WgpuRenderer` with
//! `VectorRenderer` for the meshes, into an offscreen texture that is then
//! read back and written out.

use std::sync::Arc;

use anyhow::{Context, Result};
use ui_kit_aqua::{
    self as aqua, Bubbles, Dial, Gel, GelButton, GelLook, GlassPanel, GlossyText, Meter, Pill, Pips,
};
use ui_kit_core::{Point, Rect};
use ui_kit_immediate::components::Label;
use ui_kit_immediate::composition::UiRenderer;
use ui_kit_immediate::{
    Area, Axis, HorizontalAlignment as H, Input, Insets, Side, Size, Ui, VerticalAlignment as V,
};
use ui_kit_wgpu::{GpuContext, TextureTarget, VectorRenderer, WgpuFrame, WgpuRenderer};

/// A gel `width` by `height` needs this much room, its shadow and halo
/// round it.
fn gel_room(width: f32, height: f32) -> (f32, f32) {
    (
        width + 2.0 * aqua::gel_reach(height),
        aqua::gel_room(height),
    )
}

/// Draw the gallery on `page` at `time` seconds. What has no room is left
/// out.
fn gallery(ui: &mut Ui, mut page: Area, time: f32) -> Option<()> {
    aqua::aero_backdrop(ui, &page, time);
    Bubbles::new(26)
        .seed(7)
        .sizes(5.0, 34.0)
        .show(ui, &page, time);

    // The logo, and the glints on it.
    page.skip(Side::Top, 18.0);
    let title = page.take(Side::Top, 148.0, 0.0)?;
    title.canvas(ui, |ui, rect| {
        let middle = rect.x + rect.width * 0.5;
        aqua::glint(ui, Point::new(middle + 318.0, rect.y + 46.0), 70.0, 1.0);
        aqua::glint(ui, Point::new(middle - 290.0, rect.y + 110.0), 44.0, 0.8);
    });
    GlossyText::new("AQUA RUSH", 104.0)
        .italic(true)
        .letter_spacing(0.02)
        .show(ui, title);
    let middle = page.rect().x + page.width() * 0.5;

    // The speedometer, the bubbles under it and the GO button, on the right.
    let mut right = page.take(Side::Right, 542.0, 0.0)?;
    right.canvas(ui, |ui, rect| {
        let at = |x: f32, y: f32| Point::new(rect.x + x, rect.y + y);
        aqua::bubble(ui, at(122.0, 624.0), 70.0, [0.8, 0.96, 1.0, 1.0]);
        aqua::bubble(ui, at(232.0, 554.0), 34.0, [0.8, 0.96, 1.0, 1.0]);
        aqua::bubble(ui, at(302.0, 654.0), 48.0, [0.85, 1.0, 0.9, 1.0]);
        aqua::glint(ui, at(97.0, 576.0), 54.0, 1.0);
    });
    right.skip(Side::Top, 18.0);
    let dial = right.take(Side::Top, 542.0, 0.0)?;
    Dial::new(120.0)
        .unit("KM/H")
        .ticks(20.0, 4)
        .redline(100.0)
        .show(ui, dial, 87.0);
    right.skip(Side::Bottom, 24.8);
    right.skip(Side::Right, 40.8);
    let (go_width, go_height) = gel_room(360.0, 76.0);
    let go = right.place(go_width, go_height, H::Right, V::Bottom)?;
    GelButton::new("GO!")
        .gel(Gel::LIME)
        .font_size(30.0)
        .show(ui, "go", go);

    // The tag under the logo, in the middle of the page.
    let tag = Pill::new("CORAL LAGOON  ·  3 LAPS")
        .gel(Gel::TURQUOISE)
        .font_size(17.0);
    let (tag_width, tag_height) = gel_room(tag.width(ui, 34.0).max(260.0), 34.0);
    let mut tag_row = page.take(Side::Top, tag_height, 6.0)?;
    tag_row.skip(Side::Left, middle - tag_width * 0.5 - tag_row.rect().x);
    tag.show(ui, tag_row.take(Side::Left, tag_width, 0.0)?);

    // On the left: the menu and the HUD over the stock widgets.
    page.skip(Side::Left, 42.0);
    let mut top = page.take(Side::Top, 506.0, 0.0)?;
    let menu = top.take(Side::Left, 416.0, 4.0)?;
    let hud = top.take(Side::Top, 336.0, 0.0)?;
    menu_pane(ui, menu)?;
    hud_pane(ui, hud)?;
    swatches(ui, top)?;
    let stock = page.take(Side::Top, 236.0, 0.0)?;
    stock_pane(ui, stock)
}

/// The menu: gel buttons on a pale glass pane, and the states a gel has.
fn menu_pane(ui: &mut Ui, area: Area) -> Option<()> {
    let mut menu = GlassPanel::new().radius(22.0).show(ui, area);
    menu.skip(Side::Top, 14.0);
    GlossyText::new("MAIN MENU", 26.0)
        .gel(Gel::AQUA)
        .glow(None)
        .outline(Some((aqua::NAVY, 1.5)))
        .show(ui, menu.take(Side::Top, 40.0, 11.8)?);
    let items = [
        ("CHAMPIONSHIP", Gel::LIME, true),
        ("TIME TRIAL", Gel::AQUA, false),
        ("FREE RIDE", Gel::TURQUOISE, false),
        ("OPTIONS", Gel::PEARL, false),
    ];
    let (width, height) = gel_room(300.0, 46.0);
    for (label, gel, selected) in items {
        let row = menu.take(Side::Top, height, 1.6)?;
        GelButton::new(label).gel(gel).selected(selected).show(
            ui,
            label,
            row.place(width, height, H::Center, V::Top)?,
        );
    }
    // States: normal, hover, pressed, disabled.
    menu.skip(Side::Top, 10.2);
    let (width, height) = gel_room(60.0, 30.0);
    let states = menu.take(Side::Top, height + 18.0, 0.0)?.place(
        4.0 * width,
        height + 18.0,
        H::Center,
        V::Top,
    )?;
    let looks = [
        ("normal", 0.0, 0.0, true),
        ("hover", 1.0, 0.0, true),
        ("pressed", 0.0, 1.0, true),
        ("disabled", 0.0, 0.0, false),
    ];
    for (mut state, (name, hover, press, enabled)) in
        states.even(Axis::Horizontal, 4, 0.0).into_iter().zip(looks)
    {
        let gel = if enabled {
            Gel::ORANGE
        } else {
            Gel::ORANGE.disabled()
        };
        aqua::paint_gel(
            ui,
            state.take(Side::Top, height, 0.0)?,
            &GelLook {
                hover,
                press,
                ..GelLook::new(gel, 15.0)
            },
        );
        Label::new()
            .size(12.0)
            .weight(600)
            .color(aqua::SLATE)
            .centered()
            .show(ui, state, name);
    }
    Some(())
}

/// The race HUD on dark glass.
fn hud_pane(ui: &mut Ui, area: Area) -> Option<()> {
    let mut hud = GlassPanel::dark().radius(20.0).show(ui, area);
    hud.skip(Side::Top, 8.0);
    let mut badges = hud.take(Side::Top, aqua::gel_room(44.0), 0.0)?;
    badges.skip(Side::Left, 24.0 - aqua::gel_reach(44.0));
    let (first_width, first_height) = gel_room(88.0, 44.0);
    let first = badges.take(Side::Left, first_width, 0.0)?;
    Pill::new("1st")
        .gel(Gel::SUNSHINE)
        .font_size(26.0)
        .glow(0.6)
        .show(
            ui,
            first.place(first_width, first_height, H::Left, V::Center)?,
        );
    for (text, gel, width) in [
        ("LAP 2/3", Gel::AQUA, 116.0),
        ("1:42.18", Gel::GRAPHITE, 124.0),
    ] {
        let (width, height) = gel_room(width, 32.0);
        let pill = badges.take(Side::Left, width, 0.0)?;
        Pill::new(text)
            .gel(gel)
            .show(ui, pill.place(width, height, H::Left, V::Center)?);
    }
    GlossyText::new("MISS!", 50.0)
        .gel(Gel::CHERRY)
        .italic(true)
        .glow(Some(([1.0, 0.5, 0.4, 0.6], 9.0)))
        .outline(Some(([0.35, 0.0, 0.03, 1.0], 2.5)))
        .show(ui, badges);

    let mut hud = hud.inset(Insets::new(24.0, 0.0, 26.0, 8.0));
    let caption = |ui: &mut Ui, area: Area, text: &str| {
        Label::new()
            .size(13.0)
            .weight(700)
            .color([0.75, 0.93, 1.0, 1.0])
            .show(ui, area.inset(Insets::new(4.0, 0.0, 0.0, 0.0)), text);
    };
    let mut pips = hud.take(Side::Top, 20.0 + 72.0, 0.0)?;
    let mut power = pips.take(Side::Left, 272.0, 0.0)?;
    caption(ui, power.take(Side::Top, 20.0, 0.0)?, "POWER");
    Pips::new(5).gel(Gel::LIME).show(ui, power, 3.6);
    caption(ui, pips.take(Side::Top, 20.0, 0.0)?, "BUOYS");
    let buoys = pips.take(Side::Left, 190.0, 0.0)?;
    Pips::new(5)
        .gel(Gel::CHERRY)
        .gap(0.25)
        .show(ui, buoys.middle_band(54.0), 2.0);
    caption(ui, hud.take(Side::Top, 20.0, 0.0)?, "BOOST");
    Meter::new()
        .gel(Gel::LIME)
        .segments(10)
        .thickness(28.0)
        .show(ui, hud.take(Side::Top, 44.0, 0.0)?, 0.72);
    caption(ui, hud.take(Side::Top, 20.0, 0.0)?, "HULL");
    Meter::new().gel(Gel::ORANGE).thickness(20.0).show(
        ui,
        hud.take_at_most(Side::Top, 34.0, 0.0),
        0.38,
    );
    Some(())
}

/// Gradients and orbs on pale glass.
fn swatches(ui: &mut Ui, area: Area) -> Option<()> {
    let row = GlassPanel::new().radius(18.0).show(ui, area);
    let mut row = row.inset(Insets::new(22.0, 0.0, 22.0, 0.0));
    let gradients = row.take(Side::Left, 4.0 * 62.0 + 3.0 * 12.0, 12.0)?;
    let stops = [
        (
            180.0,
            vec![
                (0.0, aqua::SKY_DEEP),
                (0.5, aqua::SKY),
                (1.0, aqua::HORIZON),
            ],
        ),
        (
            90.0,
            vec![
                (0.0, Gel::LIME.light),
                (0.5, Gel::LIME.base),
                (1.0, Gel::TURQUOISE.base),
            ],
        ),
        (
            135.0,
            vec![
                (0.0, Gel::SUNSHINE.light),
                (0.45, Gel::ORANGE.base),
                (0.55, Gel::CHERRY.base),
                (1.0, Gel::GRAPE.base),
            ],
        ),
        (
            0.0,
            vec![
                (0.0, [1.0; 4]),
                (0.49, Gel::AQUA.light),
                (0.5, Gel::AQUA.base),
                (1.0, Gel::AQUA.deep),
            ],
        ),
    ];
    for (swatch, (angle, stops)) in gradients
        .even(Axis::Horizontal, 4, 12.0)
        .into_iter()
        .zip(&stops)
    {
        swatch.middle_band(96.0).show(ui, |ui, rect| {
            aqua::gradient_rect(ui, rect, 14.0, *angle, stops)
        });
    }
    // Six orbs, their glows crossing: one canvas, room round it for the
    // glow of those at its edge.
    let radius = 20.0;
    let reach = radius + aqua::orb_reach(radius);
    let (across, down) = (60.0, 50.0);
    let orbs = row.take(Side::Left, 2.0 * across + 2.0 * reach, 0.0)?;
    let orbs = orbs.middle_band(down + 2.0 * reach);
    orbs.show(ui, |ui, rect| {
        let gels = [
            Gel::AQUA,
            Gel::LIME,
            Gel::SUNSHINE,
            Gel::ORANGE,
            Gel::CHERRY,
            Gel::GRAPE,
        ];
        for (i, gel) in gels.into_iter().enumerate() {
            let x = rect.x + reach + (i % 3) as f32 * across;
            let y = rect.y + reach + (i / 3) as f32 * down;
            aqua::orb(ui, Point::new(x, y), radius, gel, 1.0);
        }
    });
    Some(())
}

/// The stock widgets under the Aqua theme.
fn stock_pane(ui: &mut Ui, area: Area) -> Option<()> {
    let stock = GlassPanel::new().radius(20.0).show(ui, area);
    let mut stock = stock.inset(Insets::new(24.0, 14.0, 24.0, 0.0));
    stock.take(Side::Top, 28.0, 14.0)?.show(ui, |ui, rect| {
        ui.heading(rect, "Stock widgets, aqua::theme()")
    });
    let [primary, normal, quit, name] = stock.take(Side::Top, 34.0, 18.0)?.split_n(
        Axis::Horizontal,
        [
            Size::Fixed(150.0),
            Size::Fixed(150.0),
            Size::Fixed(150.0),
            Size::Fixed(300.0),
        ],
        14.0,
    )?;
    use ui_kit_immediate::Variant;
    for (area, id, label, variant) in [
        (primary, "stock-primary", "Primary", Variant::Primary),
        (normal, "stock-normal", "Normal", Variant::Normal),
        (quit, "stock-danger", "Quit", Variant::Danger),
    ] {
        area.show(ui, |ui, rect| {
            ui.button_variant(id, rect, label, variant);
        });
    }
    name.show(ui, |ui, rect| {
        let mut name = String::from("Ryota");
        ui.text_input("stock-name", rect, &mut name);
    });
    let [slider, progress, check, _] = stock.take(Side::Top, 34.0, 14.0)?.split_n(
        Axis::Horizontal,
        [
            Size::Fixed(314.0),
            Size::Fixed(260.0),
            Size::Fixed(160.0),
            Size::FILL,
        ],
        14.0,
    )?;
    slider.show(ui, |ui, rect| {
        let mut volume = 0.65;
        ui.slider("stock-slider", rect, "Engine", &mut volume);
    });
    progress.show(ui, |ui, rect| ui.progress(rect, 0.4));
    check.show(ui, |ui, rect| {
        let mut on = true;
        ui.checkbox("stock-check", rect, "Rumble", &mut on);
    });
    Label::new().size(14.0).color(aqua::NAVY).show(
        ui,
        stock.take(Side::Top, 24.0, 0.0)?,
        "Panels, cards and popups are frosted glass; buttons are capsules; tooltips are pale yellow.",
    );
    Some(())
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // The first argument that is neither a flag nor a flag's value.
    let path = (0..args.len())
        .find(|&i| !args[i].starts_with("--") && (i == 0 || !args[i - 1].starts_with("--")))
        .map(|i| args[i].clone())
        .unwrap_or_else(|| "aqua-gallery.png".into());
    let value = |flag: &str| {
        args.iter()
            .position(|a| a == flag)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };
    let time: f32 = value("--time")
        .map(|t| t.parse())
        .transpose()?
        .unwrap_or(1.5);
    let (width, height) = match value("--size") {
        Some(size) => {
            let (w, h) = size.split_once('x').context("--size WxH")?;
            (w.parse()?, h.parse()?)
        }
        None => (1600u32, 1000u32),
    };

    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = pollster::block_on(instance.request_adapter(&Default::default()))
        .context("no GPU adapter")?;
    let (device, queue) = pollster::block_on(adapter.request_device(&Default::default()))?;
    let gpu = GpuContext::new(Arc::new(device), Arc::new(queue));
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let mut renderer = WgpuRenderer::with_custom(&gpu, format, VectorRenderer::new(&gpu, format))?;

    let mut ui = Ui::default();
    ui.set_shared_text_measure(renderer.text_measure());
    ui.theme = aqua::theme();
    ui.style = aqua::style();
    let page = Area::begin(
        &mut ui,
        Input {
            viewport: Some(Rect::new(0.0, 0.0, width as f32, height as f32)),
            // The pointer rests on the second menu button, to show it hovered.
            pointer: Some(Point::new(250.0, 418.0)),
            ..Default::default()
        },
    );
    gallery(&mut ui, page, time);
    let commands = ui.end().to_vec();

    let target = renderer.create_texture(width, height)?;
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    renderer.render(
        &mut WgpuFrame {
            encoder: &mut encoder,
            target: TextureTarget::from_texture2d(&target)?,
            clear: Some(wgpu::Color {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 1.0,
            }),
        },
        &commands,
    )?;

    // Read the pixels back: rows are padded to 256 bytes.
    let row_bytes = width as usize * 4;
    let pitch = row_bytes.div_ceil(256) * 256;
    let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("aqua gallery"),
        size: (pitch * height as usize) as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    encoder.copy_texture_to_buffer(
        target
            .texture
            .as_ref()
            .context("gallery texture")?
            .as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(pitch as u32),
                rows_per_image: Some(height),
            },
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
    gpu.queue.submit([encoder.finish()]);
    let (tx, rx) = std::sync::mpsc::channel();
    buffer.slice(..).map_async(wgpu::MapMode::Read, move |r| {
        let _ = tx.send(r);
    });
    gpu.device.poll(wgpu::PollType::wait_indefinitely())?;
    rx.recv()??;
    let mapped = buffer.slice(..).get_mapped_range()?;
    let data: Vec<u8> = mapped
        .chunks(pitch)
        .flat_map(|row| row[..row_bytes].iter().copied())
        .collect();
    let file = std::fs::File::create(&path).with_context(|| format!("creating {path}"))?;
    let mut png = png::Encoder::new(file, width, height);
    png.set_color(png::ColorType::Rgba);
    png.set_depth(png::BitDepth::Eight);
    png.write_header()?.write_image_data(&data)?;
    println!("Wrote {path} ({} commands)", commands.len());
    Ok(())
}
