//! be-host's host components (be-host-blocks' `hosting`), run in its own runtime.

use std::sync::Arc;

use be_host_blocks::hosting::{HostRunner, Opening};
use be_host_blocks::serving::{AppCatalog, EditorBlock};
use be_sdk_api::EditorInstanceId;
use be_sdk_api::blocks::HostingHere;
use be_sdk_manifest::AppManifest;
use uuid::Uuid;

use crate::ui::KeptHost;

pub(crate) use be_host_blocks::hosting::{HostedTypes, Hosts};

/// be-host's runtime, as what runs host components: with the catalog and the device its
/// components open with.
pub(crate) struct Runtime<'a> {
    pub(crate) catalog: &'a Arc<AppCatalog>,
    pub(crate) client_id: Uuid,
}

impl HostRunner for Runtime<'_> {
    fn editing_and_hosting(&self) -> (Vec<EditorBlock>, Vec<EditorInstanceId>) {
        let (editing, hosting) = be_host_runtime::editing_and_hosting();
        let hosting = hosting
            .into_iter()
            .map(|(_, instance, _)| instance)
            .collect();
        (editing, hosting)
    }

    fn next_instance(&mut self) -> EditorInstanceId {
        crate::editors::app::next_instance()
    }

    fn open(
        &mut self,
        app: &Arc<AppManifest>,
        host: Uuid,
        block: EditorBlock,
        instance: EditorInstanceId,
    ) -> Opening {
        match be_host_runtime::host(app, self.catalog, self.client_id, instance, host, block) {
            be_host_runtime::CreationState::Ready => Opening::Ready,
            be_host_runtime::CreationState::Failed(_) => Opening::Failed,
            be_host_runtime::CreationState::Starting => Opening::Starting,
        }
    }

    fn close(&mut self, app: &Arc<AppManifest>, instance: EditorInstanceId) {
        be_host_runtime::close(&app.identity.id, instance);
    }

    fn set_hosting(&mut self, block: Uuid, hosting: HostingHere) {
        be_host_runtime::set_hosting(block, hosting);
    }
}

/// The blocks `hosts` keeps hosting, by name (their type's, for one not named), for the host
/// menu's Stop.
pub(crate) fn kept(hosts: &Hosts, registry: &crate::editors::EditorRegistry) -> Vec<KeptHost> {
    let mut kept: Vec<KeptHost> = hosts
        .kept()
        .into_iter()
        .map(|kept| {
            let type_name = registry.display_name(kept.block_type).unwrap_or("Untitled");
            KeptHost {
                block: kept.block,
                name: crate::name_of(kept.block, type_name),
                now: kept.now,
            }
        })
        .collect();
    kept.sort_by(|left, right| {
        left.name
            .cmp(&right.name)
            .then(left.block.cmp(&right.block))
    });
    kept
}
