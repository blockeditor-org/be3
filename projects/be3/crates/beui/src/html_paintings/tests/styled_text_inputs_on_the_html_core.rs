use super::*;
use crate::reactive::view;

#[test]
fn styled_text_inputs_on_the_html_core() {
    painting([320, 200], || {
        let title = create_signal("Shopping".to_owned());
        view! {
            <Root>
                <Frame padding={Padding::all(Space::Lg)}>
                    <List spacing=Space::Md>
                        <TextInput value={title} />
                    </List>
                </Frame>
            </Root>
        }
    })
    .snapshot("html_styled_text_inputs.browser");
}
