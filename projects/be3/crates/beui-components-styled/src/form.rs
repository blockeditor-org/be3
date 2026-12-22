use beui_components_unstyled as unstyled;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::{Justify, Vec2};

use crate::list::List;
use crate::text::{Text, TextColor, TextSize, TextStyle};
use crate::tokens::Space;

const FIELD_SPACING: Space = Space::Lg;
const ERROR_SPACING: Space = Space::Xs;
const BESIDE_FROM: f32 = 480.0;
const BESIDE_SPACING: Space = Space::Xl;
const STACKED_SPACING: Space = Space::Md;
const LABEL_SPACING: Space = Space::Xs2;
const LABEL_WEIGHT: f32 = 0.55;
const CONTROL_WEIGHT: f32 = 0.45;
const NOTE: TextStyle = TextStyle::CAPTION.color(TextColor::Accent);

#[derive(Clone, Copy)]
struct FormLayout {
    stacked: Memo<bool>,
}

/// Fields and the buttons that send them. Every `Field` in it has its label beside its control
/// once the form is wide enough, and above it until then. `on_submit` runs on Enter in a field
/// and on a button with `submit`; without one, Enter is left to what is around the form (a
/// dialog's confirm). A server-rendered page posts the `name`d fields and `hidden`
/// to `action`, before its script has loaded too.
#[component]
pub fn Form(
    #[prop(default = String::new())] action: Prop<String>,
    #[prop(default = Vec::new())] hidden: Vec<(&'static str, String)>,
    on_submit: Callback<()>,
    #[prop(children)] fields: Build<Children<ListItem>>,
) -> NodeId {
    view! {
        <unstyled::Form action hidden on_submit>||
            <unstyled::Container>|size: ReadSignal<Vec2>| {
                let stacked = create_memo(move || size.get().x < BESIDE_FROM);
                provide_context(FormLayout { stacked });
                view! {
                    <List spacing=FIELD_SPACING children={fields.call()} />
                }
            }</unstyled::Container>
        </unstyled::Form>
    }
}

/// A labelled control of a `Form`: what it is for under its label, and what is wrong with it
/// under the control.
#[component]
pub fn Field(
    label: Prop<String>,
    #[prop(default = String::new())] description: Prop<String>,
    #[prop(default = String::new())] error: Prop<String>,
    children: Child,
) -> NodeId {
    let layout = use_context::<FormLayout>();
    debug_assert!(layout.is_some(), "a `Field` goes in a `Form`");
    let stacked = create_memo(move || layout.is_none_or(|layout| layout.stacked.get()));
    let error = create_memo(move || error.get());
    view! {
        <Labelled label description stacked>
            <List spacing=ERROR_SPACING>
                {children}
                <Show value={move || !error.with(String::is_empty)}>
                    <Text size=TextSize::Sm color=TextColor::Danger>{error}</Text>
                </Show>
            </List>
        </Labelled>
    }
}

/// A label with its description and note, beside a control or above it while `stacked`.
/// `compact` leaves the label all the control does not take.
#[component]
pub(crate) fn Labelled(
    label: Prop<String>,
    description: Prop<String>,
    #[prop(default = String::new())] note: Prop<String>,
    #[prop(default = false)] compact: bool,
    stacked: Memo<bool>,
    children: Child,
) -> NodeId {
    let description = create_memo(move || description.get());
    let note = create_memo(move || note.get());
    let (label_grow, control_grow) = match compact {
        true => (1.0, 0.0),
        false => (LABEL_WEIGHT, CONTROL_WEIGHT),
    };
    let spacing = create_memo(move || match stacked.get() {
        true => STACKED_SPACING.px(),
        false => BESIDE_SPACING.px(),
    });
    view! {
        <unstyled::Stack spacing={spacing} narrow={stacked}>
            <ListItem grow=label_grow>
                <List justify=Justify::Center spacing=LABEL_SPACING>
                    <Text>{label}</Text>
                    <Show value={move || !description.with(String::is_empty)}>
                        <Text style=TextStyle::CAPTION>{description}</Text>
                    </Show>
                    <Show value={move || !note.with(String::is_empty)}>
                        <Text style=NOTE>{note}</Text>
                    </Show>
                </List>
            </ListItem>
            <ListItem grow=control_grow>{children}</ListItem>
        </unstyled::Stack>
    }
}
