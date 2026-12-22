use beui_components_styled::{Card, Frame, List, Padding, Size, Space, Text, TextColor, TextStyle};
use beui_view::reactive::*;
use beui_view::types::{Align, Align2};

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Notice {
    pub title: String,
    pub detail: String,
}

/// A notice at the top of the simulator's window.
#[component]
pub fn NoticeCard(notice: ReadSignal<Notice>) -> NodeId {
    let title = create_memo(move || notice.with(|notice| notice.title.clone()));
    let detail = create_memo(move || notice.with(|notice| notice.detail.clone()));
    view! {
        <Frame
            padding={Padding::all(Space::Xl2)}
            align={Align2::new(Align::Center, Align::Start)}
        >
            <Card max_width={Some(Size::Dialog)}>
                <List spacing=Space::Sm>
                    <Text style=TextStyle::HEADING>{title}</Text>
                    <Text color=TextColor::Muted>{detail}</Text>
                </List>
            </Card>
        </Frame>
    }
}
