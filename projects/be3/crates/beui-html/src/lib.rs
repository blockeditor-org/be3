#[cfg(target_arch = "wasm32")]
pub mod dom;
pub mod elements;
mod event;
pub use beui_tree::reactive;
pub use event::Event;
pub use reactive::*;
use std::cell::RefCell;
use std::rc::{Rc, Weak};

#[derive(Clone)]
pub struct Node(Rc<NodeData>);

struct NodeData {
    kind: Kind,
    attrs: RefCell<Vec<(String, Option<String>)>>,
    children: RefCell<ChildList<Node>>,
    /// The node it was last put in.
    parent: RefCell<Weak<NodeData>>,
    markup: RefCell<Option<String>>,
    #[cfg(target_arch = "wasm32")]
    listeners: RefCell<Vec<(&'static str, Callback<Event>)>>,
    #[cfg(target_arch = "wasm32")]
    live: RefCell<Option<dom::Live>>,
}

enum Kind {
    Element(&'static str),
    Text(RefCell<String>),
    Raw(String),
    Fragment,
}

impl Node {
    fn new(kind: Kind) -> Self {
        Self(Rc::new(NodeData {
            kind,
            attrs: RefCell::default(),
            children: RefCell::default(),
            parent: RefCell::default(),
            markup: RefCell::default(),
            #[cfg(target_arch = "wasm32")]
            listeners: RefCell::default(),
            #[cfg(target_arch = "wasm32")]
            live: RefCell::default(),
        }))
    }

    pub fn tag(&self) -> Option<&'static str> {
        match self.0.kind {
            Kind::Element(tag) => Some(tag),
            _ => None,
        }
    }

    fn holds_raw_text(&self) -> bool {
        self.tag().is_some_and(|tag| {
            RAW_TEXT_ELEMENTS
                .iter()
                .any(|raw| tag.eq_ignore_ascii_case(raw))
        })
    }

    fn is_void(&self) -> bool {
        let Kind::Element(tag) = &self.0.kind else {
            return false;
        };
        [
            "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "param",
            "source", "track", "wbr",
        ]
        .iter()
        .any(|void| tag.eq_ignore_ascii_case(void))
    }

    pub fn element(tag: &'static str) -> Self {
        assert!(valid_name(tag), "invalid HTML element name");
        Self::new(Kind::Element(tag))
    }

    pub fn text(value: impl ToString) -> Self {
        text(value)
    }

    pub fn set_attribute(&self, name: &str, value: Option<String>) {
        set_attr(self, name, value);
    }

    /// The value it holds of the attribute `name`.
    pub fn attribute(&self, name: &str) -> Option<String> {
        let attrs = self.0.attrs.borrow();
        attrs.iter().find(|attr| attr.0 == name)?.1.clone()
    }

    pub fn set_text(&self, value: String) {
        set_text(self, value);
    }

    pub fn set_markup(&self, markup: Option<String>) {
        assert!(
            matches!(self.0.kind, Kind::Element(_)) && !self.is_void() && !self.holds_raw_text(),
            "markup goes inside an element that holds children"
        );
        assert!(
            self.0.children.borrow().iter().next().is_none(),
            "an element holds markup or children, not both"
        );
        if *self.0.markup.borrow() == markup {
            return;
        }
        *self.0.markup.borrow_mut() = markup;
        #[cfg(target_arch = "wasm32")]
        dom::set_markup(self);
    }

    #[cfg(target_arch = "wasm32")]
    fn markup(&self) -> Option<String> {
        self.0.markup.borrow().clone()
    }

    pub fn listen(&self, name: &'static str, handler: Callback<Event>) {
        assert!(valid_name(name), "invalid event name");
        listen(self, name, handler);
    }

    #[cfg(target_arch = "wasm32")]
    pub fn dom(&self) -> Option<web_sys::Node> {
        dom::live_node(self)
    }

    pub fn number(&self, property: &str) -> Option<f64> {
        #[cfg(target_arch = "wasm32")]
        return dom::number(self, property);
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = property;
            None
        }
    }

