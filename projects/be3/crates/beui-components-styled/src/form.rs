use beui_components_unstyled as unstyled;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::{Justify, Vec2};

use crate::list::List;
use crate::stack::Stack;
use crate::text::{Text, TextColor, TextSize, TextStyle, Weight};
use crate::tokens::Space;

const FIELD_SPACING: Space = Space::Lg;
const ERROR_SPACING: Space = Space::Xs;
const BESIDE_FROM: f32 = 300.0;
const BESIDE_SPACING: Space = Space::Xl;
const STACKED_SPACING: Space = Space::Md;
const LABEL_SPACING: Space = Space::Xs2;
const WEIGHTS: (f32, f32) = (0.35, 0.65);
const NOTE: TextStyle = TextStyle::CAPTION.color(TextColor::Accent);
const WARNING: TextStyle = TextStyle::CAPTION.color(TextColor::Warning);

/// The form around a control, whose fields it fills.
#[derive(Clone, Copy)]
struct FormLayout {
    stacked: Memo<bool>,
}

/// Fields and the buttons that send them. A form that is sent (it has `on_submit` or an `action`)
/// has each `Field`'s label above its control, which fills the form; one whose fields apply as
/// they change has it beside the control once the form is wide enough. `on_submit` runs on Enter
/// in a field and on a button with `submit`; without one, Enter is left to what is around the
/// form (a dialog's confirm). A server-rendered page posts the `name`d fields and `hidden` to
/// `action`, before its script has loaded too.
#[component]
pub fn Form(
    #[prop(default = String::new())] action: Prop<String>,
    #[prop(default = Vec::new())] hidden: Vec<(&'static str, String)>,
    on_submit: Callback<()>,
    #[prop(children)] fields: Build<Children<ListItem>>,
) -> NodeId {
    let sent =
        !on_submit.is_empty() || !matches!(&action, Prop::Static(action) if action.is_empty());
    view! {
        <unstyled::Form action hidden on_submit>||
            <unstyled::Container>|size: ReadSignal<Vec2>| {
                let stacked = create_memo(move || sent || size.get().x < BESIDE_FROM);
                provide_context(FormLayout { stacked });
                view! {
                    <List spacing=FIELD_SPACING children={fields.call()} />
                }
            }</unstyled::Container>
        </unstyled::Form>
    }
}

/// Whether what is being built is in a `Form`, whose controls fill the room their fields give.
pub(crate) fn in_form() -> bool {
    use_context::<FormLayout>().is_some()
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
    let error = error.memo();
    view! {
        <Labelled label description weights=WEIGHTS stacked>
            <List spacing=ERROR_SPACING>
                {children}
                <Show value={move || !error.with(String::is_empty)}>
                    <Text size=TextSize::Detail color=TextColor::Danger>{error}</Text>
                </Show>
            </List>
        </Labelled>
    }
}

/// A label with its description, note and warning, beside a control or above it while `stacked`.
/// `weights` are the label's and the control's shares of the row, the control as wide as it
/// measures with none.
#[component]
pub(crate) fn Labelled(
    label: Prop<String>,
    description: Prop<String>,
    #[prop(default = String::new())] note: Prop<String>,
    #[prop(default = String::new())] warning: Prop<String>,
    weights: (f32, f32),
    stacked: Memo<bool>,
    children: Child,
) -> NodeId {
    let description = description.memo();
    let note = note.memo();
    let warning = warning.memo();
    // A name over a second line, as an `ActionRow`'s.
    let weight = create_memo(move || match description.with(String::is_empty) {
        true => Weight::Regular,
        false => Weight::Medium,
    });
    let (label_grow, control_grow) = weights;
    let spacing = create_memo(move || match stacked.get() {
        true => STACKED_SPACING,
        false => BESIDE_SPACING,
    });
    view! {
        <Stack spacing={spacing} narrow={stacked}>
            <ListItem grow=label_grow>
                <List justify=Justify::Center spacing=LABEL_SPACING>
                    <Text weight>{label}</Text>
                    <Show value={move || !description.with(String::is_empty)}>
                        <Text style=TextStyle::CAPTION>{description}</Text>
                    </Show>
                    <Show value={move || !note.with(String::is_empty)}>
                        <Text style=NOTE>{note}</Text>
                    </Show>
                    <Show value={move || !warning.with(String::is_empty)}>
                        <Text style=WARNING>{warning}</Text>
                    </Show>
                </List>
            </ListItem>
            <ListItem grow=control_grow>{children}</ListItem>
        </Stack>
    }
}
