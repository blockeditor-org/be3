use std::path::{Path, PathBuf};
use std::time::Instant;

use be_lib_window_system::app::{Lifecycle, Setup};
use be_wasm_schema_json::Text;
use beui::PreferenceLayer;
use beui::PreferenceSource;
use beui::Rect;
use beui::{Input, WindowId};
use beui_core::context::Context;
use beui_core::program::{FrameTimes, FrameTiming, Program};

pub(crate) struct SavedPreferences<A> {
    program: A,
    path: PathBuf,
    /// Whether the file has been read.
    loaded: bool,
    /// What the file holds, with anything in it this build does not know. None while it has not
    /// been read, and when it could not be: then it is left as it is, for whoever wrote it to
    /// mend, and what is chosen lasts only for the run.
    saved: Option<Text<PreferenceLayer>>,
}

impl<A: Program> SavedPreferences<A> {
    pub(crate) fn new(program: A, path: PathBuf) -> Self {
        Self {
            program,
            path,
            loaded: false,
            saved: None,
        }
    }
}

impl<A: Program> Program for SavedPreferences<A> {
    fn update(&mut self, context: &Context, rect: Rect) {
        if !std::mem::replace(&mut self.loaded, true) {
            match load(&self.path) {
                Ok(loaded) => {
                    context
                        .preferences()
                        .set_layer(PreferenceSource::Program, loaded.value);
                    self.saved = Some(loaded);
                }
                Err(error) => eprintln!(
                    "beui: the preferences in {} could not be read, so what is chosen now is not saved there: {error}",
                    self.path.display()
                ),
            }
        }
        self.program.update(context, rect);
        let chosen = context
            .preferences()
            .layers()
            .layer(PreferenceSource::Program);
        if let Some(saved) = &mut self.saved
            && saved.value != chosen
        {
            saved.value = chosen;
            if let Err(error) = save(&self.path, saved) {
                eprintln!(
                    "beui: the preferences could not be saved to {}: {error}",
                    self.path.display()
                );
            }
        }
    }

    fn setup(&mut self, setup: &Setup) {
        self.program.setup(setup);
    }

    fn renderer_replaced(&mut self, setup: &Setup) {
        self.program.renderer_replaced(setup);
    }

    fn close_requested(&mut self) -> bool {
        self.program.close_requested()
    }

    fn exiting(&mut self, failed: bool) {
        self.program.exiting(failed);
    }

    fn input(
        &mut self,
        window: WindowId,
        input: &Input,
        scale: f32,
        time: Option<Instant>,
    ) -> bool {
        self.program.input(window, input, scale, time)
    }

    fn file_drag(
        &mut self,
        window: WindowId,
        drag: &be_lib_window_system::event::FileDrag,
    ) -> bool {
        self.program.file_drag(window, drag)
    }

    fn opened(&mut self, opened: &be_lib_window_system::opened::Opened) -> bool {
        self.program.opened(opened)
    }

    fn lifecycle(&mut self, change: Lifecycle) {
        self.program.lifecycle(change);
    }

    fn busy(&self) -> Vec<String> {
        self.program.busy()
    }

    fn out_of_step(&self) -> Option<Vec<String>> {
        self.program.out_of_step()
    }

    fn offline(&self) -> Option<bool> {
        self.program.offline()
    }

    fn in_step_due(&self) -> Option<std::time::Instant> {
        self.program.in_step_due()
    }

    fn environment(&self) -> Vec<(String, String)> {
        self.program.environment()
    }

    fn drawing(&self) -> bool {
        self.program.drawing()
    }

    fn request_painting(&mut self) {
        self.program.request_painting();
    }

    fn painting_pending(&self) -> bool {
        self.program.painting_pending()
    }

    fn ask_hit(&mut self, at: beui::Pos2) -> bool {
        self.program.ask_hit(at)
    }

    fn take_hit(&mut self) -> Option<String> {
        self.program.take_hit()
    }

    fn framed(&mut self, frame: &FrameTiming) {
        self.program.framed(frame);
    }

    fn performance(&self) -> Option<String> {
        self.program.performance()
    }

    fn other_frames(&mut self) -> Vec<(String, FrameTimes)> {
        self.program.other_frames()
    }
}

/// The preferences a file holds: none of them set where there is no file yet.
fn load(path: &Path) -> std::io::Result<Text<PreferenceLayer>> {
    match std::fs::read_to_string(path) {
        Ok(text) => be_wasm_schema_json::from_text(&text).map_err(std::io::Error::other),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Text::default()),
        Err(error) => Err(error),
    }
}

fn save(path: &Path, preferences: &Text<PreferenceLayer>) -> std::io::Result<()> {
    if let Some(directory) = path.parent() {
        std::fs::create_dir_all(directory)?;
    }
    let json = preferences.to_text().map_err(std::io::Error::other)?;
    std::fs::write(path, json)
}
