//! Whether a frame's interface keeps out of its own way: a rule a test
//! holds a screen to at every size and in every language it is shown in.
//!
//! Three checks, the last two knowing nothing about the app:
//!
//! - [`Regions`]: the app names the room each control takes (`claim`), and
//!   no two may intersect unless one was claimed inside the other
//!   (`within`) or the pair is let be (`allow`).
//! - [`boxes`]: read off the frame's draw commands with nothing named:
//!   controls and panels that cross or hide one another, run off the page,
//!   are squeezed to nothing, or are drawn in no [`Area`](crate::Area)
//!   ([`unplaced`]).
//! - [`texts`]: read off the frame's draw commands with nothing named: text
//!   wider than the box it was set in ([`Fault::Spills`]), text set too
//!   small to read ([`Fault::Small`]), and two texts drawn over each other
//!   ([`Fault::Collide`]).

use crate::{DrawCommand, Layer, Material, Style, TextAlign, TextOverflow, Ui};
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
/// transforms resolved), measured and broken into lines by `ui` as the
/// frame's own layout measured and broke them. Text that wraps is broken
/// into lines as the renderer breaks it, and
/// spills when its lines are taller than its box; text that ends in an
/// ellipsis never spills; text that's clipped spills when it's wider. Text
/// whose box a view cuts is scrolled in that view, not spilt: what's cut
/// off is a scroll away (and text whose box runs off the page is found by
/// [`boxes`]). A command is text if `is_text` says so of its kind (ui-kit's
/// own are "label" and "text"; a button's label is text too).
pub fn texts(commands: &[DrawCommand], rule: TextRule, ui: &Ui, is_text: impl Fn(&str) -> bool) -> Vec<Fault> {
    let measure = |text: &str, style: &Style| ui.text_width(text, style);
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
                let lines = ui.wrap_lines(&command.text, style, room.max(1.0));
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
        let scrolled = command.clip.is_some_and(|clip| {
            let r = command.rect;
            r.x < clip.x - rule.slack
                || r.y < clip.y - rule.slack
                || r.right() > clip.right() + rule.slack
                || r.bottom() > clip.bottom() + rule.slack
        });
        let cut = if scrolled {
            0.0
        } else {
            (lies.width - shown.width).max(lies.height - shown.height)
        };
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

/// What is wrong with where a frame's boxes are: its controls and the
/// panels they sit on.
#[derive(Clone, Debug, PartialEq)]
pub enum BoxFault {
    /// Two boxes cross: they share room and neither holds the other -- a
    /// control run out of its card into what's after it.
    Cross { a: String, b: String, shared: Rect },
    /// A box under one drawn after it that holds it: hidden, not set on
    /// it as a control is on its card -- what overflows a card wholly into
    /// the next.
    Covered { under: String, over: String, at: Rect },
    /// Past the side or the end of the page by this much, with nothing but
    /// the page to cut it: out of reach, as the page doesn't scroll there.
    /// (A box a view of its own cuts is scrolled in that view, not lost.)
    OffPage { name: String, by: f32, at: Rect },
    /// Text given no room: squeezed out by what's beside it.
    NoRoom { name: String, at: Rect },
    /// Drawn on the page outside every [`Area`](crate::Area): room nothing
    /// was given, so nothing keeps it off what else is there.
    Unplaced { name: String, at: Rect },
}

impl std::fmt::Display for BoxFault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BoxFault::Cross { a, b, shared } => write!(
                f,
                "{a} crosses {b} at {:.0}, {:.0} ({:.0} x {:.0})",
                shared.x, shared.y, shared.width, shared.height
            ),
            BoxFault::Covered { under, over, at } => write!(
                f,
                "{under} is under {over} at {:.0}, {:.0}",
                at.x, at.y
            ),
            BoxFault::OffPage { name, by, at } => write!(
                f,
                "{name} runs {by:.0} off the page at {:.0}, {:.0}",
                at.x, at.y
            ),
            BoxFault::NoRoom { name, at } => {
                write!(f, "{name} is given no room at {:.0}, {:.0}", at.x, at.y)
            }
            BoxFault::Unplaced { name, at } => {
                write!(f, "{name} is drawn in no area at {:.0}, {:.0}", at.x, at.y)
            }
        }
    }
}

/// A box narrower or shorter than this is a mark -- a dot, a checker cell
/// behind a colour, a slider's track -- not a control, and isn't looked at.
const MARK: f32 = 12.0;

/// A box's name in a fault: its kind, and its text where it has one.
fn box_name(command: &DrawCommand) -> String {
    if command.text.is_empty() {
        format!("{} {:.0}x{:.0}", command.kind, command.rect.width, command.rect.height)
    } else {
        format!("{} \"{}\"", command.kind, command.text)
    }
}

