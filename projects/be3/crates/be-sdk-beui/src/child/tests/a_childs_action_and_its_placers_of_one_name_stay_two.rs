use super::*;
use be_sdk_beui::testing::Host;
use be_sdk_beui::testing::open;

use be_sdk_api::shell_types::ShellMessage;
use be_sdk_api::{ChildId, MenuAction, MenuEntry, ViewState};

/// A menu that shows a child's action beside its placer's own of the same name publishes both,
/// each enabled as its editor says, and a pick of the child's runs there.
#[test]
fn a_childs_action_and_its_placers_of_one_name_stay_two() {
    let host = Host::default();
    let editor = open(&host, Uuid::nil());
    let _root = RootScope::new();
    let details = ViewState {
        actions: vec![be_sdk::Action {
            id: "details".to_owned(),
            label: "File details".to_owned(),
            enabled: true,
            ..Default::default()
        }],
        menu: vec![MenuEntry::Action(MenuAction {
            id: "details".to_owned(),
            ..MenuAction::default()
        })],
    };
    let own = Action::new("details", "File details", || {})
        .enabled(false)
        .detached();
    let mut nodes = vec![MenuNode::action(&own)];
    let mut mirror = MenuMirror::new(run_actions(*editor));
    let of = ActionOf::Child(ChildId(4));
    nodes.extend(
        mirror
            .update(Some(of.clone()), &details)
            .expect("its first"),
    );

    let published = crate::beui_frame::published_menu(&nodes);
    let enabled: Vec<_> = published
        .actions
        .iter()
        .map(|action| action.enabled)
        .collect();
    assert_eq!(enabled, [false, true]);
    let [_, MenuEntry::Action(childs)] = &published.menu[..] else {
        panic!("both are listed: {:?}", published.menu);
    };
    host.take_told();
    crate::beui_frame::run_menu_pick(&RefCell::new(nodes), &childs.id);
    let runs: Vec<_> = host
        .take_told()
        .into_iter()
        .filter_map(|message| match message {
            ShellMessage::RunAction(run) => Some((run.of, run.id)),
            _ => None,
        })
        .collect();
    assert_eq!(runs, [(of, "details".to_owned())]);
}