    /// A string property of the live element, such as an `<input>`'s `value`.
    pub fn string(&self, property: &str) -> Option<String> {
        #[cfg(target_arch = "wasm32")]
        return dom::string(self, property);
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = property;
            None
        }
    }

    pub fn set_number(&self, property: &str, value: f64) {
        #[cfg(target_arch = "wasm32")]
        dom::set_number(self, property, value);
        #[cfg(not(target_arch = "wasm32"))]
        let _ = (property, value);
    }

    pub fn call(&self, method: &str) {
        #[cfg(target_arch = "wasm32")]
        dom::call(self, method);
        #[cfg(not(target_arch = "wasm32"))]
        let _ = method;
    }

    /// A key no other live node shares, for indexing nodes by identity (as `is` compares them).
    pub fn key(&self) -> usize {
        Rc::as_ptr(&self.0) as usize
    }

    pub fn is(&self, other: &Node) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }

    /// The node this was last put in, while that lives.
    pub fn parent(&self) -> Option<Node> {
        self.0.parent.borrow().upgrade().map(Node)
    }

    pub fn children(&self) -> Vec<Node> {
        self.0.children.borrow().iter().cloned().collect()
    }

    pub fn find(&self, found: &impl Fn(&Node) -> bool) -> Option<Node> {
        if found(self) {
            return Some(self.clone());
        }
        let children = self.0.children.borrow();
        children.iter().find_map(|child| child.find(found))
    }

    pub fn to_html(&self) -> String {
        self.to_html_with(&|_, _| {})
    }

    /// The markup with each element's attributes as `attributes` changes them, told whether
    /// the element is this node (a copy that drops ids, say).
    pub fn to_html_with(&self, attributes: &dyn Fn(bool, &mut Vec<(String, String)>)) -> String {
        reactive::flush();
        let mut output = String::new();
        self.write(&mut output, None, attributes, true);
        output
    }

    fn write(
        &self,
        output: &mut String,
        raw_text_of: Option<&str>,
        attributes: &dyn Fn(bool, &mut Vec<(String, String)>),
        root: bool,
    ) {
        match &self.0.kind {
            Kind::Text(value) => match raw_text_of {
                Some(tag) => raw_text_into(&value.borrow(), tag, output),
                None => escape_into(&value.borrow(), output),
            },
            Kind::Raw(value) => output.push_str(value),
            Kind::Element(tag) => {
                output.push('<');
                output.push_str(tag);
                let mut written: Vec<(String, String)> = self
                    .0
                    .attrs
                    .borrow()
                    .iter()
                    .filter_map(|(name, value)| Some((name.clone(), value.clone()?)))
                    .collect();
                attributes(root, &mut written);
                for (name, value) in &written {
                    output.push(' ');
                    output.push_str(name);
                    output.push_str("=\"");
                    escape_into(value, output);
                    output.push('"');
                }
                output.push('>');
                if let Some(markup) = self.0.markup.borrow().as_deref() {
                    output.push_str(markup);
                    output.push_str("</");
                    output.push_str(tag);
                    output.push('>');
                } else if !self.is_void() {
                    let raw_text_of = UNESCAPED_ELEMENTS
                        .iter()
                        .find(|raw| tag.eq_ignore_ascii_case(raw))
                        .copied();
                    self.write_children(output, raw_text_of, attributes, false);
                    output.push_str("</");
                    output.push_str(tag);
                    output.push('>');
                }
            }
            Kind::Fragment => self.write_children(output, raw_text_of, attributes, root),
        }
    }

    fn write_children(
        &self,
        output: &mut String,
        raw_text_of: Option<&str>,
        attributes: &dyn Fn(bool, &mut Vec<(String, String)>),
        root: bool,
    ) {
        let markers = !self.holds_raw_text();
        for (dynamic, items) in self.0.children.borrow().slots() {
            let marked = markers && dynamic.is_some();
            if marked {
                output.push_str(START_MARKER_HTML);
            }
            for child in items {
                child.write(output, raw_text_of, attributes, root);
            }
            if marked {
                output.push_str(END_MARKER_HTML);
            }
        }
    }
}

const START_MARKER_HTML: &str = "<!--[-->";
const END_MARKER_HTML: &str = "<!--]-->";

const RAW_TEXT_ELEMENTS: [&str; 5] = ["script", "style", "textarea", "title", "noscript"];

const UNESCAPED_ELEMENTS: [&str; 2] = ["script", "style"];

fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b':'))
}

fn set_attr(node: &Node, name: &str, value: Option<String>) {
    assert!(
        matches!(node.0.kind, Kind::Element(_)),
        "attributes require an element"
    );
    assert!(valid_name(name), "invalid HTML attribute name");
    {
        let mut attrs = node.0.attrs.borrow_mut();
        if let Some(attr) = attrs.iter_mut().find(|attr| attr.0 == name) {
            if attr.1 == value {
                return;
            }
            attr.1 = value.clone();
        } else {
            attrs.push((name.into(), value.clone()));
        }
    }
    #[cfg(target_arch = "wasm32")]
    dom::set_attribute(node, name, value.as_deref());
}

