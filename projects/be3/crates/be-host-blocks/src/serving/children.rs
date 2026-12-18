//! The children an instance placed, as their statuses reach it: those a root reports of an
//! editor it embeds (`Serving::set_forwarded_statuses`), and what each screen of the host's
//! reports (`report_statuses`).

use be_lib_geometry::Vec2;
use be_lib_stable_hash::{HashMap, HashSet};
use be_sdk_api::{
    ChildId, ChildStatus, EditorCapabilities, EditorInstanceId, InteractionMode, MenuEntry,
    ResizeMode, ViewId,
};
use be_sdk_app_host::calls::{EditorCall, Outbound};

use super::Serving;

/// What the host knows of a child an instance placed, which the instance hears as its status.
#[derive(Clone, Debug, PartialEq)]
pub struct HostChildStatus {
    pub child: ChildId,
    pub available: bool,
    pub intrinsic: Option<Vec2>,
    pub active: bool,
    pub interaction: InteractionMode,
    pub capabilities: EditorCapabilities,
    pub resize: ResizeMode,
    pub error: Option<String>,
    pub menu: Vec<be_sdk_api::MenuEntry>,
    pub creation: Option<be_sdk_api::CreationProgress>,
    pub preview: be_sdk_api::ChildPreview,
    pub dialog: be_sdk_api::DialogStatus,
    pub picked: Option<be_sdk_api::BlockPick>,
    pub card: bool,
    pub title: Option<String>,
    pub icon: Option<be_sdk_api::Picture>,
    pub group: Option<String>,
    pub raised: u64,
    pub rung: u64,
    pub minimized: u64,
    pub fullscreen: bool,
    pub notice: Option<String>,
    pub menu_asked: Option<be_sdk_api::MenuAsk>,
}

impl Serving {
    pub fn set_forwarded_statuses(
        &mut self,
        instance: EditorInstanceId,
        region: ViewId,
        statuses: Vec<HostChildStatus>,
    ) -> Vec<Outbound> {
        let Some(entry) = self.blocks.get_mut(&instance) else {
            return Vec::new();
        };
        let reported = entry.state.forwarded_statuses.entry(region).or_default();
        let told = report_statuses(instance, region, reported, statuses);
        if reported.is_empty() {
            entry.state.forwarded_statuses.remove(&region);
        }
        told
    }
}

/// The statuses of the children `instance` placed in its view `region` that changed since
/// `reported`, which now holds them, for the instance to hear.
pub fn report_statuses(
    instance: EditorInstanceId,
    region: ViewId,
    reported: &mut HashMap<ChildId, ChildStatus>,
    statuses: Vec<HostChildStatus>,
) -> Vec<Outbound> {
    let mut changed = Vec::new();
    let live: HashSet<ChildId> = statuses.iter().map(|status| status.child).collect();
    for status in statuses {
        let status = ChildStatus {
            instance,
            view: region,
            child: status.child,
            available: status.available,
            intrinsic: status.intrinsic.map(|size| Vec2 {
                x: size.x,
                y: size.y,
            }),
            active: status.active,
            interaction: status.interaction,
            capabilities: status.capabilities,
            resize: status.resize,
            error: status.error,
            menu: MenuEntry::flatten(&status.menu),
            creation: status.creation,
            preview: status.preview,
            dialog: status.dialog,
            picked: status.picked.clone(),
            card: status.card,
            title: status.title,
            icon: status.icon,
            group: status.group,
            raised: status.raised,
            rung: status.rung,
            minimized: status.minimized,
            fullscreen: status.fullscreen,
            notice: status.notice,
            menu_asked: status.menu_asked,
        };
        if reported.get(&status.child) == Some(&status) {
            continue;
        }
        reported.insert(status.child, status.clone());
        changed.push(status);
    }
    reported.retain(|child, _| live.contains(child));
    match changed.is_empty() {
        true => Vec::new(),
        false => vec![Outbound::Editor(
            instance,
            EditorCall::ChildStatuses(changed),
        )],
    }
}
