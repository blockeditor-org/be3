//! A tree a server renders to a string once and throws away: elements and text runs, each
//! render built in a scope of its own, read and disposed, with text escaped as it is written.

use super::*;
use crate::reactive::{Build, KeepAlive, KeptKey, Keyed, ReadSignal};

struct Tag {
    name: &'static str,
    class: Option<String>,
    children: RefCell<ChildList<Markup>>,
}

#[derive(Clone)]
enum Markup {
    Text(Prop<String>),
    Tag(Rc<Tag>),
    Lent(Rc<Prop<Option<Markup>>>),
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

impl Markup {
    fn write(&self, out: &mut String) {
        match self {
            Markup::Text(text) => out.push_str(&escape(&text.get_untracked())),
            Markup::Tag(tag) => {
                out.push('<');
                out.push_str(tag.name);
                if let Some(class) = &tag.class {
                    out.push_str(&format!(" class=\"{}\"", escape(class)));
                }
                out.push('>');
                for child in tag.children.borrow().iter() {
                    child.write(out);
                }
                out.push_str(&format!("</{}>", tag.name));
            }
            Markup::Lent(shown) => {
                if let Some(shown) = shown.get_untracked() {
                    shown.write(out);
                }
            }
        }
    }
}

/// What a server does for each request: build the page in a scope of its own, write it out,
/// and drop everything it built.
fn render(page: impl FnOnce() -> Markup) -> String {
    let scope = Scope::new();
    let markup = scope.run(page);
    flush();
    let mut out = String::new();
    markup.write(&mut out);
    drop(scope);
    out
}

impl ChildValue for Markup {}

crate::child_type!(Markup);

impl SlotChild for Markup {
    type Stored = Markup;
    type Node = Markup;

    fn store(self) -> Markup {
        self
    }

    fn node(stored: &Markup) -> Markup {
        stored.clone()
    }
}

struct TagHost(Weak<Tag>);

impl SlotHost<Markup> for TagHost {
    fn append(&self, stored: Markup) {
        if let Some(tag) = self.0.upgrade() {
            tag.children.borrow_mut().push(stored);
        }
    }

    fn open(&self) -> SlotId {
        let tag = self
            .0
            .upgrade()
            .expect("a slot opens while its tag is built");
        let mut children = tag.children.borrow_mut();
        children.open()
    }

    fn fill(&self, slot: SlotId, items: Vec<Markup>) {
        if let Some(tag) = self.0.upgrade() {
            tag.children.borrow_mut().fill(slot, items);
        }
    }
}

impl IntoSlotHost<Markup> for TagHost {
    fn into_slot_host(self) -> Rc<dyn SlotHost<Markup>> {
        Rc::new(self)
    }
}

#[component]
fn Tag(name: &'static str, class: Option<String>, children: Children<Markup>) -> Markup {
    let tag = Rc::new(Tag {
        name,
        class,
        children: RefCell::default(),
    });
    children.mount(TagHost(Rc::downgrade(&tag)));
    Markup::Tag(tag)
}

#[component]
fn Words(value: Prop<String>) -> Markup {
    Markup::Text(value)
}

#[component]
fn Kept<K>(key: K, #[prop(children)] content: Build<Markup>) -> Markup
where
    K: KeptKey,
{
    crate::keep::kept(key.into_any_key(), content, |shown| {
        Markup::Lent(Rc::new(shown))
    })
}

#[component]
fn Page(
    signed_in: bool,
    items: Vec<&'static str>,
    featured: Option<(u32, &'static str)>,
) -> Markup {
    let signed_in = create_signal(signed_in);
    let items = create_signal(items);
    let featured = create_signal(featured);
    view! {
        <KeepAlive>
            <Tag name="main" class={Some("page \"home\"".to_owned())}>
                <Show
                    value={signed_in}
                    fallback={|| view! {
                        <Words value="Sign in" />
                    }}
                >
                    <Kept>|| <Tag name="nav"><Words value="Account & settings" /></Tag></Kept>
                </Show>
                <Tag name="ul">
                    <ForEach value={items}>|item: &'static str|
                        <Tag name="li"><Words value={item.to_owned()} /></Tag>
                    </ForEach>
                </Tag>
                <Keyed value={featured} fallback=() key={|(id, _): &(u32, &'static str)| *id}>|item: ReadSignal<(u32, &'static str)>|
                    <Tag name="aside"><Words value={create_memo(move || item.get().1.to_owned())} /></Tag>
                </Keyed>
            </Tag>
        </KeepAlive>
    }
}

#[test]
fn a_markup_tree_rendered_once_on_a_server_escapes_and_follows_show_for_each_keyed_and_keep_alive()
{
    let _root = ::beui_reactive::RootScope::new();
    assert_eq!(
        render(|| view! {
            <Page signed_in=false items={vec!["<b>bold</b>", "tea"]} featured={None} />
        }),
        "<main class=\"page &quot;home&quot;\">Sign in<ul><li>&lt;b&gt;bold&lt;/b&gt;</li><li>tea</li></ul></main>"
    );
    assert_eq!(
        render(|| view! {
            <Page signed_in=true items={Vec::new()} featured={Some((3, "news"))} />
        }),
        "<main class=\"page &quot;home&quot;\"><nav>Account &amp; settings</nav><ul></ul><aside>news</aside></main>",
        "a kept subtree renders where it is shown, and a `Keyed` value as it is"
    );
}
