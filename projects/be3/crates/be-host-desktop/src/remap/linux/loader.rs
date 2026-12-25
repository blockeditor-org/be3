use be_lib_ui_types::InputRemap;

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Step {
    Nothing,
    Stop,
    Configure(Vec<u8>),
    Fetch { app: String, module: String },
}

#[derive(Default)]
pub(super) struct Loader {
    loaded: Option<(String, String)>,
    fetching: Option<(String, String)>,
    wanted: Option<InputRemap>,
}

impl Loader {
    /// The module compiled and runs what is wanted now.
    pub(super) fn installed(&mut self, wanted: InputRemap) {
        self.loaded = Some((wanted.app.clone(), wanted.module.clone()));
        self.fetching = None;
        self.wanted = Some(wanted);
    }

    pub(super) fn want(&mut self, wanted: Option<InputRemap>) -> Step {
        // One that failed neither runs nor is on its way.
        let failed = wanted.is_some() && self.loaded.is_none() && self.fetching.is_none();
        if self.wanted == wanted && !failed {
            return Step::Nothing;
        }
        self.wanted.clone_from(&wanted);
        let Some(wanted) = wanted else {
            self.loaded = None;
            self.fetching = None;
            return Step::Stop;
        };
        let source = (wanted.app.clone(), wanted.module.clone());
        if self.loaded.as_ref() == Some(&source) {
            return Step::Configure(wanted.config);
        }
        if self.fetching.as_ref() == Some(&source) {
            return Step::Nothing;
        }
        self.fetching = Some(source);
        Step::Fetch {
            app: wanted.app,
            module: wanted.module,
        }
    }

    /// The module arrived: what is wanted of it, if it is still the one wanted. It stays on its
    /// way while it compiles, until `installed` or `failed`.
    pub(super) fn fetched(&mut self, app: &str, module: &str) -> Option<InputRemap> {
        let wanted = self.wanted.clone()?;
        if wanted.app != app || wanted.module != module {
            return None;
        }
        Some(wanted)
    }

    /// Whether `app`'s `module` is the one wanted now.
    pub(super) fn wants(&self, app: &str, module: &str) -> bool {
        self.wanted
            .as_ref()
            .is_some_and(|wanted| wanted.app == app && wanted.module == module)
    }

    /// Whether this module is on its way.
    pub(super) fn fetching(&self, app: &str, module: &str) -> bool {
        self.fetching
            .as_ref()
            .is_some_and(|(fetching_app, fetching_module)| {
                fetching_app == app && fetching_module == module
            })
    }

    /// The module could not be fetched or loaded: it is neither running nor on its way, so it is
    /// fetched again the next time it is wanted.
    pub(super) fn failed(&mut self) {
        self.loaded = None;
        self.fetching = None;
    }

    pub(super) fn wanted(&self) -> Option<&InputRemap> {
        self.wanted.as_ref()
    }
}

#[cfg(test)]
mod tests;
