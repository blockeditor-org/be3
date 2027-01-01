//! The field something is named in where its name stands.

use crate::frame::{Border, ColorRole, Frame, Radius};
use crate::list::List;
use crate::text::TextSize;
use crate::text_area::{FieldText, text_area_geometry};
use crate::text_input::FieldFace;
use crate::tokens::{Padding, Size, Space, Stroke};
use beui_components_unstyled as unstyled;
use beui_components_unstyled::{NameEnd, TextInputApi, TextInputHandle, TextRowHandle};
use beui_view::reactive::*;
use beui_view::types::{Align, Direction, TextMark};

/// Takes its room from the field, so that the name stays where it was.
const OUTLINE: Stroke = Stroke::Hairline;

/// Edits what is called `name` where that name stands, in a row `height` high that had `padding`
/// before it (`unstyled::NameField`).
#[component]
pub fn NameField(
    #[prop(default = ComponentRef::new())] api: ComponentRef<TextInputApi>,
    name: String,
    #[prop(default = String::from("Name"))] label: Prop<String>,
    /// Whether everything is selected as it opens.
    #[prop(default = true)]
    select: bool,
    height: Prop<Size>,
    padding: Space,
    /// What is marked of the text.
    #[prop(default = Vec::new())]
    marks: Prop<Vec<TextMark>>,
    on_focus: Callback<()>,
    on_end: Callback<NameEnd>,
) -> NodeId {
    let height = height.memo();
    let height = create_memo(move || Size::Custom(height.get().px() - 2.0 * OUTLINE.px()));
    let padding = Padding::horizontal(Space::Custom(padding.px() - OUTLINE.px()));
    view! {
        <unstyled::NameField
            api
            name
            label
            select
            on_focus
            on_end
            geometry={text_area_geometry(TextSize::Body, padding)}
            text={move |row: TextRowHandle| view! {
                <FieldText row marks={marks.clone()} />
            }}
        >|handle: TextInputHandle|
            <FieldFace handle>
                <Frame padding={Padding::vertical(Space::Custom(OUTLINE.px()))}>
                    <Frame
                        height
                        fill=ColorRole::Control
                        border={Border::new(ColorRole::Accent).width(OUTLINE)}
                        radius=Radius::Row
                    >
                        <List
                            direction=Direction::Horizontal
                            align=Align::Center
                            spacing=Space::None
                        >
                            <ListItem grow=1.0>{handle.field}</ListItem>
                        </List>
                    </Frame>
                </Frame>
            </FieldFace>
        </unstyled::NameField>
    }
}
