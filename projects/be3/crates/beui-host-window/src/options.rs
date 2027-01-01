use beui::Vec2;

/// What a program asks of where it runs on the native core: its window's name and size,
/// where its preferences are kept between runs, and natively the extensions its device needs
/// and the platforms it may run on besides the window's own.
pub struct RunOptions {
    pub program_id: Option<String>,
    pub size: Vec2,
    pub saved_preferences: Option<std::path::PathBuf>,
    #[cfg(not(target_arch = "wasm32"))]
    pub device_extensions: &'static [&'static std::ffi::CStr],
    #[cfg(not(target_arch = "wasm32"))]
    pub platforms: Vec<DrawnPlatform>,
    /// Whether the program shows itself in space where `BEUI_LAYERS` asks for it
    /// (`asked_for_space`), so no layer does.
    #[cfg(not(target_arch = "wasm32"))]
    pub shows_space: bool,
}

/// A platform to run a program on, with what loads the program's renderer on the window it opens.
#[cfg(not(target_arch = "wasm32"))]
pub struct DrawnPlatform {
    pub platform: Box<dyn be_lib_window_system::platform::Platform>,
    pub load: beui_runner::renderer::Load,
}

impl Default for RunOptions {
    fn default() -> Self {
        Self {
            program_id: None,
            size: Vec2::new(1280.0, 800.0),
            saved_preferences: None,
            #[cfg(not(target_arch = "wasm32"))]
            device_extensions: &[],
            #[cfg(not(target_arch = "wasm32"))]
            platforms: Vec::new(),
            #[cfg(not(target_arch = "wasm32"))]
            shows_space: false,
        }
    }
}

impl RunOptions {
    /// Keeps the program's preferences in `program`'s directory of the user's configuration.
    pub fn saving_preferences(mut self, program: &str) -> Self {
        self.saved_preferences = be_lib_directories::Directories::of(program)
            .map(|directories| directories.configuration.join("preferences.json"));
        self
    }
}
