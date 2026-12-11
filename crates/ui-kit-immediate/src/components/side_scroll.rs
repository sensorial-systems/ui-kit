//! Sideways scrolling, for content wider than the view it shows in -- a
//! board's columns, a tree's levels -- that would otherwise be squeezed
//! until what's in it can't be read: a drag on the content's empty parts
//! (a finger, or the mouse), the wheel sideways, and a scrollbar under it.
use super::card::fill_box;
use super::theme::with_alpha;
use crate::{Area, Axis, Side, Ui};
use ui_kit_core::Rect;

/// How thick the scrollbar is, and how far it keeps from the view.
const BAR: f32 = 6.0;
const BAR_GAP: f32 = 8.0;

/// One view's sideways scroll; see the module.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct SideScroll {
    /// How far the content is scrolled.
    pub offset: f32,
    /// A drag under way -- of the content or of the scrollbar's thumb:
    /// where the pointer was pressed, the offset then, and how far the
    /// content moves for each pixel the pointer does.
    pan: Option<(f32, f32, f32)>,
}

impl SideScroll {
    /// How much taller a view is for its scrollbar, if it scrolls.
    pub(crate) fn bar_room(scrolls: bool) -> f32 {
        if scrolls {
            BAR + BAR_GAP
        } else {
            0.0
        }
    }

    /// The scrollbar's room, cut from the bottom of `area`.
    pub(crate) fn take_bar(area: &mut Area) -> Option<Area> {
        area.take(Side::Bottom, BAR, BAR_GAP)
    }

    /// Before the content is drawn: follow a drag under way and the wheel
    /// over `view`, kept within `content`'s width.
    pub(crate) fn follow(&mut self, ui: &Ui, view: Rect, content: f32) {
        let input = ui.input();
        match (self.pan, input.pointer, input.down) {
            (Some((from, start, rate)), Some(pt), true) => {
                self.offset = start + (pt.x - from) * rate;
            }
            (_, _, false) => self.pan = None,
            _ => {}
        }
        if input.pointer.is_some_and(|pt| view.contains(pt)) {
            self.offset += input.scroll.x;
        }
        self.keep(view, content);
    }

    /// Scroll `by`, as a dragged card held near a side does.
    pub(crate) fn nudge(&mut self, by: f32, view: Rect, content: f32) {
        self.offset += by;
        self.keep(view, content);
    }

    fn keep(&mut self, view: Rect, content: f32) {
        self.offset = self.offset.clamp(0.0, (content - view.width).max(0.0));
    }

    /// Where the content lies, `content` wide, in `view`.
    pub(crate) fn content(&self, view: &Area, content: f32) -> Area {
        view.scrolled(Axis::Horizontal, content, self.offset)
    }

    /// After the content is drawn, so what's in it takes presses first: a
    /// drag on the rest of `view` scrolls it, unless something in it is
    /// `held` (being dragged); and the scrollbar, in `bar`.
    pub(crate) fn finish(
        &mut self,
        ui: &mut Ui,
        id: &str,
        view: &Area,
        bar: Area,
        content: f32,
        held: bool,
    ) {
        let pointer = ui.input().pointer;
        let pan = view.canvas(ui, |ui, rect| ui.interact(&format!("{id}-pan"), rect));
        if pan.active && self.pan.is_none() && !held {
            if let Some(pt) = pointer {
                self.pan = Some((pt.x, self.offset, -1.0));
            }
        }
        let view = view.rect();
        bar.show(ui, |ui, bar| {
            let most = (content - view.width).max(0.0);
            let thumb_width = (bar.width * view.width / content.max(1.0))
                .max(24.0)
                .min(bar.width);
            let travel = (bar.width - thumb_width).max(1.0);
            let before = travel * self.offset / most.max(1.0);
            let thumb = bar.split_left(before, 0.0).1.split_left(thumb_width, 0.0).0;
            let grab = ui.interact(&format!("{id}-scrollbar"), bar);
            if grab.active && self.pan.is_none() {
                if let Some(pt) = pointer {
                    // Pressed off the thumb, the thumb comes to the pointer.
                    if !thumb.contains(pt) {
                        let at = (pt.x - bar.x - thumb_width * 0.5).clamp(0.0, travel);
                        self.offset = at / travel * most;
                    }
                    self.pan = Some((pt.x, self.offset, most / travel));
                }
            }
            let p = ui.theme.palette;
            fill_box(ui, bar, with_alpha(p.border, 0.5), [0.0; 4], BAR * 0.5);
            let color = if grab.hovered || grab.active {
                p.accent
            } else {
                p.muted
            };
            fill_box(ui, thumb, with_alpha(color, 0.7), [0.0; 4], BAR * 0.5);
        });
    }

    /// Whether a drag of the content or the scrollbar is under way.
    #[cfg(test)]
    pub(crate) fn panning(&self) -> bool {
        self.pan.is_some()
    }
}
