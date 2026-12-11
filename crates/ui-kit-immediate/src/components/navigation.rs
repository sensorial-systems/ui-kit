//! Getting around an application: a sidebar of sections.
use super::card::fill_box;
use super::feedback::{Badge, StatusVariant};
use super::theme::with_alpha;
use super::Label;
use crate::icon::Icon;
use crate::{Area, CursorIcon, Insets, Side, Ui};
use ui_kit_core::Color;

/// One entry of a [`Sidebar`].
#[derive(Clone, Debug, PartialEq)]
pub struct SidebarItem {
    pub label: String,
    pub icon: Option<Icon>,
    /// A short figure shown at the trailing end, as a count of things waiting.
    pub badge: Option<String>,
    pub badge_color: Option<Color>,
}

impl SidebarItem {
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            icon: None,
            badge: None,
            badge_color: None,
        }
    }

    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn badge(mut self, badge: impl Into<String>) -> Self {
        self.badge = Some(badge.into());
        self
    }

    pub fn badge_color(mut self, color: Color) -> Self {
        self.badge_color = Some(color);
        self
    }
}

/// A column of sections, one of them chosen, with a highlight that slides
/// between them.
///
/// Narrower than [`Sidebar::COLLAPSE_WIDTH`], it shows only the icons.
#[derive(Clone, Debug, PartialEq)]
pub struct Sidebar<'a> {
    items: &'a [SidebarItem],
    row_height: f32,
    gap: f32,
}

impl<'a> Sidebar<'a> {
    /// Below this width the labels are dropped and the icons centred.
    pub const COLLAPSE_WIDTH: f32 = 120.0;

    pub fn new(items: &'a [SidebarItem]) -> Self {
        Self {
            items,
            row_height: 40.0,
            gap: 4.0,
        }
    }

    pub fn rows(mut self, row_height: f32, gap: f32) -> Self {
        self.row_height = row_height;
        self.gap = gap;
        self
    }

    /// How tall the items are together.
    pub fn height(&self) -> f32 {
        let n = self.items.len() as f32;
        n * self.row_height + (n - 1.0).max(0.0) * self.gap
    }

    /// Draw the items down from the top of `area`. Returns whether
    /// `selected` changed.
    pub fn show(&self, ui: &mut Ui, id: &str, area: Area, selected: &mut usize) -> bool {
        let p = ui.theme.palette;
        let collapsed = area.width() < Self::COLLAPSE_WIDTH;
        // The highlight follows the chosen row rather than jumping to it:
        // under the rows, along the sidebar.
        let (row_height, gap) = (self.row_height, self.gap);
        let chosen_at = (*selected < self.items.len()).then_some(*selected);
        area.canvas(ui, |ui, rect| {
            let Some(index) = chosen_at else {
                return;
            };
            let top = rect.y + index as f32 * (row_height + gap);
            let y = ui.animate(&format!("{id}.highlight"), top, 0.18);
            let highlight = rect
                .split_top(y - rect.y + row_height, 0.0)
                .0
                .split_bottom(row_height, 0.0)
                .1;
            fill_box(
                ui,
                highlight,
                with_alpha(p.accent, 0.16),
                with_alpha(p.accent, 0.35),
                10.0,
            );
            let bar = highlight
                .split_left(3.0, 0.0)
                .0
                .inset_by(Insets::symmetric(0.0, 10.0));
            fill_box(ui, bar, p.accent, [0.0; 4], 1.5);
        });
        let mut rows = area;
        let mut changed = false;
        for (index, item) in self.items.iter().enumerate() {
            let row = rows.take_at_most(Side::Top, self.row_height, self.gap);
            let item_id = format!("{id}.{index}");
            let was = *selected == index;
            let response = row.canvas(ui, |ui, rect| {
                let response = ui.interact(&item_id, rect);
                if response.hovered && !was {
                    fill_box(ui, rect, with_alpha(p.text, 0.05), [0.0; 4], 10.0);
                }
                response
            });
            if response.hovered {
                ui.set_cursor(CursorIcon::Pointer);
            }
            if response.clicked && *selected != index {
                *selected = index;
                changed = true;
            }
            if collapsed {
                ui.tooltip(&item_id, &item.label);
            }
            let chosen = *selected == index;
            let color = if chosen { p.text } else { p.muted };
            if collapsed {
                if let Some(icon) = item.icon {
                    row.show(ui, |ui, rect| icon.paint(ui, rect.centered(20.0, 20.0), color));
                }
                continue;
            }
            let mut rest = row.inset(Insets::symmetric(14.0, 0.0));
            let icon_area = rest.take_at_most(Side::Left, 20.0, 12.0);
            if let Some(icon) = item.icon {
                icon_area.show(ui, |ui, rect| {
                    icon.paint(ui, rect.center_vertically(20.0), color)
                });
            }
            if let Some(badge) = &item.badge {
                let b = Badge::new(StatusVariant::Info).color(item.badge_color.unwrap_or(p.accent));
                let width = b.width(ui, badge).max(26.0);
                let slot = rest.take_at_most(Side::Right, width, 8.0);
                b.show(ui, slot.middle_band(22.0), badge);
            }
            Label::new()
                .size(14.0)
                .weight(if chosen { 600 } else { 500 })
                .color(color)
                .show(ui, rest, &item.label);
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Harness;
    use ui_kit_core::Rect;

    #[test]
    fn clicking_an_item_selects_it() {
        let items = vec![
            SidebarItem::new("Overview").icon(Icon::Gauge),
            SidebarItem::new("Tasks").icon(Icon::Activity).badge("3"),
        ];
        let mut selected = 0;
        let mut harness = Harness::new(Rect::new(0.0, 0.0, 240.0, 400.0));
        let mut view = |ui: &mut Ui| {
            let page = Area::root(Rect::new(0.0, 0.0, 220.0, 200.0));
            Sidebar::new(&items).show(ui, "nav", page, &mut selected);
        };
        // The harness finds a control where the last frame drew it.
        harness.run(&mut view);
        let clicked = harness.click("nav.1", &mut view);
        assert!(clicked);
        assert_eq!(selected, 1);
    }
}
