//! Whether a frame's interface keeps out of its own way: a rule a test
//! holds a screen to at every size and in every language it is shown in.
//!
//! Two checks, neither knowing anything about the app:
//!
//! - [`Regions`]: the app names the room each control takes (`claim`), and
//!   no two may intersect unless one was claimed inside the other
//!   (`within`) or the pair is let be (`allow`).
//! - [`texts`]: read off the frame's draw commands with nothing named: text
//!   wider than the box it was set in ([`Fault::Spills`]), text set too
//!   small to read ([`Fault::Small`]), and two texts drawn over each other
//!   ([`Fault::Collide`]).

use crate::{DrawCommand, Style, TextAlign, TextOverflow};
use ui_kit_core::Rect;

/// How much of `a` and `b` is shared: the rect, when they share more than
/// `slack` each way.
pub fn shared(a: Rect, b: Rect, slack: f32) -> Option<Rect> {
    let x = a.x.max(b.x);
    let y = a.y.max(b.y);
    let w = a.right().min(b.right()) - x;
    let h = a.bottom().min(b.bottom()) - y;
    (w > slack && h > slack).then(|| Rect::new(x, y, w, h))
}

/// The room a control takes, by name.
#[derive(Clone, Debug, PartialEq)]
pub struct Region {
    pub name: String,
    pub rect: Rect,
    /// The region it was claimed inside, which it may cover.
    pub parent: Option<usize>,
}

/// Two regions sharing room.
#[derive(Clone, Debug, PartialEq)]
pub struct Overlap {
    pub a: String,
    pub b: String,
    pub shared: Rect,
}

impl std::fmt::Display for Overlap {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = self.shared;
        write!(f, "{} over {} ({:.0} x {:.0} at {:.0}, {:.0})", self.a, self.b, s.width, s.height, s.x, s.y)
    }
}

/// The rooms a screen's controls claim, and which of them share any.
#[derive(Clone, Debug, Default)]
pub struct Regions {
    regions: Vec<Region>,
    allowed: Vec<(String, String)>,
    /// How far two may reach into each other and still be apart (their
    /// glows and rounded corners do).
    pub slack: f32,
}

impl Regions {
    pub fn new() -> Self {
        Self { slack: 1.0, ..Self::default() }
    }

    /// Forgets the claims, for the next frame; what is allowed stays.
    pub fn clear(&mut self) {
        self.regions.clear();
    }

    /// `name` takes `rect`. Returns it, to claim others `within`. A rect
    /// with no area claims nothing it can share.
    pub fn claim(&mut self, name: impl Into<String>, rect: Rect) -> usize {
        self.regions.push(Region { name: name.into(), rect, parent: None });
        self.regions.len() - 1
    }

    /// `name` takes `rect` inside `parent` (a panel's controls): it may
    /// cover its parent, and must still keep off its siblings and off
    /// everything its parent must keep off.
    pub fn within(&mut self, parent: usize, name: impl Into<String>, rect: Rect) -> usize {
        self.regions.push(Region { name: name.into(), rect, parent: Some(parent) });
        self.regions.len() - 1
    }

    /// `a` and `b` are meant to share room (a card opened over a stage).
    pub fn allow(&mut self, a: &str, b: &str) {
        self.allowed.push((a.into(), b.into()));
    }

    pub fn regions(&self) -> &[Region] {
        &self.regions
    }

    fn descends(&self, mut child: usize, ancestor: usize) -> bool {
        while let Some(parent) = self.regions[child].parent {
            if parent == ancestor {
                return true;
            }
            child = parent;
        }
        false
    }

    fn let_be(&self, a: &str, b: &str) -> bool {
        self.allowed.iter().any(|(x, y)| (x == a && y == b) || (x == b && y == a))
    }

    /// Every pair sharing room that may not.
    pub fn overlaps(&self) -> Vec<Overlap> {
        let mut found = Vec::new();
        for (i, a) in self.regions.iter().enumerate() {
            for (j, b) in self.regions.iter().enumerate().skip(i + 1) {
                if self.descends(i, j) || self.descends(j, i) || self.let_be(&a.name, &b.name) {
                    continue;
                }
                if let Some(shared) = shared(a.rect, b.rect, self.slack) {
                    found.push(Overlap { a: a.name.clone(), b: b.name.clone(), shared });
                }
            }
        }
        found
    }

