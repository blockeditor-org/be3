#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Arguments {
    pub(crate) dev_workspace: bool,
    /// `--dev-workspace=URL`: the server the dev workspace opens on, instead of the embedded
    /// one. It signs in with the token in `BE_DEV_TOKEN` when that is set, and through the
    /// browser otherwise, as the web build's `?dev-workspace` does.
    pub(crate) dev_server: Option<String>,
    pub(crate) desktop: bool,
    pub(crate) drm: bool,
    pub(crate) login_session: Option<LoginSessionSetup>,
    /// The staged app whose entry point runs as the root guest (crates/be-host/src/root.rs):
    /// be-root (`BE_ROOT`) unless `--root=APP` names another, or none under `--own-ui`, which
    /// runs be-host's own UI (`src/ui`) until it goes (plans/host_as_platform_adapter.md,
    /// 4g7g2d).
    pub(crate) root: Option<String>,
}

impl Default for Arguments {
    fn default() -> Self {
        Self {
            dev_workspace: false,
            dev_server: None,
            desktop: false,
            drm: false,
            login_session: None,
            root: Some(BE_ROOT.to_owned()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum LoginSessionSetup {
    Install(Option<String>),
    Uninstall(Option<String>),
    ApplyChanges,
}

pub(crate) const INSTALL: &str = "--install-login-session";
pub(crate) const UNINSTALL: &str = "--uninstall-login-session";
pub(crate) const APPLY_CHANGES: &str = "--apply-login-session-changes";

pub(crate) const ROOT: &str = "--root=";
pub(crate) const OWN_UI: &str = "--own-ui";

/// The root be-host runs when `--root=APP` names no other: be-root, by its manifest's id
/// (crates/be-root/manifest.json).
pub(crate) const BE_ROOT: &str = "be3.root";

pub(crate) const LINUX: bool = cfg!(target_os = "linux");

pub(crate) const DRM: &str = "drm";

pub(crate) fn parse(
    arguments: &[String],
    platform: Option<&str>,
    linux: bool,
) -> Result<Arguments, String> {
    let mut parsed = Arguments::default();
    let prefix = arguments.get(1).cloned();
    let setup = match arguments.first().map(String::as_str) {
        Some(INSTALL) => Some(LoginSessionSetup::Install(prefix)),
        Some(UNINSTALL) => Some(LoginSessionSetup::Uninstall(prefix)),
        Some(APPLY_CHANGES) => Some(LoginSessionSetup::ApplyChanges),
        _ => None,
    };
    if let Some(setup) = setup {
        if !linux {
            return Err(format!(
                "{} sets be-host up as a Linux login session, which only Linux has; --desktop runs the desktop shell in a window",
                arguments[0]
            ));
        }
        parsed.login_session = Some(setup);
        return Ok(parsed);
    }
    let mut named_root = false;
    let mut own_ui = false;
    for argument in arguments {
        match argument.as_str() {
            "--dev-workspace" => parsed.dev_workspace = true,
            other if other.starts_with("--dev-workspace=") => {
                let url = &other["--dev-workspace=".len()..];
                if url.is_empty() {
                    return Err("--dev-workspace=URL needs the server's address".to_owned());
                }
                parsed.dev_workspace = true;
                parsed.dev_server = Some(url.to_owned());
            }
            "--desktop" => parsed.desktop = true,
            OWN_UI => own_ui = true,
            other if other.starts_with(ROOT) => {
                let app = &other[ROOT.len()..];
                if app.is_empty() {
                    return Err(format!("{ROOT}APP needs the id of a staged app"));
                }
                named_root = true;
                parsed.root = Some(app.to_owned());
            }
            _ => return Err(format!("unknown argument {argument}")),
        }
    }
    if own_ui {
        if named_root {
            return Err(format!(
                "{OWN_UI} runs be-host's own UI in place of a root, so it takes no {ROOT}APP"
            ));
        }
        parsed.root = None;
    }
    if platform == Some(DRM) {
        if !linux {
            return Err(format!(
                "{}={DRM} runs be-host on the displays and input devices themselves, which only Linux can; --desktop runs the desktop shell in a window",
                beui_host::native::environment::PLATFORM
            ));
        }
        parsed.drm = true;
    }
    Ok(parsed)
}

#[cfg(test)]
mod tests;