fn raw_text_into(value: &str, tag: &str, output: &mut String) {
    let closing = format!("</{}", tag.to_ascii_lowercase());
    assert!(
        !value.to_ascii_lowercase().contains(&closing),
        "raw text contains a closing {tag} tag"
    );
    output.push_str(value);
}

fn escape_into(value: &str, output: &mut String) {
    for c in value.chars() {
        output.push_str(match c {
            '&' => "&amp;",
            '<' => "&lt;",
            '>' => "&gt;",
            '"' => "&quot;",
            '\'' => "&#39;",
            _ => {
                output.push(c);
                continue;
            }
        });
    }
}

fn text(value: impl ToString) -> Node {
    Node::new(Kind::Text(RefCell::new(value.to_string())))
}

fn set_text(node: &Node, value: String) {
    let Kind::Text(held) = &node.0.kind else {
        unreachable!("text binding on a text node");
    };
    if *held.borrow() == value {
        return;
    }
    *held.borrow_mut() = value;
    #[cfg(target_arch = "wasm32")]
    dom::set_text(node, &held.borrow());
}

pub fn render<C: IntoSegment<Node>>(build: impl FnOnce() -> C) -> String {
    format!("<!doctype html>{}", render_fragment(build))
}

pub fn render_fragment<C: IntoSegment<Node>>(build: impl FnOnce() -> C) -> String {
    let _root = RootScope::new();
    let scope = Scope::new();
    let node = scope.run(|| {
        let node = Node::new(Kind::Fragment);
        Children::from(into_segment(build())).mount(&node);
        node
    });
    node.to_html()
}

impl ChildValue for Node {}
beui_tree::child_type!(Node);
impl SlotChild for Node {
    type Stored = Node;
    type Node = Node;
    fn store(self) -> Node {
        self
    }
    fn node(stored: &Node) -> Node {
        stored.clone()
    }
}
impl IntoChild<Node> for String {
    fn into_child(self) -> Node {
        text(self)
    }
}
impl IntoChild<Node> for &str {
    fn into_child(self) -> Node {
        text(self)
    }
}
impl IntoSegment<Node> for String {
    fn into_segment(self) -> ChildSegment<Node> {
        ChildSegment::One(text(self))
    }
}
impl IntoSegment<Node> for &str {
    fn into_segment(self) -> ChildSegment<Node> {
        ChildSegment::One(text(self))
    }
}

struct Host(Weak<NodeData>);
impl SlotHost<Node> for Host {
    fn append(&self, node: Node) {
        if let Some(data) = self.0.upgrade() {
            assert!(
                !Node(data.clone()).is_void(),
                "void HTML elements cannot have children"
            );
            assert!(
                data.markup.borrow().is_none(),
                "an element holds markup or children, not both"
            );
            *node.0.parent.borrow_mut() = self.0.clone();
            data.children.borrow_mut().push(node);
            #[cfg(target_arch = "wasm32")]
            dom::sync_children(&Node(data));
        }
    }
    fn open(&self) -> SlotId {
        let data = self.0.upgrade().expect("element alive during mount");
        assert!(
            !Node(data.clone()).is_void(),
            "void HTML elements cannot have children"
        );
        let slot = data.children.borrow_mut().open();
        // A slot opened on an element already in the page puts its anchors there now, so a
        // later fill has a place to put its items, and to take them from.
        #[cfg(target_arch = "wasm32")]
        dom::sync_children(&Node(data));
        slot
    }
    fn fill(&self, slot: SlotId, items: Vec<Node>) {
        if let Some(data) = self.0.upgrade() {
            for node in &items {
                *node.0.parent.borrow_mut() = self.0.clone();
            }
            data.children.borrow_mut().fill(slot, items);
            #[cfg(target_arch = "wasm32")]
            dom::sync_slot(&Node(data), slot);
        }
    }
}
impl IntoSlotHost<Node> for &Node {
    fn into_slot_host(self) -> Rc<dyn SlotHost<Node>> {
        Rc::new(Host(Rc::downgrade(&self.0)))
    }
}

#[component]
pub fn Element(tag: &'static str, children: Children<Node>) -> Node {
    assert!(valid_name(tag), "invalid HTML element name");
    let node = Node::new(Kind::Element(tag));
    children.mount(&node);
    node
}

