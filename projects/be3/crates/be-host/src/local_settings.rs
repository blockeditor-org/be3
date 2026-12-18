//! The settings the host applies itself (projects/be3/guides/blocks/workspaces.md, "Settings the host
//! applies itself"): what the stack's instance holds of them (`apply_held`), and the host's own
//! writes, which go to the instance through the root, applied here and kept on the device, so
//! the seat has them before anyone signs in.

use be_block_content::be_block_model::Document;
use be_block_content::{BlockContent, Layered, Root, SettingsLayer};

use be_host_base::host_state::{HostStateError, HostStateStore};
#[cfg(test)]
pub(crate) use be_host_settings::LayerContents;
pub(crate) use be_host_settings::{Landing, LayerWrite};

pub(crate) trait LocalSettings: Root + Clone + Default + PartialEq {
    fn load(store: &HostStateStore) -> Result<Option<Vec<u8>>, HostStateError>;

    fn save(store: &HostStateStore, content: &[u8]) -> Result<(), HostStateError>;

    fn apply(&self) -> bool;
}

/// A kind of settings the host applies: what is applied.
pub(crate) struct SettingsSync<R> {
    applied: Option<R>,
}

impl<R> Default for SettingsSync<R> {
    fn default() -> Self {
        Self { applied: None }
    }
}

impl<R: LocalSettings + Layered> SettingsSync<R> {
    pub(crate) fn boot(&mut self, store: &HostStateStore) {
        let name = <R as Layered>::NAME;
        match R::load(store) {
            Ok(Some(content)) => match Document::<R>::decode(&content) {
                Ok(content) => {
                    let settings = content.root();
                    settings.apply();
                    self.applied = Some(settings);
                }
                Err(error) => {
                    eprintln!("be-host: the saved {name} settings are unreadable: {error}")
                }
            },
            Ok(None) => {}
            Err(error) => eprintln!("be-host: the saved {name} settings were not read: {error}"),
        }
    }

    pub(crate) fn applied(&self) -> Option<&R> {
        self.applied.as_ref()
    }

    /// What the next writes land on, which they are made of (`Landing::write`): the settings
    /// applied, since the host reads no layer itself.
    pub(crate) fn landing(&self) -> Landing<R> {
        Landing::new(None, self.applied.clone().unwrap_or_default())
    }

    pub(crate) fn receive(&mut self, store: &HostStateStore, settings: R) {
        if self.applied.as_ref() == Some(&settings) {
            return;
        }
        if settings.apply() {
            self.save(store, &settings);
        }
        self.applied = Some(settings);
    }

    /// Applies the settings the stack's instance holds, each layer's (`be3:root`'s
    /// `apply-settings`), as a document's encoding: layered, applied and kept on the device as
    /// any settings are (`receive`). Layers that do not decode change nothing.
    pub(crate) fn apply_held(
        &mut self,
        store: &HostStateStore,
        held: be_wasm_stack_api::LayerSettings,
    ) {
        let decode = |content: Option<Vec<u8>>| {
            content
                .map(|content| Document::<R>::decode(&content).map(|content| content.root()))
                .transpose()
        };
        match (decode(held.every_device), decode(held.this_device)) {
            (Ok(every_device), Ok(this_device)) => {
                let settings =
                    be_block_content::layered(every_device.into_iter().chain(this_device));
                self.receive(store, settings);
            }
            (Err(error), _) | (_, Err(error)) => eprintln!(
                "be-host: the {} settings the stack holds are unreadable: {error}",
                <R as Layered>::NAME
            ),
        }
    }

    pub(crate) fn commit(
        &mut self,
        store: &HostStateStore,
        writes: Vec<(SettingsLayer, LayerWrite<R>)>,
    ) {
        let settings = be_host_settings::written(self.applied.clone(), writes);
        self.save(store, &settings);
        self.applied = Some(settings);
    }

    fn save(&self, store: &HostStateStore, settings: &R) {
        if let Err(error) = R::save(store, &Document::new(settings).encode()) {
            eprintln!(
                "be-host: the {} settings were not saved on this device: {error}",
                <R as Layered>::NAME
            );
        }
    }
}

#[cfg(test)]
mod tests;
