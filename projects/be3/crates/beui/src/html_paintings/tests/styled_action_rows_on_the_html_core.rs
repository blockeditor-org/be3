use super::*;
use crate::reactive::view;

#[test]
fn styled_action_rows_on_the_html_core() {
    painting([320, 160], || {
        view! {
            <Root>
                <Frame padding={Padding::all(Space::Md)}>
                    <List spacing=Space::None>
                        <ActionRow label="Inbox" detail="12 unread" />
                        <ActionRow label="Archive" trailing=RowTrailing::Chevron />
                        <ActionRow label="Trash" disabled=true />
                    </List>
                </Frame>
            </Root>
        }
    })
    .snapshot("html_styled_action_rows.browser");
}
