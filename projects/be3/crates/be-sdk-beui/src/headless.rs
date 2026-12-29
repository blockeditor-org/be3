use be_lib_stable_hash::HashMap;
use std::cell::{Cell, Ref, RefMut};
use std::rc::Rc;

use be_sdk::headless::HeadlessApp as Core;
use be_sdk::{App, ViewRef};
use be_sdk_api::{EditorInstanceId, ScreenLayout, ScreenPlacement};

use crate::module::Module;
use crate::{BeuiApp, BeuiRoot, Editor, EditorHost, OwnedEditor};

pub type View = Box<dyn FnOnce() -> beui::styled::Root>;

/// An editor made already, in place of the one its opening makes.
pub enum Adopted {
    /// Its frame shows it, with its own view if one is given.
    Editor(OwnedEditor, Option<View>),
    /// Its preview shows it.
    Preview(OwnedEditor),
}

pub struct Drawn {
    pub output: beui::native::FrameOutput,
    pub windows: Vec<(ScreenPlacement, beui::WindowId)>,
    /// Some editor has yet to take in all the input it was sent (`Frame::input_waiting`).
    pub input_waiting: bool,
}

pub struct HeadlessApp {
    core: Core,
    module: Rc<Module>,
    /// The editor of each instance opened.
    editors: HashMap<EditorInstanceId, Rc<Cell<Option<Editor>>>>,
}

impl std::ops::Deref for HeadlessApp {
    type Target = Core;

    fn deref(&self) -> &Core {
        &self.core
    }
}

impl std::ops::DerefMut for HeadlessApp {
    fn deref_mut(&mut self) -> &mut Core {
        &mut self.core
    }
}

impl HeadlessApp {
    pub fn new(id: &str, name: &str, version: &str) -> Self {
        be_sdk_beui_platform_api::runtime().use_bundled_fonts();
        let core = Core::new(id, name, version);
        let module = core.module().local(Module::default);
        Self {
            core,
            module,
            editors: HashMap::default(),
        }
    }

    /// Has `instance` open as an editor of `A` on `host`, showing `adopted` if one is given.
    pub fn adopt<A: BeuiRoot>(
        &mut self,
        instance: EditorInstanceId,
        host: EditorHost,
        adopted: Option<Adopted>,
    ) {
        let editor = Rc::new(Cell::new(None));
        self.editors.insert(instance, Rc::clone(&editor));
        let open = move |opening| {
            let (opened, kept) = BeuiApp::<A>::opened(opening, adopted);
            editor.set(Some(opened));
            kept
        };
        let views = Box::new(BeuiApp::<A>::views);
        self.core.adopt(instance, host, Box::new(open), views);
    }

    pub fn draw(&mut self) -> Option<Drawn> {
        let frames = self.core.draw();
        let input_waiting = frames.iter().any(|(_, frame)| frame.input_waiting);
        let placements: Vec<ScreenPlacement> =
            frames.into_iter().map(|(placement, _)| placement).collect();
        let (output, windows) = self
            .core
            .module()
            .with_handler(|handler| {
                let runner = be_sdk_beui_platform_api::runtime().runner(handler)?;
                let windows: Vec<(ScreenPlacement, beui::WindowId)> = placements
                    .into_iter()
                    .filter_map(|placement| {
                        let window = runner.window(ViewRef {
                            instance: placement.instance,
                            view: placement.view,
                        })?;
                        Some((placement, window))
                    })
                    .collect();
                Some((runner.take_output()?, windows))
            })
            .flatten()?;
        Some(Drawn {
            output,
            windows,
            input_waiting,
        })
    }

    pub fn layout(&self) -> &ScreenLayout {
        self.core.layout()
    }

    pub fn document(&self) -> Option<Ref<'_, beui::native::Document>> {
        Ref::filter_map(self.module.document.borrow(), Option::as_ref).ok()
    }

    pub fn document_mut(&self) -> Option<RefMut<'_, beui::native::Document>> {
        RefMut::filter_map(self.module.document.borrow_mut(), Option::as_mut).ok()
    }

    pub fn host(&self, instance: EditorInstanceId) -> Option<EditorHost> {
        self.core.host(instance)
    }

    pub fn editor(&self, instance: EditorInstanceId) -> Option<Editor> {
        self.core.host(instance)?;
        self.editors.get(&instance)?.get()
    }
}