    /// Every region reaching out of `bounds` (the screen, inside its safe
    /// area) by more than the slack.
    pub fn outside(&self, bounds: Rect) -> Vec<&Region> {
        let s = self.slack;
        self.regions
            .iter()
            .filter(|r| r.rect.width > 0.0 && r.rect.height > 0.0)
            .filter(|r| r.rect.x < bounds.x - s || r.rect.y < bounds.y - s || r.rect.right() > bounds.right() + s || r.rect.bottom() > bounds.bottom() + s)
            .collect()
    }
}

/// What is wrong with a frame's text.
#[derive(Clone, Debug, PartialEq)]
pub enum Fault {
    /// Wider than the box it was set in, by this much: it runs into what
    /// is beside it, or is cut off.
    Spills { text: String, by: f32, at: Rect },
    /// Set smaller than can be read.
    Small { text: String, size: f32, at: Rect },
    /// Two texts drawn over each other.
    Collide { a: String, b: String, shared: Rect },
}

impl std::fmt::Display for Fault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Fault::Spills { text, by, at } => write!(f, "\"{text}\" spills its box by {by:.0} at {:.0}, {:.0}", at.x, at.y),
            Fault::Small { text, size, at } => write!(f, "\"{text}\" is set at {size:.1} at {:.0}, {:.0}", at.x, at.y),
            Fault::Collide { a, b, shared } => write!(f, "\"{a}\" over \"{b}\" at {:.0}, {:.0}", shared.x, shared.y),
        }
    }
}

/// What [`texts`] holds a frame's text to.
#[derive(Clone, Copy, Debug)]
pub struct TextRule {
    /// The smallest size text may be set at (in the frame's units).
    pub min_size: f32,
    /// How far text may run past its box before it spills.
    pub spill: f32,
    /// How far two texts may reach into each other.
    pub slack: f32,
    /// Text fainter than this (its colour's alpha) is on its way in or
    /// out, and is not looked at.
    pub min_alpha: f32,
    /// A panel filled at least this opaque covers the text under it.
    pub covers: f32,
}

impl Default for TextRule {
    fn default() -> Self {
        Self { min_size: 8.0, spill: 1.0, slack: 1.5, min_alpha: 0.2, covers: 0.5 }
    }
}

/// The renderer's line height, as a multiple of the size, when the style
/// names none.
const LINE_HEIGHT: f32 = 1.25;

/// Where a command's text lies: its measured width, aligned in its box, a
/// line of its size high.
fn ink(command: &DrawCommand, width: f32) -> Rect {
    let (r, style) = (command.rect, &command.style);
    let x = match style.text_align {
        TextAlign::Left => r.x + style.text_padding,
        TextAlign::Right => r.right() - style.text_padding - width,
        _ => r.x + 0.5 * (r.width - width),
    };
    // The letters themselves: about seven tenths of the size, mid-box.
    let h = 0.72 * style.font_size;
    Rect::new(x, r.y + 0.5 * (r.height - h), width, h)
}

/// `text` broken into lines no wider than `width`, at spaces, as the
/// renderer breaks text that wraps.
fn wrap(text: &str, width: f32, measure: &impl Fn(&str) -> f32) -> Vec<String> {
    let mut lines = Vec::new();
    for paragraph in text.split('\n') {
        let mut line = String::new();
        for word in paragraph.split(' ') {
            let candidate = if line.is_empty() {
                word.to_string()
            } else {
                format!("{line} {word}")
            };
            if line.is_empty() || measure(&candidate) <= width {
                line = candidate;
            } else {
                lines.push(std::mem::replace(&mut line, word.to_string()));
            }
        }
        lines.push(line);
    }
    lines
}

/// Where text that wraps lies: its lines, as wide as the widest, set from
/// the top of its box down (mid-box when they fit), a line height apart.
fn wrapped_ink(command: &DrawCommand, lines: usize, width: f32) -> Rect {
    let (r, style) = (command.rect, &command.style);
    let line = style.font_size * style.line_height.unwrap_or(LINE_HEIGHT);
    let h = lines as f32 * line;
    let x = match style.text_align {
        TextAlign::Left => r.x + style.text_padding,
        TextAlign::Right => r.right() - style.text_padding - width,
        _ => r.x + 0.5 * (r.width - width),
    };
    Rect::new(x, r.y + 0.5 * (r.height - h).max(0.0), width, h)
}

