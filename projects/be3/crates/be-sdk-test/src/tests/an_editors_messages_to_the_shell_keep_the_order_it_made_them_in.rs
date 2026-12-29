use be_sdk_api::shell_types::ShellMessage;
use be_sdk_api::{DialogAnswer, ViewChange};
use be_sdk_beui::placer::Placer;
use be_sdk_beui::surface::Surface;
use beui::Vec2;
use beui::styled::Root;

use super::*;

struct OrderRoot;

#[component]
impl BeuiRoot for OrderRoot {
    #[component]
    fn View(editor: Editor) -> Root {
        let dialog = Placer::of(editor);
        dialog.close(DialogAnswer::Dismissed);
        editor.pan(Vec2::new(1.0, 0.0));
        dialog.close(DialogAnswer::Accepted);
        Surface::of(editor).fit_now(None);
        dialog.close(DialogAnswer::Dismissed);
        editor.request_paste();
        Surface::of(editor).leave_frame();
        editor.request_paste();
        view! {
            <Root>
                <Text>"Order"</Text>
            </Root>
        }
    }
}

#[test]
fn an_editors_messages_to_the_shell_keep_the_order_it_made_them_in() {
    let mut test = BeuiTest::<OrderRoot>::editing(Uuid::new_v4());
    test.run();

    let told = test.take_shell_messages(|message| match message {
        ShellMessage::CloseDialog(DialogAnswer::Dismissed) => Some("dismissed"),
        ShellMessage::ChangeView(ViewChange::Pan(_)) => Some("view"),
        ShellMessage::ChangeView(ViewChange::Fit) => Some("fit"),
        ShellMessage::CloseDialog(DialogAnswer::Accepted) => Some("accepted"),
        ShellMessage::Paste => Some("paste"),
        ShellMessage::LeaveFrame => Some("leave"),
        _ => None,
    });
    assert_eq!(
        told,
        [
            "dismissed",
            "view",
            "accepted",
            "fit",
            "dismissed",
            "leave",
            "paste",
        ],
        "kinds are not grouped: the order is the order the editor made them in; a paste \
         asked twice is asked once, at the last ask"
    );
}

test_editor!(OrderRoot);
