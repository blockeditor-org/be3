use beui::NodeId;
use beui::reactive::*;
use beui::styled::*;

pub fn fixed(text: String) -> Memo<String> {
    create_memo(move || text.clone())
}

#[component]
pub fn PortalForm(
    action: String,
    csrf: String,
    code: Option<String>,
    #[prop(default = Vec::new())] hidden: Vec<(&'static str, String)>,
    #[prop(children)] content: Build<Children<ListItem>>,
) -> NodeId {
    let mut fields = vec![("csrf", csrf)];
    fields.extend(code.map(|code| ("code", code)));
    fields.extend(hidden);
    view! {
        <Form action hidden={fields}>{content.call()}</Form>
    }
}

#[component]
pub fn Field(
    kind: InputKind,
    name: String,
    label: String,
    #[prop(default = String::new())] autocomplete: String,
    #[prop(default = String::new())] hint: String,
    #[prop(default = String::new())] problem: String,
    value: Signal<String>,
) -> NodeId {
    let first = value.get_untracked();
    let shown = create_memo(move || match value.with(|value| *value == first) {
        true => problem.clone(),
        false => String::new(),
    });
    let hint = fixed(hint);
    let label = fixed(label);
    view! {
        <beui::styled::Field label={label} description={hint} error={shown}>
            <TextInput value label={label} kind name autocomplete />
        </beui::styled::Field>
    }
}

#[component]
pub fn Submit(
    label: String,
    #[prop(default = ButtonVariant::Primary)] variant: ButtonVariant,
    #[prop(default = true)] wide: bool,
) -> NodeId {
    view! {
        <Button label variant wide submit=true />
    }
}

#[component]
pub fn PageLink(label: String, href: String) -> NodeId {
    view! {
        <Link label href={Some(href)} />
    }
}
