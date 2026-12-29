use be_sdk_beui::testing::Host;
use be_sdk_beui::testing::open;
use std::cell::RefCell;

use be_sdk_beui::beui::dock::TabId;
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::{List, Root, Space, Text};
use be_sdk_beui::{BlockInfo, BlockQuery, Editor, OpenRequest};
use be_sdk_shell::Workspace;

use super::*;

thread_local! {
    static WOKEN: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// A workspace with a reader of each block tab's title and one of which tabs are open, each
/// noting what it read as it runs.
#[component]
fn CountedTabs(editor: Editor) -> NodeId {
    let workspace = Workspace::new(editor);
    let tabs = workspace.block_tabs();
    create_effect(move || {
        let open = tabs.with(Vec::len);
        WOKEN.with_borrow_mut(|woken| woken.push(format!("{open} tabs")));
    });
    view! {
        <List spacing=Space::None>
            <ForEach value={tabs}>|tab: TabId| {
                let title = workspace.tab_title(tab);
                create_effect(move || {
                    let title = title.get();
                    WOKEN.with_borrow_mut(|woken| woken.push(title));
                });
                view! {
                    <Text>{""}</Text>
                }
            }</ForEach>
        </List>
    }
}

fn file(index: u128, name: &str) -> BlockInfo {
    let id = Uuid::from_u128(0x3a_1000 + index);
    let mut info = BlockInfo::new(id, SHOWN_TYPE, BlockParent::Root);
    info.set_name(name);
    info
}

#[test]
fn renaming_a_tabs_block_wakes_only_that_tabs_title() {
    let host = Host::default();
    host.set_editable(true);
    let owner = open(&host, Uuid::from_u128(0x3a_0001));
    let editor = *owner;
    let mut test = BeuiTest::<WorkspaceUiRoot>::with_view(owner, move || {
        view! {
            <Root>
                <CountedTabs editor />
            </Root>
        }
    });
    test.run();
    for index in 0..50 {
        let info = file(index, &format!("File {index}"));
        let id = info.id;
        host.set_blocks(BlockQuery::Block(id), vec![info]);
        host.request(be_sdk_beui::ShellRequest::Show(
            be_sdk_beui::ShowRequest::Block(be_sdk_beui::ShowBlock {
                open: be_sdk_beui::OpenRequest {
                    block_id: id,
                    block_type: SHOWN_TYPE,
                    via: None,
                    editor: None,
                    at: None,
                    keyboard: false,
                },
                from: None,
            }),
        ));
        test.run();
    }
    assert!(WOKEN.take().contains(&"50 tabs".to_owned()));

    let renamed = file(7, "Report");
    host.set_blocks(BlockQuery::Block(renamed.id), vec![renamed]);
    test.run();
    assert_eq!(WOKEN.take(), ["Report"]);
}
