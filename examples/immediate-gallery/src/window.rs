use anyhow::Result;
use immediate_gallery::Gallery;
use std::sync::Arc;
use ui_kit_app::{App, AppConfig, Fonts, FrameContext};
use ui_kit_core::Point;
use ui_kit_immediate::composition::UiRenderer;
use ui_kit_immediate::{DrawCommand, Input};
use ui_kit_sensorial::SensorialRenderer;
use ui_kit_wgpu::{GpuContext, TextureTarget, VectorRenderer, WgpuFrame, WgpuRenderer};

struct GalleryApp {
    gallery: Gallery,
}

impl App for GalleryApp {
    fn frame(&mut self, ctx: &FrameContext) -> Vec<DrawCommand> {
        self.gallery.shift = ctx.input.extend_selection;
        self.gallery.scale = ctx.scale;
        self.gallery
            .frame(ctx.input.clone(), ctx.width, ctx.height, ctx.elapsed)
    }

    fn on_scroll(&mut self, delta: f32) {
        self.gallery.scroll_by(delta);
    }

    fn on_focus_lost(&mut self) {
        self.gallery.cancel_drag();
    }

    fn fonts_ready(&mut self, fonts: &dyn Fonts) {
        // Sensorial's face, when the gallery opens in its look.
        if self.gallery.sensorial {
            fonts.load_font(ui_kit_sensorial::FONT.to_vec());
            fonts.prefer_family(
                ui_kit_immediate::FontFamily::SansSerif,
                &ui_kit_sensorial::FAMILIES,
            );
        }
    }
}

pub fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if let Some(index) = args.iter().position(|a| a == "--snapshot") {
        return snapshot(
            args.get(index + 1)
                .ok_or_else(|| anyhow::anyhow!("--snapshot requires a PNG path"))?,
            &args,
        );
    }

    let mut gallery = Gallery::default();
    gallery.sensorial = args.iter().any(|a| a == "--sensorial");
    gallery.dark = gallery.sensorial || args.iter().any(|a| a == "--dark");
    let atmosphere = gallery.atmosphere.clone();
    let bg = gallery.background();
    let config = AppConfig::new("UI Kit Component Gallery — Immediate / wgpu")
        .with_size(1200.0, 850.0)
        .with_background([bg.r as f32, bg.g as f32, bg.b as f32, bg.a as f32]);

    ui_kit_app::run_with_custom(GalleryApp { gallery }, config, move |gpu, format| {
        (
            SensorialRenderer::new(gpu, atmosphere),
            VectorRenderer::new(gpu, format),
        )
    })
}