/// What of a frame is drawn on the page in no [`Area`](crate::Area): with
/// no clip, below the layers of dialogs and popups (which float over the
/// page and are placed by [`Area::float`](crate::Area::float) or the
/// popups of the [`Ui`]). Everything an area shows is clipped to it, so
/// what isn't was drawn in room nobody was given. Commands that draw
/// nothing -- see-through, or of no size -- aren't looked at.
pub fn unplaced(commands: &[DrawCommand], rule: TextRule) -> Vec<BoxFault> {
    commands
        .iter()
        .filter(|c| c.clip.is_none() && c.layer < Layer::MODAL)
        .filter(|c| c.rect.width > 0.0 && c.rect.height > 0.0)
        .filter(|c| {
            let style = &c.style;
            let text = !c.text.trim().is_empty() && style.foreground[3] >= rule.min_alpha;
            let fill = style.fill[3].max(style.stroke[3]) > 0.0
                || style.gradient_end.is_some_and(|g| g[3] > 0.0);
            let custom = !matches!(style.material, Material::Solid);
            text || fill || custom || c.rich_text.is_some()
        })
        .map(|c| BoxFault::Unplaced { name: box_name(c), at: c.rect })
        .collect()
}

/// The faults in where a frame's boxes are, on a `page` -- as wide as the
/// screen and as long as all of it, where it is now scrolled to -- and in
/// text given no room or run off the page. A command is a box if `is_box` says so of
/// its kind (ui-kit's controls and panels draw as "button", "text_input"
/// and "panel"); one filled and stroked fainter than `rule.min_alpha`, or
/// smaller than a control is (12 each way), is not looked at. Of two boxes on the same layer sharing more than
/// `rule.slack` each way of what's shown of them, the one drawn after sits
/// on the one before (a control on its card) if the first holds it; the
/// first is covered if the later holds it, however faint; and they cross
/// if neither holds the other.
pub fn boxes(
    commands: &[DrawCommand],
    rule: TextRule,
    page: Rect,
    is_box: impl Fn(&str) -> bool,
) -> Vec<BoxFault> {
    let slack = rule.slack;
    let mut faults = unplaced(commands, rule);
    for command in commands {
        let r = command.rect;
        if !command.text.trim().is_empty() && (r.width < 1.0 || r.height < 1.0) {
            faults.push(BoxFault::NoRoom { name: box_name(command), at: r });
        }
    }
    let seen: Vec<(&DrawCommand, Rect)> = commands
        .iter()
        .filter(|c| is_box(&c.kind))
        .filter(|c| c.style.fill[3].max(c.style.stroke[3]) >= rule.min_alpha)
        .filter(|c| c.rect.width >= MARK && c.rect.height >= MARK)
        .map(|c| (c, c.clip.map_or(c.rect, |clip| c.rect.intersect(clip))))
        .collect();
    let placed = commands.iter().filter(|c| {
        let text = !c.text.trim().is_empty() && c.style.foreground[3] >= rule.min_alpha;
        text || seen.iter().any(|(b, _)| std::ptr::eq(*b, *c))
    });
    for command in placed {
        let r = command.rect;
        // Past each side of the page, where nothing inside it cuts it there.
        let clip = command.clip.unwrap_or(page);
        let past = [
            (page.x - r.x, clip.x <= page.x + slack),
            (r.right() - page.right(), clip.right() >= page.right() - slack),
            (page.y - r.y, clip.y <= page.y + slack),
            (r.bottom() - page.bottom(), clip.bottom() >= page.bottom() - slack),
        ];
        let by = past
            .iter()
            .filter(|(by, lost)| *by > slack && *lost)
            .map(|(by, _)| *by)
            .fold(0.0, f32::max);
        if by > 0.0 {
            faults.push(BoxFault::OffPage { name: box_name(command), by, at: r });
        }
    }
    let holds = |outer: Rect, inner: Rect| {
        inner.x >= outer.x - slack
            && inner.y >= outer.y - slack
            && inner.right() <= outer.right() + slack
            && inner.bottom() <= outer.bottom() + slack
    };
    // `a` is drawn before `b`.
    for (i, (a, a_shown)) in seen.iter().enumerate() {
        for (b, b_shown) in &seen[i + 1..] {
            if a.layer != b.layer {
                continue;
            }
            let Some(shared) = shared(*a_shown, *b_shown, slack) else {
                continue;
            };
            if holds(*a_shown, *b_shown) {
                continue;
            }
            if holds(*b_shown, *a_shown) {
                faults.push(BoxFault::Covered { under: box_name(a), over: box_name(b), at: shared });
                continue;
            }
            faults.push(BoxFault::Cross { a: box_name(a), b: box_name(b), shared });
        }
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
        let mut ui = crate::Ui::default();
        ui.set_text_measure(measure);
        texts(commands, TextRule::default(), &ui, |_| true)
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
    fn text_cut_by_its_clip_past_its_box_spills() {
        let mut cut = label("START", Rect::new(0.0, 0.0, 20.0, 20.0), 12.0);
        cut.style.overflow = TextOverflow::Clip;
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

    /// A box of `kind` named `text`, filled opaque, at `rect`, cut by `clip`.
    fn boxed(kind: &'static str, text: &str, rect: Rect, clip: Option<Rect>) -> DrawCommand {
        let mut command = label(text, rect, 12.0);
        command.kind = kind.into();
        command.style.fill = [1.0; 4];
        command.clip = clip;
        command
    }

    const PAGE: Rect = Rect {
        x: 0.0,
        y: 0.0,
        width: 400.0,
        height: 600.0,
    };

    fn misplaced(commands: &[DrawCommand]) -> Vec<String> {
        boxes(commands, TextRule::default(), PAGE, |kind| kind != "label")
            .iter()
            .map(ToString::to_string)
            .collect()
    }

    #[test]
    fn a_control_on_its_card_is_clear() {
        let card = boxed("panel", "", Rect::new(20.0, 20.0, 300.0, 200.0), Some(PAGE));
        let button = boxed("button", "Save", Rect::new(40.0, 40.0, 100.0, 36.0), Some(PAGE));
        assert_eq!(misplaced(&[card, button]), Vec::<String>::new());
    }

    #[test]
    fn a_control_run_out_of_its_card_crosses_it() {
        let card = boxed("panel", "", Rect::new(20.0, 20.0, 300.0, 200.0), Some(PAGE));
        let button = boxed("button", "Save", Rect::new(40.0, 200.0, 100.0, 36.0), Some(PAGE));
        assert_eq!(misplaced(&[card, button]).len(), 1);
    }

    #[test]
    fn a_control_under_the_next_card_is_covered() {
        let button = boxed("button", "Save", Rect::new(40.0, 240.0, 100.0, 36.0), Some(PAGE));
        let mut next = boxed("panel", "", Rect::new(20.0, 230.0, 300.0, 200.0), Some(PAGE));
        next.style.fill = [1.0, 1.0, 1.0, 0.4];
        let found = misplaced(&[button, next]);
        assert!(found[0].contains("is under"), "{found:?}");
    }

    #[test]
    fn a_control_past_the_page_is_lost_but_one_scrolled_in_a_view_is_not() {
        let screen = Some(PAGE);
        let lost = boxed("button", "Delete", Rect::new(360.0, 40.0, 100.0, 36.0), screen);
        let found = misplaced(&[lost]);
        assert!(found[0].contains("60 off the page"), "{found:?}");
        let view = Some(Rect::new(20.0, 20.0, 300.0, 200.0));
        let scrolled = boxed("button", "Delete", Rect::new(360.0, 40.0, 100.0, 36.0), view);
        assert_eq!(misplaced(&[scrolled]), Vec::<String>::new());
        let below = boxed("button", "Toast", Rect::new(40.0, 590.0, 100.0, 36.0), screen);
        assert_eq!(misplaced(&[below]).len(), 1, "past the end of the page");
    }

    #[test]
    fn text_squeezed_to_nothing_is_given_no_room() {
        let mut squeezed = label("Compact", Rect::new(320.0, 40.0, 0.0, 28.0), 12.0);
        squeezed.clip = Some(PAGE);
        let found = misplaced(&[squeezed]);
        assert!(found[0].contains("no room"), "{found:?}");
    }

    #[test]
    fn marks_smaller_than_a_control_are_not_looked_at() {
        let track = boxed("panel", "", Rect::new(20.0, 20.0, 200.0, 6.0), Some(PAGE));
        let knob = boxed("panel", "", Rect::new(60.0, 16.0, 14.0, 14.0), Some(PAGE));
        assert_eq!(misplaced(&[track, knob]), Vec::<String>::new());
    }

    #[test]
    fn text_scrolled_partly_out_of_its_view_is_not_spilt_but_off_the_page_is_lost() {
        let view = Rect::new(20.0, 20.0, 200.0, 40.0);
        let mut scrolled = label("Documentation", Rect::new(180.0, 30.0, 120.0, 20.0), 12.0);
        scrolled.clip = Some(view);
        assert_eq!(faults(&[scrolled.clone()]), []);
        // Its box inside the view, the text run past it: spilt.
        let mut spilt = label("Documentation", Rect::new(30.0, 30.0, 40.0, 20.0), 12.0);
        spilt.style.overflow = TextOverflow::Clip;
        spilt.clip = Some(view);
        assert_eq!(faults(&[spilt]).len(), 1);
        // Its box run off the page: lost.
        let mut off = label("Documentation", Rect::new(360.0, 30.0, 120.0, 20.0), 12.0);
        off.clip = Some(PAGE);
        let found = misplaced(&[off]);
        assert!(found[0].contains("off the page"), "{found:?}");
    }

    #[test]
    fn what_is_drawn_in_no_area_is_unplaced_but_a_popup_is_not() {
        let loose = boxed("button", "Save", Rect::new(40.0, 40.0, 100.0, 36.0), None);
        let found = misplaced(&[loose]);
        assert!(found[0].contains("in no area"), "{found:?}");
        let mut popup = boxed("panel", "", Rect::new(40.0, 40.0, 100.0, 36.0), None);
        popup.layer = Layer::OVERLAY;
        assert_eq!(misplaced(&[popup]), Vec::<String>::new());
        let mut clear = boxed("panel", "", Rect::new(40.0, 40.0, 100.0, 36.0), None);
        clear.style.fill = [0.0; 4];
        clear.style.stroke = [0.0; 4];
        assert_eq!(misplaced(&[clear]), Vec::<String>::new(), "draws nothing");
    }
}
