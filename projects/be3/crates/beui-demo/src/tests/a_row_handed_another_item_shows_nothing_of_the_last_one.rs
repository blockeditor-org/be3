use super::*;

const WINDOW: Vec2 = Vec2::new(700.0, 900.0);

type Prepare = fn(&mut DocumentTest);

/// How the page of the collections is shown before its lists are looked at: each arrangement of
/// the disk, with all its folders open.
const ARRANGED: [(&str, Prepare); 3] = [
    ("", |_| {}),
    ("with all folders open", open_folders),
    ("under headers", |test| {
        open_folders(test);
        test.click("demo.disk.groups");
    }),
];

fn open_folders(test: &mut DocumentTest) {
    reveal(test, "demo.disk.0.row");
    test.click("demo.disk.0.row");
    for _ in 0..3 {
        press_key(test, beui::Key::End);
        for _ in 0..20 {
            press_key(test, beui::Key::ArrowRight);
            press_key(test, beui::Key::ArrowUp);
        }
    }
}

/// Every list of the demo that builds only the rows in view, clicked and pointed at, then scrolled
/// to its end and back: each row there shows an item it was not built for, and nothing tells.
#[test]
fn a_row_handed_another_item_shows_nothing_of_the_last_one() {
    let mut compared = 0;
    for page in PAGES {
        for (arranged, prepare) in ARRANGED {
            if !arranged.is_empty() && page != Page::Tree {
                continue;
            }
            let shown = || {
                let mut test = shown(WINDOW, page);
                prepare(&mut test);
                test.settle();
                test
            };
            let lists = lists(shown().document()).len();
            for at in 0..lists {
                let (mut kept, mut scrolled) = (shown(), shown());
                if !use_rows(&mut kept, at) {
                    continue;
                }
                assert!(use_rows(&mut scrolled, at));
                let (list, scroll) = self::lists(scrolled.document())[at];
                let from = scrolled.document().scroll_offset(scroll);
                for to in [f32::MAX, from + 40.0, f32::MAX, from] {
                    scrolled.document_mut().set_scroll_offset(scroll, to);
                    scrolled.settle();
                }
                // Until neither shows its scrollbar.
                for test in [&mut scrolled, &mut kept] {
                    test.pause(Duration::from_secs(3));
                    test.settle();
                }
                let name = format!("list {at} of {} {arranged}", page.title());
                assert!(scrolled.document().contains(list), "{name}");
                assert_eq!(
                    said(&mut scrolled),
                    said(&mut kept),
                    "what {name} says of its rows"
                );
                assert!(scrolled.painting() == kept.painting(), "what {name} draws");
                compared += 1;
            }
        }
    }
    assert!(compared >= 6, "the demo has {compared} lists that scroll");
}

/// What assistive technology is told, but for how long the lists and an editor's text are, which
/// they learn as they are scrolled.
fn said(test: &mut DocumentTest) -> Vec<String> {
    let tree = test.drive(&["tree"]);
    let lines = tree
        .lines()
        .filter(|line| !line.trim_start().starts_with("Tree at"));
    lines
        .map(
            |line| match line.trim_start().starts_with("MultilineTextInput") {
                true => line.rsplit_once(" size ").map_or(line, |(told, _)| told),
                false => line,
            },
        )
        .map(str::to_owned)
        .collect()
}

/// The lists shown that build only the rows in view, each with the `Offset` it scrolls in.
fn lists(document: &Document) -> Vec<(NodeId, NodeId)> {
    let mut found = Vec::new();
    let mut left = vec![(document.root().expect("the demo built a root"), None)];
    while let Some((node, scroll)) = left.pop() {
        let kind = document.node_kind(node);
        let scroll = match kind {
            "offset" => Some(node),
            _ => scroll,
        };
        if let ("virtual list", Some(scroll)) = (kind, scroll) {
            found.push((node, scroll));
        }
        let within = document.children(node).into_iter().rev();
        left.extend(within.map(|child| (child, scroll)));
    }
    found
}

/// Clicks one row of the list at `at` and points at the next, and answers whether it did: not where
/// the list shows all its rows.
fn use_rows(test: &mut DocumentTest, at: usize) -> bool {
    let (list, scroll) = lists(test.document())[at];
    test.document_mut()
        .reveal(scroll, None, beui::OffsetMove::Jumps);
    test.settle();
    let rows = test.document().children(list);
    let told = test.document().node_properties(list);
    let all = told
        .iter()
        .find(|(name, _)| *name == "rows")
        .expect("a list says its rows");
    if rows.len() < 4 || all.1 == rows.len().to_string() {
        return false;
    }
    let middle = |test: &DocumentTest, row: usize| {
        test.document()
            .node_rect(rows[row])
            .expect("a row shown is placed")
            .center()
    };
    let first = middle(test, 1);
    test.click(first);
    let second = middle(test, 2);
    test.hover(second);
    test.settle();
    true
}
