use std::path::{Path, PathBuf};
use std::time::Instant;

use be_lib_window_system::app::{Lifecycle, Setup};
use be_wasm_schema_json::Text;
use beui::PreferenceLayer;
use beui::PreferenceSource;
use beui::Rect;
use beui::{Input, WindowId};
use beui_core::context::Context;
use beui_core::program::{FrameTimes, Program};

pub(crate) struct SavedPreferences<A> {
    program: A,
    path: PathBuf,
    /// What the file holds, with anything in it this build does not know.
    saved: Option<Text<PreferenceLayer>>,
}

impl<A: Program> SavedPreferences<A> {
    pub(crate) fn new(program: A, path: PathBuf) -> Self {
        Self {
            program,
            path,
            saved: None,
        }
    }
}

impl<A: Program> Program for SavedPreferences<A> {
    fn update(&mut self, context: &Context, rect: Rect) {
        if self.saved.is_none() {
            let loaded = load(&self.path);
            context.set_preference_layer(PreferenceSource::Program, loaded.value);
            self.saved = Some(loaded);
        }
        self.program.update(context, rect);
        let chosen = context.preference_layer(PreferenceSource::Program);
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

    fn exiting(&mut self) {
        self.program.exiting();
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

    fn lifecycle(&mut self, change: Lifecycle) {
        self.program.lifecycle(change);
    }

    fn busy(&self) -> Vec<String> {
        self.program.busy()
    }

    fn out_of_step(&self) -> Option<Vec<String>> {
        self.program.out_of_step()
    }

    fn connected(&self) -> Option<bool> {
        self.program.connected()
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

    fn other_frames(&mut self) -> Vec<(String, FrameTimes)> {
        self.program.other_frames()
    }
}

fn load(path: &Path) -> Text<PreferenceLayer> {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|text| be_wasm_schema_json::from_text(&text).ok())
        .unwrap_or_default()
}

fn save(path: &Path, preferences: &Text<PreferenceLayer>) -> std::io::Result<()> {
    if let Some(directory) = path.parent() {
        std::fs::create_dir_all(directory)?;
    }
    let json = preferences.to_text().map_err(std::io::Error::other)?;
    std::fs::write(path, json)
}
