use super::a_block_s_children_show_as_small_or_large_icons::projects;
use super::*;

const COMPACT: &str = "compact-tree";
const COMFORTABLE: &str = "comfortable-tree";

/// The displays the page's menu marks as the one shown.
fn marked(fixture: &Fixture) -> Vec<String> {
    let ids = fixture.test.menu_ids();
    let shown = ids.iter().filter_map(|id| {
        let display = id.strip_prefix("file-tree.display.")?;
        (fixture.test.menu_entry(id).checked == Some(true)).then(|| display.to_owned())
    });
    shown.collect()
}

/// Until one is picked it is by the main pointer, and then as picked, in the page of a folder and in
/// the one above every workspace. Comfortable rows touch, so nothing a finger hits is between them, and in
/// a compact row it hits the menu's button rather than the row, which opens.
#[test]
fn a_tree_is_compact_or_comfortable_as_picked_whatever_points_at_it() {
    let folder_page = || {
        let (folder, inside) = projects();
        let rows = [inside[0].id, inside[1].id];
        (page(folder, inside), rows)
    };
    for on_phone in [false, true] {
        let (mut fixture, rows) = folder_page();
        let (by_pointer, other) = match on_phone {
            true => (COMFORTABLE, COMPACT),
            false => (COMPACT, COMFORTABLE),
        };
        if on_phone {
            let size = Vec2::new(390.0, 800.0);
            fixture.test = fixture.test.with_size(size).on_phone();
            fixture.settle();
        }
        let pitch = |fixture: &Fixture| {
            let [first, second] = rows.map(|row| fixture.row(row));
            let menu = fixture.test.rect_of(&format!("file-tree.{}.more", rows[0]));
            let gap = second.top() - first.bottom();
            (first.height(), gap, menu.width(), menu.height())
        };
        let sizes = |shown: &str| match shown {
            COMPACT if on_phone => (28.0, 2.0, 44.0, 28.0),
            COMPACT => (28.0, 2.0, 20.0, 20.0),
            _ => (44.0, 0.0, 44.0, 44.0),
        };
        assert_eq!(marked(&fixture), [by_pointer]);
        assert_eq!(pitch(&fixture), sizes(by_pointer));
        fixture.show_as(other);
        assert_eq!(marked(&fixture), [other]);
        assert_eq!(pitch(&fixture), sizes(other));

        let displays: &[&str] = match on_phone {
            true => &[COMPACT, COMFORTABLE, "small-icons", "large-icons"],
            false => &[COMFORTABLE],
        };
        let device = if on_phone { "a_phone" } else { "a_desktop" };
        for display in displays {
            fixture.show_as(display);
            let named = display.replace('-', "_");
            fixture
                .test
                .snapshot(&format!("a_folder_on_{device}_as_{named}"));
        }
        if on_phone {
            fixture.show_as(COMFORTABLE);
            fixture.test.body_text(24.0);
            fixture.settle();
            fixture
                .test
                .snapshot("a_folder_on_a_phone_as_comfortable_tree_in_large_text");
        }
    }

    let mut files = phone();
    assert_eq!(marked(&files), [COMFORTABLE]);
    files.show_as(COMPACT);
    assert_eq!(marked(&files), [COMPACT]);
}
