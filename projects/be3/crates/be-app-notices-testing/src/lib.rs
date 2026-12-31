use be_sdk_beui::Editor;
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;

be_sdk_beui::beui_app!("../manifest.json", {
    notices => NoticesRoot,
});

struct NoticesRoot;

/// Its button has the host say `Knock knock`, whose own button counts here.
#[component]
impl be_sdk_beui::BeuiRoot for NoticesRoot {
    #[component]
    fn View(editor: Editor) -> Root {
        let answered = create_signal(0);
        let ask = move |()| {
            editor.offer("Knock knock", "Answer", move || {
                answered.update(|answered| *answered += 1);
            });
        };
        view! {
            <Root>
                <List spacing=Space::Md>
                    <Button label="Ask" @test_id="notices.ask" on_click={ask} />
                    <Text>{create_memo(move || format!("Answered {}", answered.get()))}</Text>
                </List>
            </Root>
        }
    }
}
