use std::rc::Rc;

use be_sdk_api::{
    ChildDocks, ChildId, ChildTree, DockDeclaration, DockDeclare, DockEdit, DockHold, DockHosted,
    DockInstanceEdit, DockInstanceRequest, DockMessage, DockNodeId, DockRefusal, DockRequest,
    DockTabEvent, DockTreeNode, DockUpdate, EditorInstanceId, OwnedTree,
};

use crate::host::Host;
use crate::live::Subject;
use crate::surface::Surface;

#[derive(Default)]
pub(crate) struct Docks {
    declared: Option<DockDeclaration>,
    sent: Option<DockDeclaration>,
    /// The dock's layout tree, and what the editor changed of it that is yet to be sent.
    tree: OwnedTree,
    edits: Vec<DockEdit>,
    requests: Vec<DockRequest>,
    hosted: Option<DockHosted>,
    events: Vec<DockTabEvent>,
    /// Something of it, or of its children's, is yet to be sent. The commit of the frame that
    /// changed it carries it.
    owed: bool,
}

impl Surface {
    pub fn declare_dock(&self, declaration: Option<DockDeclaration>) {
        self.0.host().docks.borrow_mut().declared = declaration;
        self.0.host().changed_docks();
    }

    /// The nodes of the dock's layout tree, as the root has it once it heard of every change.
    pub fn dock_nodes(&self) -> Vec<DockTreeNode> {
        self.0.host().docks.borrow().tree.nodes().cloned().collect()
    }

    /// Changes the dock's layout tree: puts these nodes in it and takes those away, or neither
    /// where it would be no tree. Whether that changed it. The root has the last word: what it
    /// changed meanwhile stays, so an editor looks at the tree again after each change it hears of.
    pub fn edit_dock(
        &self,
        put: Vec<DockTreeNode>,
        gone: Vec<DockNodeId>,
    ) -> Result<bool, DockRefusal> {
        let host = self.0.host();
        let mut docks = host.docks.borrow_mut();
        let Some(edit) = docks.tree.change(put, gone)? else {
            return Ok(false);
        };
        docks.edits.push(edit);
        drop(docks);
        host.changed_docks();
        Ok(true)
    }

    pub fn request_dock(&self, request: DockRequest) {
        self.0.host().docks.borrow_mut().requests.push(request);
        self.0.host().changed_docks();
    }

    pub fn dock_hosted(&self) -> Option<DockHosted> {
        self.0.host().docks.borrow().hosted.clone()
    }

    pub fn take_dock_events(&self) -> Vec<DockTabEvent> {
        std::mem::take(&mut self.0.host().docks.borrow_mut().events)
    }

    pub fn child_dock(&self, child: ChildId) -> Option<Rc<DockDeclaration>> {
        self.0.host().child_docks.borrow().declared(child)
    }

    /// The layout trees of `child`'s dock and of those within it (`ChildDocks::trees`).
    pub fn child_dock_trees(&self, child: ChildId) -> Vec<ChildTree> {
        self.0.host().child_docks.borrow().trees(child)
    }

    /// Whether `child`, or one within it, changed a layout tree since the last call.
    pub fn take_child_dock_edited(&self, child: ChildId) -> bool {
        self.0.host().child_docks.borrow_mut().take_edited(child)
    }

    /// Changes the layout tree `tree` of a child's as the user did.
    pub fn change_child_dock(
        &self,
        tree: u64,
        put: Vec<DockTreeNode>,
        gone: Vec<DockNodeId>,
    ) -> Result<(), DockRefusal> {
        if self.0.host().child_docks.borrow_mut().change(tree, put, gone)? {
            self.0.host().changed_docks();
        }
        Ok(())
    }

    /// What `child` and those within it asked since the last call.
    pub fn take_child_dock_requests(&self, child: ChildId) -> Vec<DockRequest> {
        ChildDocks::take_requests(&self.0.host().child_docks, child)
    }

    pub fn host_child_dock(&self, child: ChildId, hold: DockHold) {
        if self.0.host().child_docks.borrow_mut().host(child, hold) {
            self.0.host().changed_docks();
        }
    }

    pub fn tell_child_dock(&self, child: ChildId, event: DockTabEvent) {
        self.0.host().child_docks.borrow_mut().tell(child, event);
        self.0.host().changed_docks();
    }
}

impl Host {
    pub(crate) fn declares_dock(&self) -> bool {
        self.docks.borrow().declared.is_some()
    }

    pub fn receive_dock_updates(&self, updates: Vec<DockUpdate>) {
        if updates.is_empty() {
            return;
        }
        let mut docks = self.docks.borrow_mut();
        for update in updates {
            match update {
                DockUpdate::Hosted(hosted) => docks.hosted = hosted,
                DockUpdate::Event(event) => docks.events.push(event),
                DockUpdate::Edit(edit) => {
                    if let Err(why) = docks.tree.hear(&edit) {
                        eprintln!("the root's change of the dock was not made: {why:?}");
                    }
                }
                child => self.child_docks.borrow_mut().hear(child),
            }
        }
        drop(docks);
        self.told().changed(Subject::Docks);
        self.waker.wake();
    }

    pub(crate) fn hosting_children(&self) -> Vec<ChildId> {
        self.child_docks.borrow().hosting()
    }

    pub(crate) fn take_dock_messages(&self, instance: EditorInstanceId) -> Vec<DockMessage> {
        let mut docks = self.docks.borrow_mut();
        let docks = &mut *docks;
        docks.owed = false;
        let mut messages = Vec::new();
        if docks.sent != docks.declared {
            let before = std::mem::replace(&mut docks.sent, docks.declared.clone());
            let declared = docks.declared.clone();
            messages.push(DockMessage::Declare(DockDeclare {
                instance,
                declaration: declared.map(|now| now.sent_after(before.as_ref())),
            }));
        }
        let edits = docks.edits.drain(..);
        messages.extend(edits.map(|edit| DockMessage::Edit(DockInstanceEdit { instance, edit })));
        let requests = docks.requests.drain(..);
        messages.extend(
            requests.map(|request| DockMessage::Request(DockInstanceRequest { instance, request })),
        );
        messages.extend(self.child_docks.borrow_mut().take_messages(instance));
        messages
    }

    fn changed_docks(&self) {
        self.docks.borrow_mut().owed = true;
    }

    pub(crate) fn owes_docks(&self) -> bool {
        self.docks.borrow().owed
    }
}
