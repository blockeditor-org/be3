use be_lib_window_system::clip::Clip;
use be_lib_window_system::clipboard::PasteAnswer;
use be_lib_window_system::file_picker::{FilePickAnswer, FilePickRequest};
use be_lib_window_system::file_saver::{FileSaveAnswer, FileSaveRequest};
use be_lib_window_system::platform::PlatformHandle;
use be_sdk::accesskit::TreeUpdate;
use be_sdk::driver::HostServices;

pub(crate) struct HostPlatform<'a>(pub(crate) &'a mut HostServices);

impl PlatformHandle for HostPlatform<'_> {
    /// Copies the clip whole, since the host never asks the editor back for a representation.
    fn copy(&mut self, clip: Clip) {
        let copying = self.0.host().copying();
        clip.rendered(move |items| {
            if !items.is_empty() {
                copying.copied(items);
            }
        });
    }

    fn paste(&mut self, _formats: &[String], answer: PasteAnswer) {
        self.0.request_paste();
        drop(answer);
    }

    fn shows_keyboard(&self) -> bool {
        true
    }

    fn delivers_paste_shortcut(&self) -> bool {
        true
    }

    fn publish_accessibility(&mut self, _tree: &mut dyn FnMut() -> TreeUpdate) {}

    /// An app picks a file through its editor (be-sdk's `Host::pick_file`), which the host
    /// stores in the editor's block rather than copy it into the app: beui's picker, which
    /// hands over the bytes, is refused.
    fn pick_file(&mut self, _: FilePickRequest, answer: FilePickAnswer) {
        answer.send(Err(PICK_THROUGH_THE_EDITOR.to_owned()));
    }

    fn save_file(&mut self, request: FileSaveRequest, answer: FileSaveAnswer) {
        self.0
            .save_file(request.file, move |save| answer.send(save));
    }
}

/// Why beui's file picker is refused under an app (`Platform::pick_file`).
const PICK_THROUGH_THE_EDITOR: &str = "an app picks a file through its editor (Host::pick_file)";
