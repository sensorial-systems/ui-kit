//! The Aqua look for UI Kit: mid-2000s Mac OS X Aqua and Frutiger Aero.
//! Glossy gel buttons full of light, frosted sky-tinted glass, bubbles,
//! glints and glossy gauges, saturated blues and greens.
//!
//! Everything is drawn with the stock immediate-mode [`Ui`](ui_kit_immediate::Ui): shapes and
//! gradients as vector meshes coloured per vertex ([`Mesh`], drawn by
//! `ui_kit_wgpu::VectorRenderer`), blur with `Material::Glass`, shadows with
//! `Ui::shadow_box`, text with labels. No renderer of its own, so any host
//! that draws vector meshes draws this look:
//!
//! ```ignore
//! let renderer = WgpuRenderer::with_custom(&gpu, format, VectorRenderer::new(&gpu, format))?;
//! ui.theme = ui_kit_aqua::theme();
//! ui.style = ui_kit_aqua::style(); // the raw controls (`ui.button`, `slider`..) read `ui.style`
//! ui.begin(input);
//! aqua::aero_backdrop(&mut ui, screen, time);
//! aqua::GlossyText::new("AQUA RUSH", 72.0).italic(true).show(&mut ui, title);
//! if aqua::GelButton::new("RACE").gel(Gel::LIME).show(&mut ui, "race", button).clicked { .. }
//! aqua::GlassPanel::dark().show(&mut ui, hud);
//! aqua::Dial::new(120.0).unit("KM/H").show(&mut ui, dial, speed);
//! aqua::pips(&mut ui, pips_rect, 5, power, Gel::LIME);
//! ```
//!
//! - [`theme`], [`palette`] and [`style`]: the stock widgets in the look.
//! - [`Gel`]: the tints, each a deep, base and glow shade.
//! - [`gel_button`] / [`GelButton`], [`pill`] / [`Pill`], [`orb`].
//! - [`glass_panel`] / [`GlassPanel`].
//! - [`glossy_text`] / [`GlossyText`]: gradient-filled, outlined, glowing.
//! - [`meter`] / [`Meter`], [`pips`] / [`Pips`], [`dial`] / [`Dial`].
//! - [`bubble`], [`bubbles`] / [`Bubbles`] (animated), [`glint`].
//! - [`gradient_rect`], [`radial_gradient`]: multi-stop gradients, any
//!   angle, rounded corners.
//! - [`aero_backdrop`]: the sky, lagoon and light-ribbon wallpaper.

mod backdrop;
mod bubbles;
pub mod color;
mod gauges;
mod gel;
mod glass;
mod gradient;
pub mod mesh;
mod text;

pub use backdrop::aero_backdrop;
pub use bubbles::{bokeh, bubble, bubble_mesh, bubbles, glint, glint_mesh, Bubbles};
pub use color::{
    faded, lighten, mix, palette, rgb, shade, style, theme, white, with_alpha, Gel, DEEP_SEA,
    HORIZON, LAGOON, NAVY, SHADOW, SKY, SKY_DEEP, SLATE,
};
pub use gauges::{dial, meter, pips, Dial, Meter, Pips};
pub use gel::{gel_button, gel_mesh, orb, orb_mesh, paint_gel, pill, GelButton, GelLook, Pill};
pub use glass::{glass_panel, GlassPanel};
pub use gradient::{
    gradient_line, gradient_mesh, gradient_rect, gradient_rect_radii, radial_gradient,
};
pub use mesh::{Mesh, Stop};
pub use text::{glossy_text, GlossyText};
