use super::*;
use crate::EditorExt;
use beui::Direction;
use beui::reactive::*;
use beui::styled::*;

struct SidebarRoot;

#[component]
impl crate::BeuiRoot for SidebarRoot {
    #[component]
    fn View(editor: crate::Editor) -> beui::styled::Root {
        let node = {
            let canvas = NodeRef::new();
            editor.frame(&canvas);
            view! {
                <List direction=Direction::Horizontal spacing=Space::None>
                    <ListItem length=100.0>
                        <Frame />
                    </ListItem>
                    <ListItem grow=1.0>
                        <Frame @node_ref={&canvas} />
                    </ListItem>
                </List>
            }
        };
        view! {
            <beui::styled::Root>{node}</beui::styled::Root>
        }
    }
}

#[test]
fn an_editors_content_is_the_node_it_named_not_the_whole_view() {
    let mut session = session::<SidebarRoot>(Uuid::new_v4());
    frame(&mut session, TopBar::Shown);

    session.run(ViewId::MAIN);
    session.run(ViewId::MAIN);

    let content = session.editor().placed().current();
    assert!(
        content.left() >= 99.0,
        "expected the content to start after the sidebar, got {content:?}"
    );
}