#[component]
pub fn Text(value: Prop<String>) -> Node {
    match value {
        Prop::Static(value) => text(value),
        Prop::Dynamic(read) => {
            let node = text("");
            let weak = Rc::downgrade(&node.0);
            create_effect(move || {
                let value = read.get();
                if let Some(data) = weak.upgrade() {
                    set_text(&Node(data), value);
                }
            });
            node
        }
    }
}

fn bind_attribute<T: Clone + ToString + 'static>(
    node: &Node,
    name: impl AsRef<str>,
    value: Prop<Option<T>>,
) {
    let name = name.as_ref();
    assert!(
        matches!(node.0.kind, Kind::Element(_)),
        "attributes require an element"
    );
    assert!(valid_name(name), "invalid HTML attribute name");
    match value {
        Prop::Static(value) => {
            if let Some(value) = value {
                set_attr(node, name, Some(value.to_string()));
            }
        }
        Prop::Dynamic(read) => {
            let name = name.to_owned();
            let weak = Rc::downgrade(&node.0);
            create_binding(move || {
                let value = read.get().map(|value| value.to_string());
                if let Some(data) = weak.upgrade() {
                    set_attr(&Node(data), &name, value);
                }
            });
        }
    }
}

fn bind_flag(node: &Node, name: &'static str, value: Prop<bool>) {
    assert!(
        matches!(node.0.kind, Kind::Element(_)),
        "attributes require an element"
    );
    assert!(valid_name(name), "invalid HTML attribute name");
    match value {
        Prop::Static(value) => {
            if value {
                set_attr(node, name, Some(String::new()));
            }
        }
        Prop::Dynamic(read) => {
            let weak = Rc::downgrade(&node.0);
            create_binding(move || {
                let value = read.get();
                if let Some(data) = weak.upgrade() {
                    set_attr(&Node(data), name, value.then(String::new));
                }
            });
        }
    }
}

pub fn attr<M>(
    node: Node,
    (name, value): (&'static str, impl IntoPropValue<Prop<Option<String>>, M>),
) -> Node {
    bind_attribute(&node, name, value.into_prop_value());
    node
}

pub fn data<M>(
    node: Node,
    (name, value): (&'static str, impl IntoPropValue<Prop<Option<String>>, M>),
) -> Node {
    assert!(valid_name(name), "invalid data attribute name");
    bind_attribute(&node, format!("data-{name}"), value.into_prop_value());
    node
}

pub fn aria<M>(
    node: Node,
    (name, value): (&'static str, impl IntoPropValue<Prop<Option<String>>, M>),
) -> Node {
    assert!(valid_name(name), "invalid ARIA attribute name");
    bind_attribute(&node, format!("aria-{name}"), value.into_prop_value());
    node
}

#[cfg(test)]
mod tests;

#[component]
pub fn Stylesheet(css: String) -> Node {
    assert!(
        !css.to_ascii_lowercase().contains("</style"),
        "CSS contains a closing style tag"
    );
    view! {
        <elements::Style>{Node::new(Kind::Raw(css))}</elements::Style>
    }
}

#[component]
pub fn Script(kind: &'static str, source: String) -> Node {
    assert!(
        !source.to_ascii_lowercase().contains("</script"),
        "script contains a closing script tag"
    );
    view! {
        <elements::Script r#type={kind.to_string()}>
            {Node::new(Kind::Raw(source))}
        </elements::Script>
    }
}

pub fn flag<M>(
    node: Node,
    (name, value): (&'static str, impl IntoPropValue<Prop<bool>, M>),
) -> Node {
    bind_flag(&node, name, value.into_prop_value());
    node
}

pub fn on<M>(
    node: Node,
    (name, handler): (&'static str, impl IntoPropValue<Callback<Event>, M>),
) -> Node {
    assert!(valid_name(name), "invalid event name");
    listen(&node, name, handler.into_prop_value());
    node
}

fn listen(node: &Node, name: &'static str, handler: Callback<Event>) {
    assert!(
        matches!(node.0.kind, Kind::Element(_)),
        "event listeners require an element"
    );
    #[cfg(target_arch = "wasm32")]
    if !handler.is_empty() {
        node.0.listeners.borrow_mut().push((name, handler));
        dom::listen(node, name, handler);
    }
    #[cfg(not(target_arch = "wasm32"))]
    let _ = (name, handler);
}
