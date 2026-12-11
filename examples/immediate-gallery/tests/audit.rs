//! The gallery's interface keeps out of its own way, at a phone's width, a
//! tablet's and a desktop's, from the top of the page to the bottom: no
//! text runs past the box it was set in or over other text ([`texts`]), and
//! no control or panel crosses another, hides under one drawn after it,
//! runs off the page or is squeezed to nothing ([`boxes`]).
//!
//! It doesn't yet. [`KNOWN`] holds how many faults of each each width still
//! has; this fails when there are more, so they can only go down. When
//! there are fewer it fails too, until [`KNOWN`] is brought down to match.

use immediate_gallery::Gallery;
use std::collections::BTreeMap;
use ui_kit_immediate::audit::{boxes, texts, BoxFault, Fault, TextRule};
use ui_kit_immediate::{Input, Rect, Ui};

/// Each width, and the faults it still has: in its text, and in its boxes.
const KNOWN: [(f32, usize, usize); 3] = [(360.0, 0, 0), (768.0, 0, 0), (1200.0, 0, 0)];
const HEIGHT: f32 = 800.0;

/// Every fault on the page `width` wide, screen by screen, each once: in
/// its text, and in its boxes.
fn faults(width: f32) -> (Vec<String>, Vec<String>) {
    let measure = Ui::default();
    let mut gallery = Gallery::default();
    // The first frame lays the page out, so its height is known.
    gallery.frame(Input::default(), width, HEIGHT, 0.0);
    let mut found = BTreeMap::new();
    let mut misplaced = BTreeMap::new();
    let mut top = 0.0;
    loop {
        gallery.scroll = top;
        let mut commands = gallery.frame(Input::default(), width, HEIGHT, 0.0);
        // Text the screen's edge cuts is scrolled, not in the way: it's
        // looked at on a screen it's wholly on (they overlap by a quarter).
        commands.retain(|c| c.rect.y >= 0.0 && c.rect.bottom() <= HEIGHT);
        let is_text = |kind: &str| matches!(kind, "label" | "text" | "button");
        for fault in texts(&commands, TextRule::default(), &measure, is_text) {
            let key = match &fault {
                Fault::Spills { text, .. } => format!("spills: {text}"),
                Fault::Small { text, .. } => format!("small: {text}"),
                Fault::Collide { a, b, .. } => format!("collide: {a} / {b}"),
            };
            found.entry(key).or_insert(fault.to_string());
        }
        // The page as it lies on the screen now: as wide as the screen,
        // from its top (scrolled up) to its end.
        let page = Rect::new(0.0, -top, width, gallery.content_height);
        let is_box = |kind: &str| matches!(kind, "button" | "text_input" | "panel");
        for fault in boxes(&commands, TextRule::default(), page, is_box) {
            // The same fault on two screens is one: keyed without where.
            let key = match &fault {
                BoxFault::Cross { a, b, .. } => format!("cross: {a} / {b}"),
                BoxFault::Covered { under, over, .. } => format!("covered: {under} / {over}"),
                BoxFault::OffPage { name, .. } => format!("off: {name}"),
                BoxFault::NoRoom { name, .. } => format!("no room: {name}"),
                BoxFault::Unplaced { name, .. } => format!("unplaced: {name}"),
            };
            misplaced.entry(key).or_insert(fault.to_string());
        }
        if top + HEIGHT >= gallery.content_height {
            break;
        }
        top += HEIGHT * 0.75;
    }
    (
        found.into_values().collect(),
        misplaced.into_values().collect(),
    )
}

#[test]
fn the_gallery_keeps_out_of_its_own_way() {
    let mut grown = String::new();
    let mut fewer = String::new();
    for (width, known_texts, known_boxes) in KNOWN {
        let (text, misplaced) = faults(width);
        for (what, faults, known) in [("text", text, known_texts), ("box", misplaced, known_boxes)]
        {
            let list = faults
                .iter()
                .map(|f| {
                    format!(
                        "  {f}
"
                    )
                })
                .collect::<String>();
            // `AUDIT_LIST=1 cargo test -p immediate-gallery --test audit -- --nocapture`
            // lists them all.
            if std::env::var_os("AUDIT_LIST").is_some() {
                println!(
                    "
{width} wide: {} {what} faults
{list}",
                    faults.len()
                );
            }
            if faults.len() > known {
                grown += &format!(
                    "
{width} wide: {} {what} faults, {known} known
{list}",
                    faults.len()
                );
            } else if faults.len() < known {
                fewer += &format!(
                    "{width} wide: {} {what} faults (was {known})
",
                    faults.len()
                );
            }
        }
    }
    assert!(
        grown.is_empty(),
        "the interface gets in its own way:{grown}"
    );
    assert!(
        fewer.is_empty(),
        "fewer faults than KNOWN holds -- bring it down:
{fewer}"
    );
}