/// The faults in the text of a frame's `commands` (in screen units, their
/// transforms resolved), `measure` giving a string's width in a style.
/// Text that wraps is broken into lines as the renderer breaks it, and
/// spills when its lines are taller than its box; text that ends in an
/// ellipsis never spills; text that's clipped spills when it's wider. A
/// command is text if `is_text` says so of its kind (ui-kit's own are
/// "label" and "text").
pub fn texts(commands: &[DrawCommand], rule: TextRule, measure: impl Fn(&str, &Style) -> f32, is_text: impl Fn(&str) -> bool) -> Vec<Fault> {
    let mut faults = Vec::new();
    let mut seen: Vec<(&DrawCommand, Rect)> = Vec::new();
    for command in commands {
        let text = command.text.trim();
        if text.is_empty() || !is_text(&command.kind) {
            // A panel drawn over text covers it: what is under a sheet or
            // a menu is not in the way of what is on it.
            if command.style.fill[3] >= rule.covers {
                let cover = command.clip.map_or(Some(command.rect), |clip| shared(command.rect, clip, 0.0));
                if let Some(cover) = cover {
                    seen.retain(|(_, there)| shared(*there, cover, 0.0).is_none_or(|s| s.width * s.height < 0.5 * there.width * there.height));
                }
            }
            continue;
        }
        if command.style.foreground[3] < rule.min_alpha {
            continue;
        }
        let style = &command.style;
        let room = command.rect.width - 2.0 * style.text_padding;
        let one_line = measure(&command.text, style);
        // Text that wraps runs down past its box, not across; text that
        // ends in an ellipsis is cut to its box; text that's clipped is cut
        // too, and what's cut off is lost.
        let (lies, over) = match style.overflow {
            TextOverflow::Wrap if one_line > room || command.text.contains('\n') => {
                let lines = wrap(&command.text, room, &|s| measure(s, style));
                let widest = lines.iter().map(|l| measure(l, style)).fold(0.0, f32::max);
                let lies = wrapped_ink(command, lines.len(), widest.min(room));
                (lies, lies.height - command.rect.height)
            }
            TextOverflow::Ellipsis => (ink(command, one_line.min(room)), 0.0),
            _ => (ink(command, one_line), one_line - room),
        };
        // What of it is drawn at all.
        let shown = match command.clip {
            Some(clip) => match shared(lies, clip, 0.0) {
                Some(shown) => shown,
                None => continue,
            },
            None => lies,
        };
        let cut = (lies.width - shown.width).max(lies.height - shown.height);
        let by = over.max(cut);
        if by > rule.spill {
            faults.push(Fault::Spills { text: text.into(), by, at: lies });
        }
        if command.style.font_size < rule.min_size {
            faults.push(Fault::Small { text: text.into(), size: command.style.font_size, at: lies });
        }
        for (other, there) in &seen {
            // A text's own shadow, or the same words set twice in place.
            if other.text == command.text && (there.x - shown.x).abs() < 4.0 && (there.y - shown.y).abs() < 4.0 {
                continue;
            }
            if let Some(shared) = shared(*there, shown, rule.slack) {
                faults.push(Fault::Collide { a: other.text.trim().into(), b: text.into(), shared });
            }
        }
        seen.push((command, shown));
    }
    faults
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn regions_apart_are_clear_and_those_sharing_room_are_named() {
        let mut regions = Regions::new();
        regions.claim("clutch", Rect::new(0.0, 0.0, 100.0, 400.0));
        regions.claim("lever", Rect::new(300.0, 0.0, 200.0, 400.0));
        assert!(regions.overlaps().is_empty());
        regions.claim("dial", Rect::new(80.0, 300.0, 120.0, 120.0));
        let found = regions.overlaps();
        assert_eq!(found.len(), 1);
        assert_eq!((found[0].a.as_str(), found[0].b.as_str()), ("clutch", "dial"));
        assert_eq!(found[0].shared, Rect::new(80.0, 300.0, 20.0, 100.0));
    }

    #[test]
    fn touching_edges_and_a_hair_of_overlap_are_let_be() {
        let mut regions = Regions::new();
        regions.claim("a", Rect::new(0.0, 0.0, 100.0, 100.0));
        regions.claim("b", Rect::new(100.0, 0.0, 100.0, 100.0));
        regions.claim("c", Rect::new(199.5, 0.0, 100.0, 100.0));
        assert!(regions.overlaps().is_empty());
    }

    #[test]
    fn a_child_may_cover_its_parent_but_not_its_sibling_or_a_stranger() {
        let mut regions = Regions::new();
        let stage = regions.claim("stage", Rect::new(0.0, 0.0, 400.0, 400.0));
        let key = regions.within(stage, "key", Rect::new(10.0, 300.0, 100.0, 80.0));
        regions.within(key, "prompt", Rect::new(20.0, 360.0, 40.0, 16.0));
        assert!(regions.overlaps().is_empty());
        regions.within(stage, "dial", Rect::new(90.0, 280.0, 150.0, 150.0));
        regions.claim("pedal", Rect::new(380.0, 0.0, 100.0, 400.0));
        let names: Vec<_> = regions.overlaps().into_iter().map(|o| (o.a, o.b)).collect();
        assert_eq!(names, [("stage".to_string(), "pedal".to_string()), ("key".to_string(), "dial".to_string())]);
    }

    #[test]
    fn a_pair_allowed_is_let_be_either_way_round() {
        let mut regions = Regions::new();
        regions.allow("card", "engine");
        regions.claim("engine", Rect::new(0.0, 0.0, 400.0, 400.0));
        regions.claim("card", Rect::new(10.0, 10.0, 200.0, 100.0));
        assert!(regions.overlaps().is_empty());
        regions.clear();
        regions.claim("card", Rect::new(10.0, 10.0, 200.0, 100.0));
        regions.claim("engine", Rect::new(0.0, 0.0, 400.0, 400.0));
        assert!(regions.overlaps().is_empty());
    }

    #[test]
    fn a_region_off_the_screen_is_found() {
        let mut regions = Regions::new();
        regions.claim("in", Rect::new(0.0, 0.0, 100.0, 100.0));
        regions.claim("out", Rect::new(950.0, 0.0, 100.0, 100.0));
        regions.claim("nothing", Rect::new(2000.0, 0.0, 0.0, 0.0));
        let out: Vec<_> = regions.outside(Rect::new(0.0, 0.0, 1000.0, 600.0)).into_iter().map(|r| r.name.as_str()).collect();
        assert_eq!(out, ["out"]);
    }

    fn label(text: &str, rect: Rect, size: f32) -> DrawCommand {
        let mut ui = crate::Ui::default();
        ui.begin(crate::Input::default());
        let mut style = ui.style.clone();
        style.font_size = size;
        style.text_padding = 0.0;
        style.text_align = TextAlign::Left;
        style.foreground = [1.0; 4];
        ui.with_style(style, |ui| ui.label(rect, text));
        ui.end().last().unwrap().clone()
    }

    /// Half the size a letter.
    fn measure(s: &str, style: &Style) -> f32 {
        0.5 * style.font_size * s.chars().count() as f32
    }

    fn faults(commands: &[DrawCommand]) -> Vec<Fault> {
        texts(commands, TextRule::default(), measure, |_| true)
    }

    #[test]
    fn text_in_its_box_is_clear() {
        let a = label("CLUTCH", Rect::new(0.0, 0.0, 80.0, 20.0), 12.0);
        let b = label("BRAKE", Rect::new(100.0, 0.0, 80.0, 20.0), 12.0);
        assert_eq!(faults(&[a, b]), []);
    }

    fn overflowing(mut command: DrawCommand, overflow: TextOverflow) -> DrawCommand {
        command.style.overflow = overflow;
        command
    }

    #[test]
    fn clipped_text_wider_than_its_box_spills() {
        // 22 letters at 7 each: 154 in a box of 100.
        let text = label("HARLEY DAVIDSON SHOVEL", Rect::new(0.0, 0.0, 100.0, 20.0), 14.0);
        let found = faults(&[overflowing(text, TextOverflow::Clip)]);
        assert!(matches!(found[..], [Fault::Spills { by, .. }] if (by - 54.0).abs() < 0.01), "{found:?}");
    }

    #[test]
    fn wrapped_text_taller_than_its_box_spills_down() {
        // Three lines of 14 at 1.25: 52.5 in a box of 20.
        let text = label("HARLEY DAVIDSON SHOVEL", Rect::new(0.0, 0.0, 100.0, 20.0), 14.0);
        let found = faults(&[overflowing(text.clone(), TextOverflow::Wrap)]);
        assert!(matches!(found[..], [Fault::Spills { by, .. }] if (by - 32.5).abs() < 0.01), "{found:?}");
        // Given room for its lines, it's clear.
        let mut roomy = overflowing(text, TextOverflow::Wrap);
        roomy.rect.height = 53.0;
        assert_eq!(faults(&[roomy]), []);
    }

    #[test]
    fn wrapped_text_running_down_into_text_below_collides() {
        let text = label("HARLEY DAVIDSON SHOVEL", Rect::new(0.0, 0.0, 100.0, 20.0), 14.0);
        let below = label("TOURING", Rect::new(0.0, 24.0, 100.0, 20.0), 14.0);
        let found = faults(&[overflowing(text, TextOverflow::Wrap), below]);
        assert!(found.iter().any(|f| matches!(f, Fault::Collide { b, .. } if b == "TOURING")), "{found:?}");
    }

    #[test]
    fn text_ending_in_an_ellipsis_never_spills() {
        let text = label("HARLEY DAVIDSON SHOVEL", Rect::new(0.0, 0.0, 100.0, 20.0), 14.0);
        assert_eq!(faults(&[overflowing(text, TextOverflow::Ellipsis)]), []);
    }

    #[test]
    fn text_cut_by_its_clip_spills() {
        let mut cut = label("START", Rect::new(0.0, 0.0, 80.0, 20.0), 12.0);
        cut.clip = Some(Rect::new(0.0, 0.0, 20.0, 20.0));
        let found = faults(&[cut]);
        assert!(matches!(found[..], [Fault::Spills { by, .. }] if (by - 10.0).abs() < 0.01), "{found:?}");
    }

    #[test]
    fn text_too_small_is_found() {
        let found = faults(&[label("BEGRENZER", Rect::new(0.0, 0.0, 80.0, 20.0), 6.5)]);
        assert!(matches!(found[..], [Fault::Small { size, .. }] if size == 6.5), "{found:?}");
    }

    #[test]
    fn two_texts_over_each_other_collide_and_a_shadow_does_not() {
        let name = label("RADIAL-9", Rect::new(0.0, 0.0, 80.0, 20.0), 12.0);
        let shadow = label("RADIAL-9", Rect::new(0.0, 1.5, 80.0, 20.0), 12.0);
        assert_eq!(faults(&[shadow.clone(), name.clone()]), []);
        let tag = label("LOCKED", Rect::new(30.0, 4.0, 80.0, 20.0), 12.0);
        let found = faults(&[shadow, name, tag]);
        assert!(found.iter().any(|f| matches!(f, Fault::Collide { a, b, .. } if a == "RADIAL-9" && b == "LOCKED")), "{found:?}");
    }

    #[test]
    fn text_under_a_panel_is_not_in_the_way_of_text_on_it() {
        let under = label("INLINE-4", Rect::new(10.0, 10.0, 80.0, 20.0), 12.0);
        let mut sheet = label("", Rect::new(0.0, 0.0, 400.0, 300.0), 12.0);
        sheet.kind = "panel".into();
        sheet.style.fill = [0.0, 0.0, 0.0, 0.9];
        let on = label("SETTINGS", Rect::new(12.0, 12.0, 80.0, 20.0), 12.0);
        assert_eq!(faults(&[under.clone(), sheet.clone(), on.clone()]), []);
        // A see-through one does not cover it.
        sheet.style.fill[3] = 0.2;
        assert_eq!(faults(&[under, sheet, on]).len(), 1);
    }

    #[test]
    fn text_fading_out_is_not_looked_at() {
        let mut gone = label("HARLEY DAVIDSON SHOVEL", Rect::new(0.0, 0.0, 100.0, 20.0), 14.0);
        gone.style.foreground[3] = 0.05;
        assert_eq!(faults(&[gone]), []);
    }
}
