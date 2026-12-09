use be_sdk_api::{EditorInstanceId, FileSave};

use crate::{EditorHost, SavedFile};

pub struct HostServices {
    launched: EditorHost,
    host: EditorHost,
}

impl HostServices {
    pub fn new(host: EditorHost) -> Self {
        Self {
            launched: host.clone(),
            host,
        }
    }

    pub fn host(&self) -> &EditorHost {
        &self.host
    }

    pub fn serve(&mut self, instance: EditorInstanceId) {
        if let Some(host) = self
            .launched
            .module()
            .and_then(|module| module.host(instance))
        {
            self.host = host;
        }
    }

    pub fn copy(&mut self, items: Vec<be_sdk_api::OfferedClipItem>, render: crate::ClipRender) {
        self.host.copy(items, render);
    }

    pub fn request_paste(&mut self) {
        self.host.request_paste();
    }

    pub fn save_file(&mut self, file: SavedFile, answer: impl FnOnce(FileSave) + 'static) {
        let asked = self.host.save_file(file);
        self.host.then(asked, answer);
    }
}
