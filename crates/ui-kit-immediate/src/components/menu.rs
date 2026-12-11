//! Menus: a bar or list of items whose children open as cascading popups,
//! and a [`Select`](super::Select)-style dropdown of choices.
use super::button::{Button, ButtonVariant};
use super::card::{fill_box, paint_popup_surface};
use super::side_scroll::SideScroll;
use crate::icon::Icon;
use super::popup::{self, SHADOW};
use super::with_handle;
use crate::{Area, Insets, Key, Layer, Placement, Side, Ui};

/// How tall a menu bar's items are, and how far a bar's scrollbar keeps
/// from its bottom.
const BAR_HEIGHT: f32 = 38.0;
const BAR_MARGIN: f32 = 4.0;

/// An entry in a [`Menu`]: a leaf that is chosen, or a parent whose children
/// open beside it.
#[derive(Clone, Debug, PartialEq)]
pub struct MenuItem {
    pub id: String,
    pub label: String,
    pub children: Vec<MenuItem>,
}

impl MenuItem {
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            children: Vec::new(),
        }
    }

    pub fn with_children(mut self, children: Vec<MenuItem>) -> Self {
        self.children = children;
        self
    }
}

/// Which way a [`Menu`]'s top-level items run.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum MenuLayout {
    /// Side by side; children open below.
    #[default]
    Horizontal,
    /// One above the other; children open to the right.
    Vertical,
}

/// Which items of a [`Menu`] are open: the index of the open top-level item,
/// then of the open child within it, and so on.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MenuState {
    pub open: Vec<usize>,
}

impl MenuState {
    pub fn is_open(&self) -> bool {
        !self.open.is_empty()
    }

    pub fn close(&mut self) {
        self.open.clear();
    }
}

/// How tall a row is in a popup, the gap between rows, and the popup's padding.
const ROW: f32 = 34.0;
const ROW_GAP: f32 = 4.0;
const PADDING: f32 = 6.0;
/// How far a popup sits from what opened it.
const OFFSET: f32 = 4.0;

/// How tall a popup of `rows` rows is.
pub fn popup_height(rows: usize) -> f32 {
    popup_height_with(rows, ROW)
}

fn popup_height_with(rows: usize, row: f32) -> f32 {
    rows as f32 * (row + ROW_GAP) - ROW_GAP + PADDING * 2.0
}

/// The text size a popup row is made for.
const ROW_FONT: f32 = 14.0;


/// A menu bar or list whose items open their children in cascading popups.
#[derive(Clone, Debug, PartialEq)]
pub struct Menu<'a> {
    items: &'a [MenuItem],
    layout: MenuLayout,
    widths: Option<&'a [f32]>,
    popup_width: f32,
}

impl<'a> Menu<'a> {
    pub fn horizontal(items: &'a [MenuItem]) -> Self {
        Self {
            items,
            layout: MenuLayout::Horizontal,
            widths: None,
            popup_width: 240.0,
        }
    }

    pub fn vertical(items: &'a [MenuItem]) -> Self {
        Self {
            layout: MenuLayout::Vertical,
            ..Self::horizontal(items)
        }
    }

    /// Fixed widths for a horizontal menu's items; otherwise each fits its label.
    pub fn widths(mut self, widths: &'a [f32]) -> Self {
        self.widths = Some(widths);
        self
    }

    pub fn popup_width(mut self, width: f32) -> Self {
        self.popup_width = width;
        self
    }

    /// How big the bar is: its width for a horizontal menu, its height for a
    /// vertical one.
    pub fn extent(&self, ui: &Ui) -> f32 {
        match self.layout {
            MenuLayout::Horizontal => {
                (0..self.items.len())
                    .map(|i| self.item_width(ui, i))
                    .sum::<f32>()
                    + (self.items.len().saturating_sub(1)) as f32 * 6.0
            }
            // A list's rows are as tall as a bar's items, not a popup's.
            MenuLayout::Vertical => popup_height_with(self.items.len(), BAR_HEIGHT),
        }
    }

