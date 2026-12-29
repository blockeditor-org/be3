use beui::NodeId;
use beui::reactive::*;
use beui::styled::*;

use crate::Creation;

/// The dialog a block is made with (`BeuiRoot::Creation`), around the fields it is made from:
/// Cancel and Create, which waits for `ready` and is busy until the host has the block.
#[component]
pub fn CreationDialog(
    creation: Creation,
    title: String,
    /// Whether what is chosen makes a block.
    ready: Prop<bool>,
    #[prop(children)] content: Build<Children<ListItem>>,
) -> NodeId {
    let ready = ready.memo();
    let accepted = create_signal(false);
    let accepting = creation.clone();
    view! {
        <DialogBody
            title
            id="creation"
            actions={vec![
                DialogAction::cancel("Cancel"),
                DialogAction::primary("Create", move || {
                    accepted.set(true);
                    accepting.accept();
                })
                .disabled(move || !ready.get())
                .busy(accepted),
            ]}
            on_dismiss={move || creation.cancel()}
        >
            {content.call()}
        </DialogBody>
    }
}
