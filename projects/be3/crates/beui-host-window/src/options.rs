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
        self.saved_preferences =
            config_directory().map(|directory| directory.join(program).join("preferences.json"));
        self
    }
}

fn config_directory() -> Option<std::path::PathBuf> {
    let variable = |name: &str| {
        std::env::var_os(name)
            .filter(|value| !value.is_empty())
            .map(std::path::PathBuf::from)
    };
    if cfg!(target_os = "windows") {
        return variable("APPDATA");
    }
    if cfg!(target_os = "macos") {
        return variable("HOME").map(|home| home.join("Library/Application Support"));
    }
    variable("XDG_CONFIG_HOME").or_else(|| variable("HOME").map(|home| home.join(".config")))
}