    /// How tall the menu is `width` wide: a bar too narrow for its items
    /// scrolls sideways, with a scrollbar under them.
    pub fn height(&self, ui: &Ui, width: f32) -> f32 {
        match self.layout {
            MenuLayout::Horizontal if self.extent(ui) > width + 0.5 => {
                BAR_HEIGHT + SideScroll::bar_room(true) + BAR_MARGIN
            }
            MenuLayout::Horizontal => BAR_HEIGHT,
            MenuLayout::Vertical => self.extent(ui),
        }
    }

    fn item_width(&self, ui: &Ui, index: usize) -> f32 {
        if let Some(width) = self.widths.and_then(|w| w.get(index)) {
            return *width;
        }
        let item = &self.items[index];
        let label = Button::new(&item.label).variant(ButtonVariant::Text);
        let style = label.style_for(ui, 0.0);
        ui.fit_text(&item.label, &style) + if item.children.is_empty() { 0.0 } else { 22.0 }
    }

    /// Draw the menu in `area` and its open popups over everything else.
    /// Returns the id of the leaf chosen this frame.
    pub fn show(&self, ui: &mut Ui, id: &str, area: Area, state: &mut MenuState) -> Option<String> {
        let p = ui.theme.palette;
        let (area, handle) = with_handle(area);
        let rect = area.rect();
        area.canvas(ui, |ui, rect| fill_box(ui, rect, p.surface, p.border, 8.0));
        let mut chosen = None;
        let mut hit_areas = vec![rect];
        // Where each top-level item's children open: beside it.
        let mut anchors = Vec::with_capacity(self.items.len());
        let vertical = self.layout == MenuLayout::Vertical;
        // A bar too narrow for its items scrolls sideways rather than
        // squeeze the last ones out; the scroll is kept under its id.
        let extent = self.extent(ui);
        let scrolls = !vertical && extent > rect.width + 0.5;
        let mut view = if scrolls {
            area.inset(Insets::new(0.0, 0.0, 0.0, BAR_MARGIN))
        } else {
            area
        };
        let bar = scrolls.then(|| SideScroll::take_bar(&mut view)).flatten();
        let room = view.rect();
        let content = if scrolls { extent } else { room.width };
        let key = format!("{id}-scroll");
        let mut scroll: SideScroll = ui.data(&key).unwrap_or_default();
        scroll.follow(ui, room, content);
        // A list's rows down the view; a bar's items along what scrolls
        // through it, the view kept for the scrollbar's drag.
        let (mut slots, view) = if vertical {
            (view.inset(Insets::symmetric(0.0, PADDING)), None)
        } else {
            (scroll.content(&view, content), Some(view))
        };
        for (i, item) in self.items.iter().enumerate() {
            let slot = if vertical {
                slots.take_at_most(Side::Top, BAR_HEIGHT, ROW_GAP)
            } else {
                slots.take_at_most(Side::Left, self.item_width(ui, i), 6.0)
            };
            let at = slot.rect();
            let open = state.open.first() == Some(&i);
            let mut button = Button::new(&item.label)
                .variant(if open {
                    ButtonVariant::Secondary
                } else {
                    ButtonVariant::Text
                })
                .align(if vertical {
                    ui_kit_core::TextAlign::Left
                } else {
                    ui_kit_core::TextAlign::Center
                });
            if !item.children.is_empty() {
                button = button.trailing(if vertical {
                    Icon::ChevronRight
                } else {
                    Icon::ChevronDown
                });
            }
            let response = button.show(ui, &format!("{id}-{i}"), slot);
            if response.clicked {
                if item.children.is_empty() {
                    chosen = Some(item.id.clone());
                    state.close();
                } else if open {
                    state.close();
                } else {
                    state.open = vec![i];
                }
            } else if response.hovered && state.is_open() && !open && !item.children.is_empty() {
                // Moving along an open menu bar follows the pointer.
                state.open = vec![i];
            }
            // A list's children open beside the list, their first row level
            // with the item; a bar's open under the item.
            anchors.push(if vertical {
                (
                    rect.inset_by(Insets::new(0.0, at.y - rect.y - PADDING - SHADOW.top, 0.0, 0.0))
                        .split_top(at.height, 0.0)
                        .0,
                    Placement::Right,
                )
            } else {
                (at.inset_by(Insets::new(-SHADOW.left, 0.0, 0.0, 0.0)), Placement::Below)
            });
        }
        if let (Some(bar), Some(view)) = (bar, view) {
            scroll.finish(ui, id, &view, bar, content, false);
        }
        ui.set_data(&key, scroll);

        // Each open level is a popup, floated beside what opened it; its
        // open child cascades beside it.
        let mut level: &[MenuItem] = self.items;
        let mut anchor = None;
        let mut depth = 0;
        while depth < state.open.len() {
            let index = state.open[depth];
            let Some(parent) = level.get(index) else {
                state.open.truncate(depth);
                break;
            };
            if parent.children.is_empty() {
                state.open.truncate(depth);
                break;
            }
            let Some((at, side)) = anchor.or_else(|| (depth == 0).then(|| anchors[index])) else {
                state.open.truncate(depth);
                break;
            };
            let float = popup::float(
                &handle,
                Layer(Layer::OVERLAY.0 + depth as i32),
                at,
                self.popup_width,
                popup_height(parent.children.len()),
                side,
                (OFFSET - SHADOW.top).max(0.0),
            );
            let popup = float.rect();
            hit_areas.push(popup);
            let path = state.open[..=depth]
                .iter()
                .map(|i| i.to_string())
                .collect::<Vec<_>>()
                .join("-");
            let surface = popup.inset_by(SHADOW);
            float.canvas(ui, |ui, rect| {
                ui.reserve(ui.layer(), rect);
                paint_popup_surface(ui, surface, 10.0);
            });
            let mut rows = float.inset(SHADOW).pad(PADDING);
            let mut next_anchor = None;
            for (j, child) in parent.children.iter().enumerate() {
                let slot = rows.take_at_most(Side::Top, ROW, ROW_GAP);
                let row = slot.rect();
                let open = state.open.get(depth + 1) == Some(&j);
                let mut button = Button::new(&child.label)
                    .variant(if open {
                        ButtonVariant::Secondary
                    } else {
                        ButtonVariant::Text
                    })
                    .align(ui_kit_core::TextAlign::Left);
                if !child.children.is_empty() {
                    button = button.trailing(Icon::ChevronRight);
                }
                let response = button.show(ui, &format!("{id}-{path}-{j}"), slot);
                let opens = !child.children.is_empty();
                let deeper_open = state.open.len() > depth + 1;
                if response.clicked || (opens && response.hovered && deeper_open) {
                    if opens {
                        state.open.truncate(depth + 1);
                        state.open.push(j);
                    } else if response.clicked {
                        chosen = Some(child.id.clone());
                    }
                }
                // Where this row's children open, if it is (now) the open
                // one: beside this popup, level with the row.
                if state.open.get(depth + 1) == Some(&j) {
                    next_anchor = Some((
                        popup
                            .inset_by(Insets::new(0.0, row.y - popup.y - PADDING - SHADOW.top, 0.0, 0.0))
                            .split_top(row.height, 0.0)
                            .0,
                        Placement::Right,
                    ));
                }
            }
            if chosen.is_some() {
                state.close();
                break;
            }
            level = &parent.children;
            anchor = next_anchor;
            depth += 1;
        }

        // Pressing anywhere else, or Escape, closes the menu.
        let outside = ui.pressed()
            && ui
                .input()
                .pointer
                .is_some_and(|pt| !hit_areas.iter().any(|area| area.contains(pt)));
        if state.is_open() && (outside || ui.consume_key(Key::Escape)) {
            state.close();
        }
        chosen
    }
}

