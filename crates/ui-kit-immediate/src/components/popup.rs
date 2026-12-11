//! Drawing things that float over the page, in room [`Area::float`] gave.
use super::card::paint_popup_surface;
use crate::{Area, Insets, Key, Layer, Placement, Ui};
use ui_kit_core::Rect;

/// How far a popup keeps from the viewport's edges.
pub const MARGIN: f32 = 12.0;

/// The room round a popup's surface its shadow falls in, inside the area
/// the popup is given.
pub const SHADOW: Insets = Insets::new(6.0, 2.0, 6.0, 10.0);

/// Room floated for a popup whose surface is `width` by `height`, `gap`
/// from `anchor` on `placement`'s side: as much again as its shadow takes.
pub(crate) fn float(
    handle: &Area,
    layer: Layer,
    anchor: Rect,
    width: f32,
    height: f32,
    placement: Placement,
    gap: f32,
) -> Area {
    handle.float_on(
        layer,
        anchor,
        width + SHADOW.horizontal(),
        height + SHADOW.vertical(),
        placement,
        gap,
    )
}

/// Draw a popup in `area` -- room [`Area::float`] gave, over the page on
/// its layer -- on a surface inside its shadow, taking the pointer from what
/// is under it; `body` is given the surface, to cut what's on it from.
pub fn show<R>(ui: &mut Ui, area: Area, body: impl FnOnce(&mut Ui, Area) -> R) -> R {
    let surface = area.rect().inset_by(SHADOW);
    area.canvas(ui, |ui, rect| {
        ui.reserve(ui.layer(), rect);
        paint_popup_surface(ui, surface, 12.0);
    });
    body(ui, area.inset(SHADOW))
}

/// Whether the pointer was pressed outside all of `areas`, or Escape was
/// pressed: what dismisses a popup.
pub fn dismissed(ui: &mut Ui, areas: &[Rect]) -> bool {
    let outside = ui.pressed()
        && ui
            .input()
            .pointer
            .is_some_and(|pt| !areas.iter().any(|area| area.contains(pt)));
    outside || ui.consume_key(Key::Escape)
}
