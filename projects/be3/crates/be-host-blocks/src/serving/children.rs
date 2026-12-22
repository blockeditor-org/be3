//! The statuses of the children an instance placed, as its root shows them
//! (`Serving::set_statuses`).

use be_lib_stable_hash::HashSet;
use be_sdk_api::{ChildId, ChildStatus, EditorInstanceId, ViewId};
use be_sdk_app_host::calls::{EditorCall, Outbound};

use super::Serving;

impl Serving {
    /// Takes the statuses of the children `instance` places in its view `view`, every one: those
    /// that changed, for the instance to hear.
    pub fn set_statuses(
        &mut self,
        instance: EditorInstanceId,
        view: ViewId,
        statuses: Vec<ChildStatus>,
    ) -> Vec<Outbound> {
        let Some(entry) = self.blocks.get_mut(&instance) else {
            return Vec::new();
        };
        let reported = entry.state.statuses.entry(view).or_default();
        let live: HashSet<ChildId> = statuses.iter().map(|status| status.child).collect();
        reported.retain(|child, _| live.contains(child));
        let mut changed = Vec::new();
        for status in statuses {
            if reported.get(&status.child) != Some(&status) {
                reported.insert(status.child, status.clone());
                changed.push(status);
            }
        }
        if reported.is_empty() {
            entry.state.statuses.remove(&view);
        }
        match changed.is_empty() {
            true => Vec::new(),
            false => vec![Outbound::Editor(
                instance,
                EditorCall::ChildStatuses(changed),
            )],
        }
    }
}
