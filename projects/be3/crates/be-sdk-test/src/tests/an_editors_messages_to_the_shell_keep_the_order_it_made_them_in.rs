use be_sdk_api::DialogAnswer;
use be_sdk_api::shell_types::ShellMessage;
use be_sdk_beui::placer::Placer;
use be_sdk_beui::toolkit::Toolkit;
use beui::styled::Root;

use super::*;

struct OrderRoot;

#[component]
impl BeuiRoot for OrderRoot {
    #[component]
    fn View(editor: Editor) -> Root {
        let dialog = Placer::of(editor);
        dialog.close(DialogAnswer::Dismissed);
        editor.request_paste();
        dialog.close(DialogAnswer::Accepted);
        Toolkit::of(editor).show_details();
        dialog.close(DialogAnswer::Dismissed);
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
        ShellMessage::CloseDialog(DialogAnswer::Accepted) => Some("accepted"),
        ShellMessage::Paste => Some("paste"),
        ShellMessage::Details => Some("details"),
        _ => None,
    });
    assert_eq!(
        told,
        ["dismissed", "accepted", "details", "dismissed", "paste",],
        "kinds are not grouped: the order is the order the editor made them in; a paste \
         asked twice is asked once, at the last ask"
    );
}

test_editor!(OrderRoot);
