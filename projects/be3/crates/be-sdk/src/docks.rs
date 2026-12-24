use std::rc::Rc;

use be_sdk_api::{
    ChildDocks, ChildId, DockDeclaration, DockDeclare, DockHold, DockHosted, DockInstanceRequest,
    DockMessage, DockRequest, DockTabPath, DockUpdate, EditorInstanceId,
};

use crate::EditorHost;
use crate::host::Pushed;

#[derive(Default)]
pub(crate) struct Docks {
    declared: Option<DockDeclaration>,
    sent: Option<DockDeclaration>,
    requests: Vec<DockRequest>,
    /// How many restores the editor has asked for.
    restores: u64,
    hosted: Option<DockHosted>,
    closed: Vec<DockTabPath>,
}

impl EditorHost {
    pub fn declare_dock(&self, declaration: Option<DockDeclaration>) {
        self.docks.borrow_mut().declared = declaration;
        self.changed_docks();
    }

    pub(crate) fn declares_dock(&self) -> bool {
        self.docks.borrow().declared.is_some()
    }

    pub fn request_dock(&self, request: DockRequest) {
        let mut docks = self.docks.borrow_mut();
        if matches!(request, DockRequest::Restore(_)) {
            docks.restores += 1;
        }
        docks.requests.push(request);
        drop(docks);
        self.changed_docks();
    }

    pub fn dock_hosted(&self) -> Option<DockHosted> {
        self.docks.borrow().hosted.clone()
    }

    /// Whether the root hosts the dock as it is after every restore the editor asked for: what
    /// it hosted before it took the last one has a smaller `DockHosted::restored`.
    pub fn dock_restored(&self) -> bool {
        let docks = self.docks.borrow();
        let hosted = docks.hosted.as_ref();
        hosted.is_some_and(|hosted| hosted.restored >= docks.restores)
    }

    pub fn take_dock_closes(&self) -> Vec<DockTabPath> {
        std::mem::take(&mut self.docks.borrow_mut().closed)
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
        if self.child_docks.borrow_mut().host(child, hold) {
            self.changed_docks();
        }
    }

    pub fn close_child_dock_tab(&self, child: ChildId, tab: DockTabPath) {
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
                DockUpdate::Hosted(hosted) => docks.hosted = hosted,
                DockUpdate::Close(tab) => docks.closed.push(tab),
                DockUpdate::Child(child) => {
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

    pub(crate) fn hosting_children(&self) -> Vec<ChildId> {
        self.child_docks.borrow().hosting()
    }

    pub(crate) fn take_dock_messages(&self, instance: EditorInstanceId) -> Vec<DockMessage> {
        let mut docks = self.docks.borrow_mut();
        let docks = &mut *docks;
        let mut messages = Vec::new();
        if docks.sent != docks.declared {
            let before = std::mem::replace(&mut docks.sent, docks.declared.clone());
            let declared = docks.declared.clone();
            messages.push(DockMessage::Declare(DockDeclare {
                instance,
                declaration: declared.map(|now| now.sent_after(before.as_ref())),
            }));
        }
        let requests = docks.requests.drain(..);
        messages.extend(requests.map(|request| {
            DockMessage::Request(DockInstanceRequest { instance, request })
        }));
        messages.extend(self.child_docks.borrow_mut().take_messages(instance));
        messages
    }

    fn changed_docks(&self) {
        self.request_frame_in(std::time::Duration::ZERO);
    }
}
