use crate::contract::{Active, Backend};
use crate::reactive::Child;
use crate::reactive::Prop;
use crate::reactive::component;
use crate::reactive::{ChildValue, ComponentContext, NodeId, ScopeContext};
use crate::types::Color;
use be_lib_window_system::window::SystemBars;

#[component]
pub fn Root(
    clear_color: Prop<Color>,
    title: Option<Prop<String>>,
    #[prop(default = SystemBars::default())] system_bars: Prop<SystemBars>,
    children: Child,
) -> Root {
    Active::root(RootProps {
        clear_color,
        title,
        system_bars,
        children,
    })
}

/// What a core is handed to build a [`Root`].
pub(crate) struct RootProps {
    pub(crate) clear_color: Prop<Color>,
    pub(crate) title: Option<Prop<String>>,
    pub(crate) system_bars: Prop<SystemBars>,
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
