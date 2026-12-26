//! What the components that built each node left on it: their records (name and source), and
//! the state they hand callers and tests (`api`).

use be_lib_stable_hash::HashMap;
use beui_tree::component::ComponentRecord;
use beui_types::NodeId;
use std::any::Any;

#[derive(Default)]
pub(crate) struct NodeComponents {
    names: HashMap<NodeId, ComponentNames>,
    states: HashMap<NodeId, Vec<Box<dyn Any>>>,
}

/// Most nodes are one component's, so one record is held without a list.
enum ComponentNames {
    One(ComponentRecord),
    Many(Vec<ComponentRecord>),
}

impl NodeComponents {
    pub(crate) fn name(&mut self, id: NodeId, record: ComponentRecord) {
        let names = match self.names.remove(&id) {
            None => ComponentNames::One(record),
            Some(ComponentNames::One(first)) => ComponentNames::Many(vec![first, record]),
            Some(ComponentNames::Many(mut names)) => {
                names.push(record);
                ComponentNames::Many(names)
            }
        };
        self.names.insert(id, names);
    }

    pub(crate) fn records(&self, id: NodeId) -> &[ComponentRecord] {
        match self.names.get(&id) {
            None => &[],
            Some(ComponentNames::One(record)) => std::slice::from_ref(record),
            Some(ComponentNames::Many(records)) => records,
        }
    }

    pub(crate) fn set_state(&mut self, id: NodeId, state: Box<dyn Any>) {
        self.states.entry(id).or_default().push(state);
    }

    /// The latest state of type `T` a component left on `id`.
    pub(crate) fn state<T: 'static>(&self, id: NodeId) -> Option<&T> {
        self.states
            .get(&id)
            .into_iter()
            .flatten()
            .rev()
            .find_map(|state| state.downcast_ref::<T>())
    }

    /// Forgets a node that has gone.
    pub(crate) fn forget(&mut self, id: NodeId) {
        self.states.remove(&id);
        self.names.remove(&id);
    }
}
