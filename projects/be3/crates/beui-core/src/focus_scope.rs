use crate::document::Document;
use beui_types::NodeId;

/// Where the focus goes back to as each open layer that takes it closes.
#[derive(Default)]
pub struct FocusScopes(Vec<FocusScope>);

struct FocusScope {
    holder: NodeId,
    returns_to: Option<NodeId>,
    /// Whether the layer traps the focus.
    traps: bool,
}

impl Document {
    /// Whether an open layer's scope traps, changed in place, so it still gives the focus back
    /// to what it held before the layer opened.
    pub(crate) fn set_layer_scope_traps(&mut self, holder: NodeId, traps: bool) {
        for scope in &mut self.focus_scopes.0 {
            if scope.holder == holder {
                scope.traps = traps;
            }
        }
    }

    /// Remembers where the focus was as the layer `holder` opens, for `pop_scope` to give back.
    pub(crate) fn push_scope(&mut self, holder: NodeId, traps: bool) {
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
            traps,
        });
    }

    fn scope_of(&self, holder: NodeId) -> Option<usize> {
        self.focus_scopes
            .0
            .iter()
            .position(|scope| scope.holder == holder)
    }

    /// The layer `holder`, on its way out, is open again.
    pub(crate) fn return_to_scope(&mut self, holder: NodeId, traps: bool) {
        if self.scope_of(holder).is_none() {
            self.push_scope(holder, traps);
        }
    }

    /// Refocuses what was focused before only if the focus is still inside `holder`, so a
    /// close that deliberately moved the focus elsewhere keeps it there. While nothing can take
    /// it, as beneath a layer in it that is still open, `holder` keeps it to give back later.
    pub(crate) fn leave_scope(&mut self, holder: NodeId) {
        let Some(at) = self.scope_of(holder) else {
            return;
        };
        let scope = &self.focus_scopes.0[at];
        let takes_back = match self.input.focused {
            Some(focused) => self.is_within(focused, holder),
            None => scope.traps,
        };
        if !takes_back {
            self.focus_scopes.0.remove(at);
            return;
        }
        let target = self
            .input
            .focus_wanted
            .into_iter()
            .chain(scope.returns_to)
            .find(|target| self.contains(*target) && self.focus_valid(*target));
        if target.is_some() {
            self.focus_scopes.0.remove(at);
            self.input.focus_wanted = None;
            self.update_focus(target);
        }
    }

    /// The layer `holder` is gone: what it can't give the focus back to loses it.
    pub(crate) fn pop_scope(&mut self, holder: NodeId) {
        self.leave_scope(holder);
        if let Some(at) = self.scope_of(holder) {
            self.focus_scopes.0.remove(at);
            self.input.focus_wanted = None;
            self.update_focus(None);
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
                None => scope.traps,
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
            .find(|scope| scope.holder != removed && self.is_within(removed, scope.holder))
            .filter(|scope| !scope.traps)
            .and_then(|scope| scope.returns_to)
            .filter(|target| !self.is_within(*target, removed))
    }

    pub(crate) fn return_removed_focus(&mut self, target: NodeId) {
        if self.input.focused.is_none() && self.contains(target) && self.focus_valid(target) {
            self.update_focus(Some(target));
        }
    }
}