/// A button showing the chosen option that opens a list of all of them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dropdown<'a> {
    options: &'a [&'a str],
    disabled: bool,
    font_size: Option<f32>,
    searchable: bool,
}

/// Whether `option` is one a search for `query` finds: every word of the
/// query is in it, ignoring case. An empty query finds everything.
pub fn search_matches(option: &str, query: &str) -> bool {
    let option = option.to_lowercase();
    query.to_lowercase().split_whitespace().all(|word| option.contains(word))
}

impl<'a> Dropdown<'a> {
    pub fn new(options: &'a [&'a str]) -> Self {
        Self {
            options,
            disabled: false,
            font_size: None,
            searchable: false,
        }
    }

    /// A search field at the top of the list: typing narrows the options to
    /// those with every word typed ([`search_matches`]), and Enter picks the
    /// first of them. It is focused, and empty, each time the list opens.
    pub fn searchable(mut self, searchable: bool) -> Self {
        self.searchable = searchable;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// The size of the options' text, closed and in the list; the list's
    /// rows grow with it.
    pub fn font_size(mut self, size: f32) -> Self {
        self.font_size = Some(size);
        self
    }

    /// Draw the dropdown in `area`, its list floated under it while open;
    /// `changed` means `selected` was changed.
    pub fn show(&self, ui: &mut Ui, id: &str, area: Area, selected: &mut usize) -> crate::Response {
        let (area, handle) = with_handle(area);
        let rect = area.rect();
        let label = self.options.get(*selected).copied().unwrap_or("");
        let select = super::Select::new(label).disabled(self.disabled);
        let mut response = match self.font_size {
            Some(size) => select.font_size(size),
            None => select,
        }
        .show(ui, id, area);
        let row = ROW * (self.font_size.unwrap_or(ROW_FONT) / ROW_FONT).max(1.0);
        let popup_id = format!("{id}-options");
        let search_id = format!("{id}-search");
        if response.clicked {
            ui.toggle_popup(&popup_id);
            if self.searchable && ui.is_popup_open(&popup_id) {
                ui.remove_data(&search_id);
                ui.request_focus(&search_id);
            }
        }
        if !ui.is_popup_open(&popup_id) {
            return response;
        }
        let mut query: String = if self.searchable { ui.data(&search_id).unwrap_or_default() } else { String::new() };
        let shown: Vec<usize> = (0..self.options.len())
            .filter(|i| search_matches(self.options[*i], &query))
            .collect();
        // The search field is a row of its own; with nothing found, a row
        // says so.
        let rows_needed = shown.len().max(1) + usize::from(self.searchable);
        let float = popup::float(
            &handle,
            Layer::OVERLAY,
            rect.inset_by(Insets::new(-SHADOW.left, 0.0, 0.0, 0.0)),
            rect.width,
            popup_height_with(rows_needed, row),
            Placement::Below,
            (OFFSET - SHADOW.top).max(0.0),
        );
        let popup = float.rect();
        let surface = popup.inset_by(SHADOW);
        float.canvas(ui, |ui, rect| {
            ui.reserve(Layer::OVERLAY, rect);
            paint_popup_surface(ui, surface, 10.0);
        });
        let mut rows = float.inset(SHADOW).pad(PADDING);
        if self.searchable {
            super::TextInput::new("Search").show(
                ui,
                &search_id,
                rows.take_at_most(Side::Top, row, ROW_GAP),
                &mut query,
            );
            if let Some(&first) = shown.first() {
                if ui.consume_key(Key::Enter) {
                    response.changed = first != *selected;
                    *selected = first;
                    ui.close_popup(&popup_id);
                }
            }
            if shown.is_empty() {
                super::Label::muted().show(
                    ui,
                    rows.take_at_most(Side::Top, row, ROW_GAP),
                    "No matches",
                );
            }
        }
        for &i in &shown {
            let option = &self.options[i];
            let variant = if i == *selected {
                ButtonVariant::Secondary
            } else {
                ButtonVariant::Text
            };
            let button = Button::new(option).variant(variant);
            let button = match self.font_size {
                Some(size) => button.font_size(size),
                None => button,
            };
            let clicked = button
                .show(ui, &format!("{popup_id}-{i}"), rows.take_at_most(Side::Top, row, ROW_GAP))
                .clicked;
            if clicked {
                response.changed = i != *selected;
                *selected = i;
                ui.close_popup(&popup_id);
            }
        }
        // Claims the popup's id, which is what keeps it open next frame:
        // after its rows, so they take presses first.
        rows.canvas(ui, |ui, _| ui.interact(&popup_id, popup));
        if self.searchable {
            ui.set_data(&search_id, query);
        }
        let outside = ui.pressed()
            && ui
                .input()
                .pointer
                .is_some_and(|pt| !popup.contains(pt) && !rect.contains(pt));
        if outside || ui.consume_key(Key::Escape) {
            ui.close_popup(&popup_id);
        }
        response
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ui_kit_core::Rect;
    use crate::Input;
    use ui_kit_core::Point;

    fn frame(
        ui: &mut Ui,
        items: &[MenuItem],
        state: &mut MenuState,
        at: Point,
        down: bool,
    ) -> Option<String> {
        ui.begin(Input {
            pointer: Some(at),
            down,
            viewport: Some(Rect::new(0.0, 0.0, 800.0, 600.0)),
            ..Default::default()
        });
        // The page the popups float over, and the menu bar along its top.
        let mut page = Area::root(Rect::new(0.0, 0.0, 800.0, 600.0));
        let bar = page
            .take_at_most(crate::Side::Top, 38.0, 0.0)
            .take_at_most(crate::Side::Left, 300.0, 0.0);
        let chosen = Menu::horizontal(items).show(ui, "menu", bar, state);
        let _ = ui.end();
        chosen
    }

    fn click(ui: &mut Ui, items: &[MenuItem], state: &mut MenuState, at: Point) -> Option<String> {
        frame(ui, items, state, at, false);
        frame(ui, items, state, at, true);
        frame(ui, items, state, at, false)
    }

    #[test]
    fn children_cascade_open_and_a_leaf_closes_everything() {
        let items = vec![MenuItem::new("a", "A").with_children(vec![
            MenuItem::new("b", "B").with_children(vec![MenuItem::new("c", "C")])
        ])];
        let mut ui = Ui::default();
        let mut state = MenuState::default();
        click(&mut ui, &items, &mut state, Point::new(20.0, 19.0));
        assert_eq!(state.open, vec![0]);
        // B is the first row of the popup under A.
        click(&mut ui, &items, &mut state, Point::new(40.0, 65.0));
        assert_eq!(state.open, vec![0, 0]);
        // C opens beside B's popup, which stays open.
        let c = ui
            .commands
            .iter()
            .find(|c| c.text == "C")
            .map(|c| c.rect)
            .unwrap();
        assert!(ui.commands.iter().any(|c| c.text == "B"));
        let chosen = click(
            &mut ui,
            &items,
            &mut state,
            Point::new(c.x + 10.0, c.y + 10.0),
        );
        assert_eq!(chosen.as_deref(), Some("c"));
        assert!(!state.is_open());
    }

    #[test]
    fn a_search_finds_options_with_every_word() {
        assert!(search_matches("DreamShaper 8 LCM", ""));
        assert!(search_matches("DreamShaper 8 LCM", "dream"));
        assert!(search_matches("DreamShaper 8 LCM", "lcm DREAM"));
        assert!(!search_matches("DreamShaper 8 LCM", "sdxs"));
        assert!(!search_matches("SDXS 0.9", "sdxs dream"));
    }

    #[test]
    fn a_searchable_dropdown_lists_only_what_matches() {
        let options = ["SDXS 0.9", "SDXS DreamShaper", "DreamShaper 8 LCM"];
        let mut ui = Ui::default();
        let mut selected = 0;
        let rect = Rect::new(0.0, 0.0, 240.0, 34.0);
        let mut frame = |ui: &mut Ui, down: bool, text: &str| {
            ui.begin(Input {
                pointer: Some(Point::new(20.0, 17.0)),
                down,
                text: text.into(),
                viewport: Some(Rect::new(0.0, 0.0, 800.0, 600.0)),
                ..Default::default()
            });
            // The page the list floats over, and the field at its top left.
            let mut page = Area::root(Rect::new(0.0, 0.0, 800.0, 600.0));
            let field = page
                .take_at_most(crate::Side::Top, rect.height, 0.0)
                .take_at_most(crate::Side::Left, rect.width, 0.0);
            Dropdown::new(&options).searchable(true).show(ui, "model", field, &mut selected);
            let _ = ui.end();
        };
        frame(&mut ui, false, "");
        frame(&mut ui, true, "");
        frame(&mut ui, false, "");
        // Open, the search focused: every option is listed.
        assert!(options.iter().all(|o| ui.commands.iter().any(|c| c.text == *o)));
        frame(&mut ui, false, "lcm");
        frame(&mut ui, false, "");
        let listed: Vec<&str> = options.iter().copied().filter(|o| ui.commands.iter().any(|c| c.text == *o)).collect();
        assert_eq!(listed, vec!["SDXS 0.9", "DreamShaper 8 LCM"], "the closed field shows the selection");
    }

    #[test]
    fn pressing_outside_closes_the_menu() {
        let items = vec![MenuItem::new("a", "A").with_children(vec![MenuItem::new("b", "B")])];
        let mut ui = Ui::default();
        let mut state = MenuState::default();
        click(&mut ui, &items, &mut state, Point::new(20.0, 19.0));
        assert!(state.is_open());
        click(&mut ui, &items, &mut state, Point::new(700.0, 500.0));
        assert!(!state.is_open());
    }

    #[test]
    fn a_bar_too_narrow_for_its_items_scrolls_rather_than_squeeze_them() {
        let items: Vec<MenuItem> = ["Home", "Products", "About", "Documentation"]
            .iter()
            .map(|label| MenuItem::new(label.to_lowercase(), *label))
            .collect();
        let widths = [112.0, 116.0, 76.0, 120.0];
        let menu = Menu::horizontal(&items).widths(&widths);
        let mut ui = Ui::default();
        assert_eq!(menu.height(&ui, 600.0), BAR_HEIGHT);
        let height = menu.height(&ui, 300.0);
        assert!(height > BAR_HEIGHT, "room for a scrollbar");
        let frame = |ui: &mut Ui, scroll: f32| {
            ui.begin(Input {
                pointer: Some(Point::new(150.0, 10.0)),
                scroll: Point::new(scroll, 0.0),
                ..Default::default()
            });
            let bar = Area::root(Rect::new(0.0, 0.0, 300.0, height));
            menu.show(ui, "menu", bar, &mut MenuState::default());
            ui.end().to_vec()
        };
        // A scroll away, the last item isn't drawn at all...
        let commands = frame(&mut ui, 0.0);
        assert!(!commands.iter().any(|c| c.text == "Documentation"));
        // ...and scrolled to, it's there whole.
        let commands = frame(&mut ui, 1000.0);
        let last = commands
            .iter()
            .find(|c| c.text == "Documentation")
            .expect("the last item is drawn");
        assert_eq!(last.rect.width, 120.0, "at its own width, a scroll away");
        assert_eq!(last.rect.height, BAR_HEIGHT);
    }
}
