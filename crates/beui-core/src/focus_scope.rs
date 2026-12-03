use crate::document::Document;
use beui_types::NodeId;

#[derive(Default)]
pub struct FocusScopes(Vec<FocusScope>);

struct FocusScope {
    holder: NodeId,
    returns_to: Option<NodeId>,
    layer: Option<bool>,
}

impl Document {
    /// For anything other than a layer that takes the focus for a while (be-host's region
    /// when an app asks for the keyboard): remembers where the focus was, to give it back on
    /// `pop_focus_scope`. Open layers push and pop their own.
    pub fn push_focus_scope(&mut self, holder: NodeId) {
        self.push_scope(holder, None);
    }

    /// Refocuses what was focused before only if the focus is still inside `holder`, so a
    /// close that deliberately moved the focus elsewhere keeps it there.
    pub fn pop_focus_scope(&mut self, holder: NodeId) {
        self.pop_scope(holder);
    }

    pub(crate) fn push_layer_scope(&mut self, holder: NodeId, traps: bool) {
        self.push_scope(holder, Some(traps));
    }

    /// Whether an open layer's scope traps, changed in place, so it still gives the focus back
    /// to what it held before the layer opened.
    pub(crate) fn set_layer_scope_traps(&mut self, holder: NodeId, traps: bool) {
        for scope in &mut self.focus_scopes.0 {
            if scope.holder == holder && scope.layer.is_some() {
                scope.layer = Some(traps);
            }
        }
    }

    fn push_scope(&mut self, holder: NodeId, layer: Option<bool>) {
        let returns_to = match self.input.focused {
            Some(focused) if self.is_within(focused, holder) => self
                .input
                .focus_before
                .filter(|before| !self.is_within(*before, holder)),
            focused => focused,
        };
        self.focus_scopes.0.retain(|scope| scope.holder != holder);
        self.focus_scopes.0.push(FocusScope {
            holder,
            returns_to,
            layer,
        });
    }

    pub(crate) fn pop_scope(&mut self, holder: NodeId) {
        let Some(at) = self
            .focus_scopes
            .0
            .iter()
            .position(|scope| scope.holder == holder)
        else {
            return;
        };
        let scope = self.focus_scopes.0.remove(at);
        let takes_back = match self.input.focused {
            Some(focused) => self.is_within(focused, holder),
            None => scope.layer == Some(true),
        };
        if !takes_back {
            return;
        }
        let target = self
            .input
            .focus_wanted
            .take()
            .into_iter()
            .chain(scope.returns_to)
            .find(|target| self.contains(*target) && self.focus_valid(*target));
        match (target, scope.layer) {
            (Some(target), _) => self.update_focus(Some(target)),
            (None, Some(_)) if self.input.focused.is_some() => self.update_focus(None),
            (None, _) => {}
        }
    }

    pub(crate) fn forget_focus_scope(&mut self, holder: NodeId) {
        self.focus_scopes.0.retain(|scope| scope.holder != holder);
    }

    pub(crate) fn note_focus_outside_scopes(&mut self, focus: NodeId) {
        if self.root.is_none_or(|root| !self.is_within(focus, root)) {
            return;
        }
        let outside: Vec<bool> = self
            .focus_scopes
            .0
            .iter()
            .map(|scope| !self.is_within(focus, scope.holder))
            .collect();
        for (scope, outside) in self.focus_scopes.0.iter_mut().zip(outside) {
            if outside {
                scope.returns_to = Some(focus);
            }
        }
    }

    pub(crate) fn returns_on_removal(&self, removed: NodeId) -> Option<NodeId> {
        self.focus_scopes
            .0
            .iter()
            .filter(|scope| self.contains(scope.holder) && self.is_within(scope.holder, removed))
            .filter(|scope| match self.input.focused {
                Some(focused) => self.is_within(focused, scope.holder),
                None => scope.layer == Some(true),
            })
            .find_map(|scope| {
                scope
                    .returns_to
                    .filter(|target| !self.is_within(*target, removed))
            })
            .or_else(|| self.returns_from_passing_layer(removed))
    }

    fn returns_from_passing_layer(&self, removed: NodeId) -> Option<NodeId> {
        let focused = self.input.focused?;
        if !self.is_within(focused, removed) {
            return None;
        }
        self.focus_scopes
            .0
            .iter()
            .rev()
            .filter(|scope| scope.holder != removed && self.is_within(removed, scope.holder))
            .find(|scope| scope.layer.is_some())
            .filter(|scope| scope.layer == Some(false))
            .and_then(|scope| scope.returns_to)
            .filter(|target| !self.is_within(*target, removed))
    }

    pub(crate) fn return_removed_focus(&mut self, target: NodeId) {
        if self.input.focused.is_none() && self.contains(target) && self.focus_valid(target) {
            self.update_focus(Some(target));
        }
    }
}
