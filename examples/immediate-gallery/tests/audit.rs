//! The gallery's interface keeps out of its own way: no text runs past the
//! box it was set in or over other text, at a phone's width, a tablet's and
//! a desktop's, from the top of the page to the bottom.
//!
//! It doesn't yet. [`KNOWN`] holds how many faults each width still has;
//! this fails when there are more, so they can only go down. When there are
//! fewer it fails too, until [`KNOWN`] is brought down to match.

use immediate_gallery::Gallery;
use std::collections::BTreeMap;
use ui_kit_immediate::audit::{texts, Fault, TextRule};
use ui_kit_immediate::{Input, Ui};

/// Each width, and the faults it still has.
const KNOWN: [(f32, usize); 3] = [(360.0, 65), (768.0, 9), (1200.0, 4)];
const HEIGHT: f32 = 800.0;

/// Every fault on the page `width` wide, screen by screen, each once.
fn faults(width: f32) -> Vec<String> {
    let measure = Ui::default();
    let mut gallery = Gallery::default();
    // The first frame lays the page out, so its height is known.
    gallery.frame(Input::default(), width, HEIGHT, 0.0);
    let mut found = BTreeMap::new();
    let mut top = 0.0;
    loop {
        gallery.scroll = top;
        let mut commands = gallery.frame(Input::default(), width, HEIGHT, 0.0);
        // Text the screen's edge cuts is scrolled, not in the way: it's
        // looked at on a screen it's wholly on (they overlap by a quarter).
        commands.retain(|c| c.rect.y >= 0.0 && c.rect.bottom() <= HEIGHT);
        let is_text = |kind: &str| kind == "label" || kind == "text";
        for fault in texts(
            &commands,
            TextRule::default(),
            |t, s| measure.text_width(t, s),
            is_text,
        ) {
            let key = match &fault {
                Fault::Spills { text, .. } => format!("spills: {text}"),
                Fault::Small { text, .. } => format!("small: {text}"),
                Fault::Collide { a, b, .. } => format!("collide: {a} / {b}"),
            };
            found.entry(key).or_insert(fault.to_string());
        }
        if top + HEIGHT >= gallery.content_height {
            break;
        }
        top += HEIGHT * 0.75;
    }
    found.into_values().collect()
}

#[test]
fn the_gallery_keeps_out_of_its_own_way() {
    let mut grown = String::new();
    let mut fewer = String::new();
    for (width, known) in KNOWN {
        let faults = faults(width);
        let list = faults
            .iter()
            .map(|f| format!("  {f}\n"))
            .collect::<String>();
        // `AUDIT_LIST=1 cargo test -p immediate-gallery --test audit -- --nocapture`
        // lists them all.
        if std::env::var_os("AUDIT_LIST").is_some() {
            println!("\n{width} wide: {} faults\n{list}", faults.len());
        }
        if faults.len() > known {
            grown += &format!(
                "\n{width} wide: {} faults, {known} known\n{list}",
                faults.len()
            );
        } else if faults.len() < known {
            fewer += &format!("{width} wide: {} (was {known})\n", faults.len());
        }
    }
    assert!(grown.is_empty(), "text over text or out of its box:{grown}");
    assert!(
        fewer.is_empty(),
        "fewer faults than KNOWN holds -- bring it down:\n{fewer}"
    );
}
