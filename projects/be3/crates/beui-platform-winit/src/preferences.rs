use std::sync::{Arc, Mutex};

use be_lib_ui_types::{Motion, PreferenceLayer, TextScale, ThemeKind};
use winit::window::Theme;

#[derive(Default)]
pub(crate) struct SystemPreferences {
    window: Option<ThemeKind>,
    text_scale: Option<TextScale>,
    motion: Option<Motion>,
    desktop: Arc<Mutex<PreferenceLayer>>,
}

impl SystemPreferences {
    pub(crate) fn window_theme(&mut self, theme: Option<Theme>) {
        self.window = theme.map(|theme| match theme {
            Theme::Dark => ThemeKind::Dark,
            Theme::Light => ThemeKind::Light,
        });
    }

    /// Reads what a system tells no window as it changes: as the window opens and as it is focused
    /// again, as after the person was in the system's settings.
    pub(crate) fn read_system(&mut self) {
        self.text_scale = text_scale();
        self.motion = motion();
    }

    pub(crate) fn layer(&self) -> PreferenceLayer {
        let desktop = *self
            .desktop
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        desktop.over(PreferenceLayer {
            theme: self.window,
            system_text: self.text_scale,
            motion: self.motion,
            ..PreferenceLayer::EMPTY
        })
    }

    #[cfg(target_os = "linux")]
    pub(crate) fn watch_desktop(&self, wake: impl Fn() + Send + 'static) {
        let desktop = Arc::clone(&self.desktop);
        let started = std::thread::Builder::new()
            .name("beui-preferences".to_owned())
            .spawn(move || {
                if let Err(error) = pollster::block_on(portal::watch(&desktop, &wake)) {
                    eprintln!("beui: the desktop's appearance settings cannot be read: {error}");
                }
            });
        if let Err(error) = started {
            eprintln!("beui: the desktop's appearance settings are not watched: {error}");
        }
    }

    #[cfg(not(target_os = "linux"))]
    pub(crate) fn watch_desktop(&self, _wake: impl Fn() + Send + 'static) {}
}

/// Windows keeps its "Text size" (Settings, Accessibility) as a percentage.
#[cfg(target_os = "windows")]
fn text_scale() -> Option<TextScale> {
    use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
    use windows_sys::w;

    let mut percent = 0_u32;
    let mut size = size_of::<u32>() as u32;
    // SAFETY: both names end in a nul, and `percent` has room for the `size` bytes asked for.
    // unsafe(ffi)
    let read = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Accessibility"),
            w!("TextScaleFactor"),
            RRF_RT_REG_DWORD,
            std::ptr::null_mut(),
            (&raw mut percent).cast(),
            &raw mut size,
        )
    };
    (read == 0).then(|| TextScale::new(percent as f32 / 100.0))
}

/// The Linux desktop tells its own (`watch_desktop`), and macOS has none that an app
/// may read: its own apps alone follow the text size in its settings.
#[cfg(not(target_os = "windows"))]
fn text_scale() -> Option<TextScale> {
    None
}

/// macOS's "Reduce motion" (System Settings, Accessibility).
#[cfg(target_os = "macos")]
fn motion() -> Option<Motion> {
    objc2_app_kit::NSWorkspace::sharedWorkspace()
        .accessibilityDisplayShouldReduceMotion()
        .then_some(Motion::Instant)
}

/// Windows' "Animation effects" (Settings, Accessibility).
#[cfg(target_os = "windows")]
fn motion() -> Option<Motion> {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW,
    };

    let mut animates: windows_sys::core::BOOL = 1;
    // SAFETY: what this asks for is written as one `BOOL`, which `animates` is.
    // unsafe(ffi)
    let read = unsafe {
        SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&raw mut animates).cast(), 0)
    };
    (read != 0 && animates == 0).then_some(Motion::Instant)
}

/// The Linux desktop tells its own (`watch_desktop`).
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn motion() -> Option<Motion> {
    None
}

#[cfg(target_os = "linux")]
mod portal {
    use std::sync::Mutex;

    use ashpd::desktop::settings::Settings;
    use ashpd::zvariant::OwnedValue;
    use be_lib_ui_types::{Motion, PreferenceLayer, TextScale, ThemeKind};
    use futures_util::StreamExt;

    const APPEARANCE: &str = "org.freedesktop.appearance";
    const COLOR_SCHEME: &str = "color-scheme";
    const REDUCED_MOTION: &str = "reduced-motion";
    /// GNOME's, which its portal and GTK's give too: no setting of the portal's own says it.
    const INTERFACE: &str = "org.gnome.desktop.interface";
    const TEXT_SCALING_FACTOR: &str = "text-scaling-factor";

    pub(super) async fn watch(
        desktop: &Mutex<PreferenceLayer>,
        wake: &impl Fn(),
    ) -> Result<(), ashpd::Error> {
        let settings = Settings::new().await?;
        let changes = settings.receive_setting_changed().await?;
        let mut layer = PreferenceLayer {
            theme: theme(settings.read::<u32>(APPEARANCE, COLOR_SCHEME).await.ok()),
            motion: motion(settings.read::<u32>(APPEARANCE, REDUCED_MOTION).await.ok()),
            system_text: (settings.read::<f64>(INTERFACE, TEXT_SCALING_FACTOR).await)
                .ok()
                .map(text_scale),
            ..PreferenceLayer::EMPTY
        };
        publish(desktop, layer, wake);
        futures_util::pin_mut!(changes);
        while let Some(setting) = changes.next().await {
            let value = setting.value();
            match (setting.namespace(), setting.key()) {
                (APPEARANCE, COLOR_SCHEME) => layer.theme = theme(number(value)),
                (APPEARANCE, REDUCED_MOTION) => layer.motion = motion(number(value)),
                (INTERFACE, TEXT_SCALING_FACTOR) => {
                    layer.system_text = value.downcast_ref::<f64>().ok().map(text_scale);
                }
                _ => continue,
            }
            publish(desktop, layer, wake);
        }
        Ok(())
    }

    fn publish(desktop: &Mutex<PreferenceLayer>, layer: PreferenceLayer, wake: &impl Fn()) {
        *desktop
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = layer;
        wake();
    }

    fn number(value: &OwnedValue) -> Option<u32> {
        value.downcast_ref::<u32>().ok()
    }

    fn text_scale(factor: f64) -> TextScale {
        TextScale::new(factor as f32)
    }

    fn theme(scheme: Option<u32>) -> Option<ThemeKind> {
        match scheme? {
            1 => Some(ThemeKind::Dark),
            2 => Some(ThemeKind::Light),
            _ => None,
        }
    }

    fn motion(reduced: Option<u32>) -> Option<Motion> {
        match reduced? {
            1 => Some(Motion::Instant),
            _ => None,
        }
    }
}