fn snapshot(path: &str, args: &[String]) -> Result<()> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = pollster::block_on(instance.request_adapter(&Default::default()))?;
    let (device, queue) = pollster::block_on(adapter.request_device(&Default::default()))?;
    let gpu = GpuContext::new(Arc::new(device), Arc::new(queue));
    // `--size 360x800` captures it that large: a phone, a tablet.
    let (width, height) = match args.iter().position(|a| a == "--size") {
        Some(i) => {
            let size = args
                .get(i + 1)
                .ok_or_else(|| anyhow::anyhow!("missing size"))?;
            let (w, h) = size
                .split_once('x')
                .ok_or_else(|| anyhow::anyhow!("size is WIDTHxHEIGHT: {size}"))?;
            (w.parse::<u32>()?, h.parse::<u32>()?)
        }
        None => (1200, 850),
    };
    let (w, h) = (width as f32, height as f32);
    let mut gallery = Gallery::default();
    let mut renderer = WgpuRenderer::with_custom(
        &gpu,
        wgpu::TextureFormat::Rgba8Unorm,
        (
            SensorialRenderer::new(&gpu, gallery.atmosphere.clone()),
            VectorRenderer::new(&gpu, wgpu::TextureFormat::Rgba8Unorm),
        ),
    )?;
    gallery.sensorial = args.iter().any(|a| a == "--sensorial");
    if gallery.sensorial {
        renderer.load_font(ui_kit_sensorial::FONT.to_vec());
        renderer.prefer_family(
            ui_kit_immediate::FontFamily::SansSerif,
            &ui_kit_sensorial::FAMILIES,
        );
    }
    let measure = renderer.text_measurer();
    gallery.set_text_measure(move |text, style| measure.width(text, style));
    gallery.dark = gallery.sensorial || args.iter().any(|a| a == "--dark");
    gallery.frame(Input::default(), w, h, 0.0);
    if let Some(i) = args.iter().position(|a| a == "--scroll") {
        gallery.scroll_by(
            args.get(i + 1)
                .ok_or_else(|| anyhow::anyhow!("missing scroll value"))?
                .parse()?,
        );
    }
    if let Some(i) = args.iter().position(|a| a == "--section") {
        let section = args
            .get(i + 1)
            .ok_or_else(|| anyhow::anyhow!("missing section name"))?;
        gallery.scroll = *gallery
            .section_positions
            .get(section)
            .ok_or_else(|| anyhow::anyhow!("unknown section: {section}"))?;
    }
    // Drive the same input path as the window for reproducible component captures.
    let at = |pointer: Point, down: bool| Input {
        pointer: Some(pointer),
        down,
        ..Default::default()
    };
    for pair in args.windows(2).filter(|pair| pair[0] == "--click") {
        let pointer = locate(&mut gallery, &pair[1])?;
        gallery.frame(at(pointer, true), w, h, 0.0);
        gallery.frame(at(pointer, false), w, h, 0.0);
    }
    // `--drag FROM TO` presses on FROM and holds it over TO for the capture.
    let mut held = Input::default();
    for triple in args.windows(3).filter(|triple| triple[0] == "--drag") {
        let from = locate(&mut gallery, &triple[1])?;
        let to = locate(&mut gallery, &triple[2])?;
        gallery.frame(at(from, false), w, h, 0.0);
        gallery.frame(at(from, true), w, h, 0.0);
        held = at(Point::new(to.x, to.y + 40.0), true);
        gallery.frame(held.clone(), w, h, 0.0);
    }
    let commands = gallery.frame(held, w, h, 0.0);
    let target = renderer.create_texture(width, height)?;
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    renderer.render(
        &mut WgpuFrame {
            encoder: &mut encoder,
            target: TextureTarget::from_texture2d(&target)?,
            clear: Some(gallery.background()),
        },
        &commands,
    )?;
    let pitch = (width as u64 * 4).div_ceil(256) * 256;
    let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: pitch * height as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    encoder.copy_texture_to_buffer(
        target.texture.as_ref().unwrap().as_image_copy(),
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
        .chunks(pitch as usize)
        .flat_map(|row| row[..width as usize * 4].iter().copied())
        .collect();
    let mut png = png::Encoder::new(std::fs::File::create(path)?, width, height);
    png.set_color(png::ColorType::Rgba);
    png.set_depth(png::BitDepth::Eight);
    png.write_header()?.write_image_data(&data)?;
    println!("Wrote {path}");
    Ok(())
}

/// The middle of the topmost control showing `text`, scrolled into view.
fn locate(gallery: &mut Gallery, text: &str) -> Result<Point> {
    let find = |commands: &[ui_kit_immediate::DrawCommand]| {
        commands
            .iter()
            .rev()
            .find(|c| c.text == text)
            .or_else(|| commands.iter().rev().find(|c| c.text.starts_with(text)))
            .map(|c| c.rect)
    };
    let commands = gallery.frame(Input::default(), 1200.0, 850.0, 0.0);
    let rect = find(&commands).ok_or_else(|| anyhow::anyhow!("control not found: {text}"))?;
    if rect.y < 0.0 || rect.y + rect.height > 850.0 {
        gallery.scroll_by(rect.y - 200.0);
    }
    let commands = gallery.frame(Input::default(), 1200.0, 850.0, 0.0);
    let rect = find(&commands).ok_or_else(|| anyhow::anyhow!("control not found: {text}"))?;
    Ok(Point::new(
        rect.x + rect.width * 0.5,
        rect.y + rect.height * 0.5,
    ))
}
