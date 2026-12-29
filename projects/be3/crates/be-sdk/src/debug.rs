use be_sdk_api::Failure;
use be_sdk_api::host_services::guest as host_services;

use crate::{Asked, Editor};

/// The files an app was staged with.
#[derive(Clone, Copy)]
pub struct StagedFiles(Editor);

impl StagedFiles {
    pub fn of(editor: Editor) -> Self {
        Self(editor)
    }

    pub fn list_data(&self) -> Asked<Result<Vec<String>, Failure>> {
        Asked::of(self.0.host().ask(host_services::list_data))
    }

    /// A file the app was staged with (its `app()`'s `data`, under `data/<app id>/`); an
    /// app has no file system of its own.
    pub fn read_data(&self, path: impl Into<String>) -> Asked<Result<Vec<u8>, Failure>> {
        let path = path.into();
        Asked::of(self.0.host().ask(|| host_services::read_data(path)))
    }
}
