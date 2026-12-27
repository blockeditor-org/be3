use crate::contract::{Active, Backend};
use crate::reactive::Child;
use crate::reactive::Prop;
use crate::reactive::component;
use crate::reactive::{ChildValue, ComponentContext, NodeId, ScopeContext};
use crate::types::Color;
use be_lib_window_system::window::{Readiness, SystemBars};

/// `ready` is what the main window has to show so far: a platform that can keeps it unseen while
/// that is nothing, whatever the system shows meanwhile (Android's splash screen, no window yet on
/// a desktop). A further window shows as it opens.
#[component]
pub fn Root(
    clear_color: Prop<Color>,
    title: Option<Prop<String>>,
    #[prop(default = SystemBars::default())] system_bars: Prop<SystemBars>,
    #[prop(default = Readiness::Ready)] ready: Prop<Readiness>,
    children: Child,
) -> Root {
    Active::root(RootProps {
        clear_color,
        title,
        system_bars,
        ready,
        children,
    })
}

/// What a core is handed to build a [`Root`].
pub(crate) struct RootProps {
    pub(crate) clear_color: Prop<Color>,
    pub(crate) title: Option<Prop<String>>,
    pub(crate) system_bars: Prop<SystemBars>,
    pub(crate) ready: Prop<Readiness>,
    pub(crate) children: Child,
}

pub struct Root {
    child: NodeId,
}

impl ChildValue for Root {
    fn finish_component(&mut self, component: &ComponentContext, scope: &ScopeContext) {
        if component.has_extensions() {
            self.child.finish_component(component, scope);
        }
    }
}

impl Root {
    pub fn child(&self) -> NodeId {
        self.child
    }

    pub fn holding(self, child: NodeId) -> Root {
        Root { child }
    }
}

impl Root {
    pub(crate) fn holding_child(child: NodeId) -> Root {
        Root { child }
    }
}
