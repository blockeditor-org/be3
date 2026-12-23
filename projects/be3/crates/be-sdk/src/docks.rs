use std::rc::Rc;

use be_lib_stable_hash::HashMap;

use be_sdk_api::{
    ChildDocks, ChildId, DockDeclaration, DockDeclare, DockHold, DockHosted, DockMessage,
    DockRequest, DockTabPath, DockUpdate, DockViewRequest, EditorInstanceId, ViewId, ViewRef,
};

use crate::EditorHost;
use crate::host::Pushed;

#[derive(Default)]
pub(crate) struct Docks {
    used: bool,
    declared: HashMap<ViewId, Option<DockDeclaration>>,
    sent: HashMap<ViewId, Option<DockDeclaration>>,
    requests: Vec<(ViewId, DockRequest)>,
    /// How many restores each view has asked for.
    restores: HashMap<ViewId, u64>,
    hosted: HashMap<ViewId, DockHosted>,
    closed: Vec<(ViewId, DockTabPath)>,
}

impl EditorHost {
    pub fn declare_dock(&self, view: ViewId, declaration: Option<DockDeclaration>) {
        let mut docks = self.docks.borrow_mut();
        docks.used = true;
        docks.declared.insert(view, declaration);
        drop(docks);
        self.changed_docks();
    }

    pub(crate) fn declares_dock(&self, view: ViewId) -> bool {
        let docks = self.docks.borrow();
        docks.declared.get(&view).is_some_and(Option::is_some)
    }

    pub fn request_dock(&self, view: ViewId, request: DockRequest) {
        let mut docks = self.docks.borrow_mut();
        docks.used = true;
        if matches!(request, DockRequest::Restore(_)) {
            *docks.restores.entry(view).or_default() += 1;
        }
        docks.requests.push((view, request));
        drop(docks);
        self.changed_docks();
    }

    pub fn dock_hosted(&self, view: ViewId) -> Option<DockHosted> {
        self.docks.borrow().hosted.get(&view).cloned()
    }

    /// Whether the root hosts `view`'s dock as it is after every restore the view asked for:
    /// what it hosted before it took the last one has a smaller `DockHosted::restored`.
    pub fn dock_restored(&self, view: ViewId) -> bool {
        let docks = self.docks.borrow();
        let asked = docks.restores.get(&view).copied().unwrap_or(0);
        docks
            .hosted
            .get(&view)
            .is_some_and(|hosted| hosted.restored >= asked)
    }

    pub fn take_dock_closes(&self, view: ViewId) -> Vec<DockTabPath> {
        let mut docks = self.docks.borrow_mut();
        let mut taken = Vec::new();
        docks.closed.retain(|(held, tab)| {
            let here = *held == view;
            if here {
                taken.push(tab.clone());
            }
            !here
        });
        taken
    }

    pub fn child_dock(&self, child: ChildId) -> Option<Rc<DockDeclaration>> {
        self.child_docks.borrow().declared(child)
    }

    /// Hands `take` what `child` and its descendants ask (`ChildDocks::take_requests`).
    pub fn take_child_dock_requests(
        &self,
        child: ChildId,
        take: &mut dyn FnMut(&[ChildId], &DockRequest) -> bool,
    ) {
        if ChildDocks::take_requests(&self.child_docks, child, take) {
            self.changed_docks();
        }
    }

    pub fn host_child_dock(&self, child: ChildId, hold: DockHold) {
        self.mark_docks_used();
        if self.child_docks.borrow_mut().host(child, hold) {
            self.changed_docks();
        }
    }

    pub fn close_child_dock_tab(&self, child: ChildId, tab: DockTabPath) {
        self.mark_docks_used();
        self.child_docks.borrow_mut().close(child, tab);
        self.changed_docks();
    }

    pub fn receive_dock_updates(&self, updates: Vec<DockUpdate>) {
        if updates.is_empty() {
            return;
        }
        let mut docks = self.docks.borrow_mut();
        for update in updates {
            match update {
                DockUpdate::Hosted(hosted) => match hosted.hosted {
                    Some(held) => {
                        docks.hosted.insert(hosted.view, held);
                    }
                    None => {
                        docks.hosted.remove(&hosted.view);
                    }
                },
                DockUpdate::Close(close) => docks.closed.push((close.view, close.tab)),
                DockUpdate::Child(child) => {
                    docks.used = true;
                    self.child_docks.borrow_mut().hear_child(child);
                }
                DockUpdate::ChildRequest(request) => {
                    self.child_docks.borrow_mut().hear_request(request);
                }
            }
        }
        drop(docks);
        self.push(Pushed::Docks);
        self.waker().wake();
    }

    pub(crate) fn uses_docks(&self) -> bool {
        self.docks.borrow().used
    }

    pub(crate) fn hosting_children(&self) -> Vec<ChildId> {
        self.child_docks.borrow().hosting()
    }

    pub(crate) fn mark_docks_used(&self) {
        self.docks.borrow_mut().used = true;
    }

    pub(crate) fn take_dock_messages(&self, instance: EditorInstanceId) -> Vec<DockMessage> {
        let mut docks = self.docks.borrow_mut();
        let docks = &mut *docks;
        let mut messages = Vec::new();
        let mut declared: Vec<_> = docks.declared.iter().collect();
        declared.sort_by_key(|(view, _)| **view);
        for (view, declaration) in declared {
            if docks.sent.get(view) == Some(declaration)
                || (declaration.is_none() && !docks.sent.contains_key(view))
            {
                continue;
            }
            let before = docks.sent.insert(*view, declaration.clone()).flatten();
            let declaration = declaration.clone();
            messages.push(DockMessage::Declare(DockDeclare {
                view: ViewRef {
                    instance,
                    view: *view,
                },
                declaration: declaration.map(|now| now.sent_after(before.as_ref())),
            }));
        }
        for (view, request) in docks.requests.drain(..) {
            messages.push(DockMessage::Request(DockViewRequest {
                view: ViewRef { instance, view },
                request,
            }));
        }
        messages.extend(self.child_docks.borrow_mut().take_messages(instance));
        messages
    }

    fn changed_docks(&self) {
        self.request_frame_in(std::time::Duration::ZERO);
    }
}
