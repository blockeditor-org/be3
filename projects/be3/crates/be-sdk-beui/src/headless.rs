use be_lib_stable_hash::HashMap;
use std::any::Any;
use std::cell::{Ref, RefMut};
use std::rc::Rc;

use be_sdk::headless::HeadlessApp as Core;
use be_sdk::{Instance, ViewRef};
use be_sdk_api::{EditorInstanceId, ScreenLayout, ScreenPlacement};

use crate::instance::BeuiInstance;
use crate::module::Module;
use crate::{Artifacts, BeuiRoot, Creation, Editor, EditorHost, OwnedEditor};

pub type View = Box<dyn FnOnce() -> beui::styled::Root>;

pub enum Adopted {
    Editor(OwnedEditor, Option<View>),
    Preview(OwnedEditor),
    Creation(Creation),
    Artifacts(Artifacts),
}

impl Adopted {
    pub(crate) fn host(&self) -> EditorHost {
        match self {
            Self::Editor(editor, _) | Self::Preview(editor) => editor.host(),
            Self::Creation(creation) => creation.host().clone(),
            Self::Artifacts(artifacts) => artifacts.host().clone(),
        }
    }
}

pub(crate) trait Parts {
    fn editor(&self) -> Option<Editor>;
}

impl<A: BeuiRoot> Parts for BeuiInstance<A> {
    fn editor(&self) -> Option<Editor> {
        BeuiInstance::editor(self)
    }
}

fn parts<A: BeuiRoot>(instance: &dyn Instance) -> &dyn Parts {
    (instance as &dyn Any)
        .downcast_ref::<BeuiInstance<A>>()
        .expect("an adopted instance keeps its root")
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
    // Each instance's downcast to its parts, a plain function pointer taken where it is built.
    #[allow(clippy::type_complexity)]
    access: HashMap<EditorInstanceId, fn(&dyn Instance) -> &dyn Parts>,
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
            access: HashMap::default(),
        }
    }

    pub fn adopt<A: BeuiRoot>(&mut self, instance: EditorInstanceId, adopted: Adopted) {
        let host = adopted.host();
        self.core.adopt(
            instance,
            Box::new(BeuiInstance::<A>::adopting(adopted)),
            host,
        );
        self.access.insert(instance, parts::<A>);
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
                runner.context().windows().set_paints_scrims(true);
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
        self.parts(instance)?.editor()
    }

    fn parts(&self, instance: EditorInstanceId) -> Option<&dyn Parts> {
        let access = self.access.get(&instance)?;
        Some(access(self.core.instance(instance)?))
    }
}
