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
use ui_kit_immediate::{Input, Ui};
use ui_kit_wgpu::{GpuContext, TextureTarget, VectorRenderer, WgpuFrame, WgpuRenderer};

/// Draw the gallery into `ui`, `width` by `height`, at `time` seconds.
fn gallery(ui: &mut Ui, width: f32, height: f32, time: f32) {
    let screen = Rect::new(0.0, 0.0, width, height);
    aqua::aero_backdrop(ui, screen, time);
    Bubbles::new(26)
        .seed(7)
        .sizes(5.0, 34.0)
        .show(ui, screen, time);

    // The logo.
    GlossyText::new("AQUA RUSH", 104.0)
        .italic(true)
        .letter_spacing(0.02)
        .show(ui, Rect::new(0.0, 22.0, width, 150.0));
    let tag = Pill::new("CORAL LAGOON  ·  3 LAPS")
        .gel(Gel::TURQUOISE)
        .font_size(17.0);
    let tag_width = tag.width(ui, 34.0).max(260.0);
    tag.show(
        ui,
        Rect::new((width - tag_width) * 0.5, 166.0, tag_width, 34.0),
    );
    aqua::glint(ui, Point::new(width * 0.5 + 318.0, 64.0), 70.0, 1.0);
    aqua::glint(ui, Point::new(width * 0.5 - 290.0, 128.0), 44.0, 0.8);

    // The menu: gel buttons on a pale glass pane.
    let menu = Rect::new(60.0, 240.0, 380.0, 470.0);
    GlassPanel::new().radius(22.0).show(ui, menu);
    GlossyText::new("MAIN MENU", 26.0)
        .gel(Gel::AQUA)
        .glow(None)
        .outline(Some((aqua::NAVY, 1.5)))
        .show(ui, Rect::new(menu.x, menu.y + 14.0, menu.width, 40.0));
    let items = [
        ("CHAMPIONSHIP", Gel::LIME, true),
        ("TIME TRIAL", Gel::AQUA, false),
        ("FREE RIDE", Gel::TURQUOISE, false),
        ("OPTIONS", Gel::PEARL, false),
    ];
    for (i, (label, gel, selected)) in items.into_iter().enumerate() {
        let rect = Rect::new(
            menu.x + 40.0,
            menu.y + 76.0 + i as f32 * 74.0,
            menu.width - 80.0,
            52.0,
        );
        GelButton::new(label)
            .gel(gel)
            .selected(selected)
            .show(ui, label, rect);
    }
    // States: normal, hover, pressed, disabled.
    let states = [
        ("", 0.0, 0.0, true),
        ("", 1.0, 0.0, true),
        ("", 0.0, 1.0, true),
        ("", 0.0, 0.0, false),
    ];
    let names = ["normal", "hover", "pressed", "disabled"];
    for (i, (_, hover, press, enabled)) in states.into_iter().enumerate() {
        let w = (menu.width - 80.0 - 3.0 * 10.0) / 4.0;
        let rect = Rect::new(
            menu.x + 40.0 + i as f32 * (w + 10.0),
            menu.y + 382.0,
            w,
            30.0,
        );
        let gel = if enabled {
            Gel::ORANGE
        } else {
            Gel::ORANGE.disabled()
        };
        aqua::paint_gel(
            ui,
            rect,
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
            .show(
                ui,
                Rect::new(rect.x, rect.bottom() + 4.0, rect.width, 18.0),
                names[i],
            );
    }

    // The race HUD on dark glass.
    let hud = Rect::new(480.0, 240.0, 560.0, 300.0);
    GlassPanel::dark().radius(20.0).show(ui, hud);
    Pill::new("1st")
        .gel(Gel::SUNSHINE)
        .font_size(26.0)
        .glow(0.6)
        .show(ui, Rect::new(hud.x + 24.0, hud.y + 22.0, 92.0, 46.0));
    Pill::new("LAP 2/3")
        .gel(Gel::AQUA)
        .show(ui, Rect::new(hud.x + 132.0, hud.y + 28.0, 120.0, 34.0));
    Pill::new("1:42.18")
        .gel(Gel::GRAPHITE)
        .show(ui, Rect::new(hud.x + 266.0, hud.y + 28.0, 130.0, 34.0));
    GlossyText::new("MISS!", 54.0)
        .gel(Gel::CHERRY)
        .italic(true)
        .glow(Some(([1.0, 0.5, 0.4, 0.6], 10.0)))
        .outline(Some(([0.35, 0.0, 0.03, 1.0], 2.5)))
        .show(ui, Rect::new(hud.x + 380.0, hud.y + 10.0, 180.0, 76.0));
    let caption = |ui: &mut Ui, rect: Rect, text: &str| {
        Label::new()
            .size(13.0)
            .weight(700)
            .color([0.75, 0.93, 1.0, 1.0])
            .show(ui, rect, text);
    };
    caption(
        ui,
        Rect::new(hud.x + 28.0, hud.y + 92.0, 200.0, 20.0),
        "POWER",
    );
    Pips::new(5)
        .gel(Gel::LIME)
        .show(ui, Rect::new(hud.x + 24.0, hud.y + 116.0, 250.0, 40.0), 3.6);
    caption(
        ui,
        Rect::new(hud.x + 300.0, hud.y + 92.0, 200.0, 20.0),
        "BUOYS",
    );
    Pips::new(5).gel(Gel::CHERRY).gap(0.25).show(
        ui,
        Rect::new(hud.x + 296.0, hud.y + 120.0, 160.0, 32.0),
        2.0,
    );
    caption(
        ui,
        Rect::new(hud.x + 28.0, hud.y + 172.0, 200.0, 20.0),
        "BOOST",
    );
    Meter::new().gel(Gel::LIME).segments(10).show(
        ui,
        Rect::new(hud.x + 24.0, hud.y + 196.0, 510.0, 28.0),
        0.72,
    );
    caption(
        ui,
        Rect::new(hud.x + 28.0, hud.y + 234.0, 200.0, 20.0),
        "HULL",
    );
    Meter::new().gel(Gel::ORANGE).show(
        ui,
        Rect::new(hud.x + 24.0, hud.y + 258.0, 510.0, 20.0),
        0.38,
    );

    // The speedometer.
    Dial::new(120.0)
        .unit("KM/H")
        .ticks(20.0, 4)
        .redline(100.0)
        .show(ui, Rect::new(1080.0, 220.0, 470.0, 470.0), 87.0);

    // Gradients, orbs, bubbles and glints.
    let row = Rect::new(480.0, 570.0, 560.0, 140.0);
    GlassPanel::new().radius(18.0).show(ui, row);
    let swatches = [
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
    for (i, (angle, stops)) in swatches.iter().enumerate() {
        let r = Rect::new(row.x + 22.0 + i as f32 * 74.0, row.y + 22.0, 62.0, 96.0);
        aqua::gradient_rect(ui, r, 14.0, *angle, stops);
    }
    let orbs = [
        Gel::AQUA,
        Gel::LIME,
        Gel::SUNSHINE,
        Gel::ORANGE,
        Gel::CHERRY,
        Gel::GRAPE,
    ];
    for (i, gel) in orbs.into_iter().enumerate() {
        let x = row.x + 338.0 + (i % 3) as f32 * 64.0;
        let y = row.y + 42.0 + (i / 3) as f32 * 56.0;
        aqua::orb(ui, Point::new(x, y), 22.0, gel, 1.0);
    }
    aqua::bubble(ui, Point::new(1180.0, 790.0), 70.0, [0.8, 0.96, 1.0, 1.0]);
    aqua::bubble(ui, Point::new(1290.0, 720.0), 34.0, [0.8, 0.96, 1.0, 1.0]);
    aqua::bubble(ui, Point::new(1360.0, 820.0), 48.0, [0.85, 1.0, 0.9, 1.0]);
    aqua::glint(ui, Point::new(1155.0, 742.0), 54.0, 1.0);

    // The stock widgets under the Aqua theme.
    let stock = Rect::new(60.0, 740.0, 980.0, 200.0);
    GlassPanel::new().radius(20.0).show(ui, stock);
    ui.heading(
        Rect::new(stock.x + 24.0, stock.y + 14.0, 400.0, 28.0),
        "Stock widgets, aqua::theme()",
    );
    ui.button_variant(
        "stock-primary",
        Rect::new(stock.x + 24.0, stock.y + 56.0, 150.0, 34.0),
        "Primary",
        ui_kit_immediate::Variant::Primary,
    );
    ui.button_variant(
        "stock-normal",
        Rect::new(stock.x + 188.0, stock.y + 56.0, 150.0, 34.0),
        "Normal",
        ui_kit_immediate::Variant::Normal,
    );
    ui.button_variant(
        "stock-danger",
        Rect::new(stock.x + 352.0, stock.y + 56.0, 150.0, 34.0),
        "Quit",
        ui_kit_immediate::Variant::Danger,
    );
    let mut on = true;
    ui.checkbox(
        "stock-check",
        Rect::new(stock.x + 630.0, stock.y + 108.0, 160.0, 34.0),
        "Rumble",
        &mut on,
    );
    let mut volume = 0.65;
    ui.slider(
        "stock-slider",
        Rect::new(stock.x + 24.0, stock.y + 108.0, 314.0, 34.0),
        "Engine",
        &mut volume,
    );
    ui.progress(
        Rect::new(stock.x + 352.0, stock.y + 108.0, 260.0, 34.0),
        0.4,
    );
    let mut name = String::from("Ryota");
    ui.text_input(
        "stock-name",
        Rect::new(stock.x + 516.0, stock.y + 56.0, 300.0, 34.0),
        &mut name,
    );
    Label::new().size(14.0).color(aqua::NAVY).show(
        ui,
        Rect::new(stock.x + 24.0, stock.y + 156.0, 900.0, 24.0),
        "Panels, cards and popups are frosted glass; buttons are capsules; tooltips are pale yellow.",
    );
    GelButton::new("GO!").gel(Gel::LIME).font_size(30.0).show(
        ui,
        "go",
        Rect::new(1180.0, 880.0, 360.0, 76.0),
    );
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
    ui.begin(Input {
        viewport: Some(Rect::new(0.0, 0.0, width as f32, height as f32)),
        // The pointer rests on the second menu button, to show it hovered.
        pointer: Some(Point::new(250.0, 418.0)),
        ..Default::default()
    });
    gallery(&mut ui, width as f32, height as f32, time);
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
