//! Room on screen is cut from an [`Area`](ui_kit_immediate::Area), never
//! made from numbers: a rect built by hand -- `Rect::new(..)`, `Rect { x, .. }`
//! -- is room nothing checks, which is how things come to be drawn over each
//! other. So is an `Area::root(..)` anywhere but a window's host.
//!
//! The code isn't all cut from areas yet. `layout-debt.txt`, at the root of
//! the repository, holds how many hand-built rects each file still has; this
//! fails when a file has more than it holds, so the count can only go down.
//! When a file has fewer, it fails too, until the file is brought down to
//! match: run it with `UPDATE_LAYOUT_DEBT=1` to write the counts as they are.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

/// Where rects may be made from numbers: the area itself, which is what
/// makes them for everything else, and the audit, which works out where
/// things lie and draws nothing.
const EXEMPT: [&str; 2] = [
    "crates/ui-kit-immediate/src/area.rs",
    "crates/ui-kit-immediate/src/audit.rs",
];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name();
        if name == "target" || name.to_string_lossy().starts_with('.') {
            continue;
        }
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// How many rects `source` builds by hand, before its tests.
fn count(source: &str) -> usize {
    let mut code = String::new();
    let mut lines = source.lines().peekable();
    while let Some(line) = lines.next() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("#[cfg(test)]") {
            // The tests, written here: the rest of the file. Tests kept in
            // a file of their own (`mod tests;`) are only that line.
            if lines.peek().is_some_and(|next| next.contains('{')) {
                break;
            }
            lines.next();
            continue;
        }
        if trimmed.starts_with("//") {
            continue;
        }
        code.push_str(line);
        code.push('\n');
    }
    let mut found = code.matches("Rect::new(").count() + code.matches("Area::root(").count();
    // A struct literal: `Rect {` and then a field or `..`.
    let mut rest = code.as_str();
    while let Some(at) = rest.find("Rect {") {
        let before = rest[..at].chars().last();
        let after = rest[at + "Rect {".len()..].trim_start();
        let literal = ["x", "y", "width", "height", ".."].iter().any(|field| {
            after.starts_with(field)
                && after[field.len()..]
                    .chars()
                    .next()
                    .is_some_and(|c| !c.is_alphanumeric() && c != '_')
        });
        // Not a longer name ending in Rect (`ScreenRect {`).
        if literal && !before.is_some_and(|c| c.is_alphanumeric() || c == '_') {
            found += 1;
        }
        rest = &rest[at + 1..];
    }
    found
}

fn current() -> BTreeMap<String, usize> {
    let root = root();
    let mut files = Vec::new();
    for dir in ["crates", "examples"] {
        sources(&root.join(dir), &mut files);
    }
    let mut counts = BTreeMap::new();
    for file in files {
        let name = file
            .strip_prefix(&root)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        if EXEMPT.contains(&name.as_str())
            || name.contains("/tests/")
            || name.ends_with("/tests.rs")
        {
            continue;
        }
        let n = count(&fs::read_to_string(&file).unwrap());
        if n > 0 {
            counts.insert(name, n);
        }
    }
    counts
}

fn recorded(path: &Path) -> BTreeMap<String, usize> {
    fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
        .map(|l| {
            let (n, file) = l.trim().split_once(' ').expect("`count path` per line");
            (file.trim().to_string(), n.parse().expect("a count"))
        })
        .collect()
}

#[test]
fn hand_built_rects_only_ever_go_down() {
    let path = root().join("layout-debt.txt");
    let now = current();
    if std::env::var_os("UPDATE_LAYOUT_DEBT").is_some() {
        let mut text = String::from(
            "# Rects each file still builds by hand rather than cutting from an Area.\n\
             # Only ever lowered: see crates/ui-kit-immediate/tests/layout_debt.rs.\n",
        );
        for (file, n) in &now {
            text += &format!("{n} {file}\n");
        }
        fs::write(&path, text).unwrap();
        return;
    }
    let was = recorded(&path);
    let mut grown = Vec::new();
    let mut paid = Vec::new();
    for file in was
        .keys()
        .chain(now.keys())
        .collect::<std::collections::BTreeSet<_>>()
    {
        let (before, after) = (
            was.get(file).copied().unwrap_or(0),
            now.get(file).copied().unwrap_or(0),
        );
        if after > before {
            grown.push(format!("  {file}: {before} -> {after}"));
        } else if after < before && root().join(file).exists() {
            // A file that isn't there (not in this checkout) owes nothing,
            // and paid nothing either.
            paid.push(format!("  {file}: {before} -> {after}"));
        }
    }
    assert!(
        grown.is_empty(),
        "rects built by hand rather than cut from an Area:\n{}\n\
         cut them from the Area the code was given (Area::take, split, place, float)",
        grown.join("\n")
    );
    assert!(
        paid.is_empty(),
        "fewer rects built by hand than layout-debt.txt holds -- well done; \
         run with UPDATE_LAYOUT_DEBT=1 to bring it down:\n{}",
        paid.join("\n")
    );
}

#[test]
fn literals_and_calls_are_counted_and_names_and_tests_are_not() {
    let source = "
        let a = Rect::new(0.0, 0.0, 1.0, 1.0);
        let b = Rect { y: 2.0, ..a };
        let c = Rect {
            x: 1.0, y: 1.0, width: 1.0, height: 1.0,
        };
        let d = Area::root(a);
        fn e() -> Rect { xs.first() }
        let f = ScreenRect { x: 1.0 };
        // Rect::new(in a comment)
        #[cfg(test)]
        mod elsewhere;
        let g = Rect::new(0.0, 0.0, 1.0, 1.0);
        #[cfg(test)]
        mod tests { fn t() { Rect::new(0.0, 0.0, 1.0, 1.0); } }
    ";
    assert_eq!(count(source), 5);
}
