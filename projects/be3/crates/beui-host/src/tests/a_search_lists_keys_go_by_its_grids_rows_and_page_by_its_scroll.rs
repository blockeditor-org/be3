use super::*;
use crate::reactive::*;
use crate::styled::*;
use crate::styled::{Frame, List};
use crate::unstyled::SearchListApi;

const LIST_HEIGHT: f32 = 200.0;

fn items(count: usize) -> Vec<CommandPaletteItem> {
    (0..count)
        .map(|index| CommandPaletteItem {
            key: format!("item{index:02}"),
            title: format!("Item {index:02}"),
            ..CommandPaletteItem::default()
        })
        .collect()
}

/// A search list's field moves the highlight through its rows' `Roving`: in a grid, Up and
/// Down go to the nearest row of tiles as laid out, onto a short last row and back; in a
/// column, PageDown goes as many rows on as its scroll shows.
#[test]
fn a_search_lists_keys_go_by_its_grids_rows_and_page_by_its_scroll() {
    let _root = crate::reactive::RootScope::new();
    let grid = ComponentRef::<SearchListApi<String>>::new();
    let column = ComponentRef::<SearchListApi<String>>::new();
    let (tiles, rows) = (items(7), items(40));
    let document = build_node(move || {
        view! {
            <List direction=Direction::Horizontal spacing=Space::Md>
                <Frame width=Size::Custom(360.0)>
                    <SearchList api={grid} items={tiles} columns=3 on_select={|_: String| {}} />
                </Frame>
                <Frame width=Size::Custom(300.0)>
                    <SearchList
                        api={column}
                        items={rows}
                        list_height={Length::AtMost(Size::Custom(LIST_HEIGHT))}
                        on_select={|_: String| {}}
                    />
                </Frame>
            </List>
        }
    });
    let mut harness = Harness::sized(document, Vec2::new(800.0, 700.0));
    harness.frame(Vec::new());
    harness.frame(Vec::new());
    let press = |harness: &mut Harness, key: Key| {
        harness.key(key, Modifiers::NONE);
        harness.frame(Vec::new());
    };
    let highlighted = |list: ComponentRef<SearchListApi<String>>| list.get().highlighted();

    harness.click(harness.center(grid.get().search()));
    harness.frame(Vec::new());
    assert_eq!(
        highlighted(grid).as_deref(),
        Some("item00"),
        "the first tile starts highlighted"
    );
    press(&mut harness, Key::ArrowDown);
    assert_eq!(
        highlighted(grid).as_deref(),
        Some("item03"),
        "Down goes a row of tiles"
    );
    press(&mut harness, Key::ArrowRight);
    press(&mut harness, Key::ArrowDown);
    assert_eq!(
        highlighted(grid).as_deref(),
        Some("item06"),
        "Down from a tile above a short last row goes to the nearest tile in it"
    );
    press(&mut harness, Key::ArrowUp);
    assert_eq!(
        highlighted(grid).as_deref(),
        Some("item04"),
        "and Up from it to the column it came from"
    );
    for _ in 0..3 {
        press(&mut harness, Key::ArrowRight);
    }
    assert_eq!(
        highlighted(grid).as_deref(),
        Some("item05"),
        "Right stops at its row's end"
    );
    for _ in 0..3 {
        press(&mut harness, Key::ArrowLeft);
    }
    assert_eq!(
        highlighted(grid).as_deref(),
        Some("item03"),
        "and Left at its start"
    );

    harness.click(harness.center(column.get().search()));
    harness.frame(Vec::new());
    assert_eq!(highlighted(column).as_deref(), Some("item00"));
    let row = harness.rect(
        column
            .get()
            .row(&"item00".to_owned())
            .expect("the first row"),
    );
    let shown = (LIST_HEIGHT / row.height()).floor() as usize;
    press(&mut harness, Key::PageDown);
    assert_eq!(
        highlighted(column),
        Some(format!("item{shown:02}")),
        "PageDown goes as many rows on as the list's scroll shows ({shown} of {:.0}px)",
        row.height()
    );
}
