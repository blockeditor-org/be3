use std::cell::Cell;
use std::collections::BTreeMap;

use beui_html::Node;

use beui_reactive::{Get, RootScope, Scope, Set, Signal, create_binding};
use beui_tree::reactive::IntoSlotHost;
use beui_types::{Color, ColorScheme, MainPointer};

use crate::document::{append, create, element, set_attribute, set_style};
use crate::node::NodeId;

pub const PINK: &str = "#ff69b4";

const BASE_STYLES: &str = "\
.beui-root[data-scheme=light] { color-scheme: light; }
.beui-root[data-scheme=dark] { color-scheme: dark; }
:root { overscroll-behavior: none; }
.beui-root { color-scheme: light dark; display: grid; grid-template: minmax(0, 1fr) / minmax(0, 1fr); position: fixed; inset: 0; overflow: clip; overscroll-behavior: none; }
.beui-root, .beui-root * { box-sizing: border-box; margin: 0; }
.beui-root [tabindex], .beui-overlay { outline: none; }
.beui-root { -webkit-user-select: none; user-select: none; }
.beui-root :is(input, textarea, [contenteditable]) { -webkit-user-select: text; user-select: text; }
.beui-root :is(input, button) { font: inherit; color: inherit; text-align: inherit; background: none; border: 0; border-radius: 0; padding: 0; outline: none; -webkit-appearance: none; appearance: none; min-width: 0; cursor: inherit; }
.beui-root a { color: inherit; text-decoration: none; }
.beui-root input::placeholder { color: var(--beui-placeholder, GrayText); opacity: 1; }
.beui-root input::selection { background-color: var(--beui-selection, Highlight); }
.beui-root input:autofill { -webkit-text-fill-color: currentColor; transition: background-color 86400s; }
.beui-root input:placeholder-shown { text-overflow: ellipsis; }
.beui-root input::-webkit-search-cancel-button { display: none; }
.beui-break::after { content: \"\\A\"; white-space: pre; }
.beui-icon { display: inline-block; vertical-align: top; }
.beui-icon:empty { display: none; }
.beui-icon:not(:first-child) { margin-inline-start: var(--beui-icon-spacing, 0); }
.beui-icon:not(:last-child) { margin-inline-end: var(--beui-icon-spacing, 0); }
.beui-icon + .beui-icon { margin-inline-start: 0; }
.beui-glyph { position: relative; }
.beui-glyph::before { content: attr(data-glyph); position: absolute; top: 0; left: 0; right: 0; display: flex; justify-content: center; white-space: pre; line-height: normal; font: var(--beui-glyph-font); color: var(--beui-glyph-color); pointer-events: none; }
.beui-text-decor { position: absolute; inset: 0; pointer-events: none; }
.beui-text-decor > * { position: absolute; }
.beui-mark, .beui-span-background { z-index: -1; }
[data-beui-decorated] > [data-beui-background] { background-color: transparent !important; }
.beui-caret-blink { animation: beui-caret-blink 1060ms steps(1, end) infinite; }
@keyframes beui-caret-blink { 50% { opacity: 0; } }
@media (prefers-reduced-motion: reduce) { .beui-caret-blink { animation: none; } }
.beui-layers > * + * { pointer-events: none; }
[data-beui-lent] { opacity: 0 !important; }
.beui-replica { display: grid; grid-template: minmax(0, 1fr) / minmax(0, 1fr); pointer-events: none; }
.beui-stand-in { outline: 2px dashed #ff69b4; outline-offset: -2px; }
.beui-overlay { position: fixed; inset: auto; margin: 0; padding: 0; border: 0; background: transparent; color: inherit; pointer-events: auto; max-width: none; max-height: none; overflow: visible; }
.beui-overlay:is([open], :popover-open) { display: grid; grid-template: minmax(0, 1fr) / minmax(0, 1fr); }
.beui-overlay::backdrop { background: var(--beui-scrim, transparent); }
.beui-inert, .beui-inert * { pointer-events: none !important; }
.beui-inert [data-beui-shuts-out] { pointer-events: auto !important; }
.beui-pieces, .beui-pieces :not([data-beui-piece], [data-beui-piece] *) { pointer-events: none !important; }
.beui-pieces [data-beui-piece] { pointer-events: auto; }
.beui-overlay:popover-open::backdrop { pointer-events: none; }
.beui-beak { position: absolute; z-index: -1; width: var(--beui-beak); height: var(--beui-beak); top: calc(var(--beui-beak) / -2); left: calc(50% - var(--beui-beak) / 2); transform: rotate(45deg); }
.beui-beak[hidden] { display: none; }
";

pub const STYLES_ID: &str = "beui-styles";

pub fn stylesheet(font_base: &str) -> String {
    format!("{BASE_STYLES}{}", crate::fonts::font_faces(font_base))
}

thread_local! {
    static ROOT: Cell<Option<NodeId>> = const { Cell::new(None) };
    static BACKGROUND: Signal<Option<Color>> = crate::global_signal(None);
}

pub fn set_background(color: Color) {
    BACKGROUND.with(|background| background.set(Some(color)));
    crate::page::set_background(crate::colors::resolve(color));
}

pub fn root() -> Option<NodeId> {
    ROOT.with(Cell::get)
        .filter(|root| crate::document::contains(*root))
}

fn root_element(build: impl FnOnce() -> NodeId) -> Node {
    crate::tree::install_hooks();
    let child = build();
    let root = create("Root", "div");
    set_attribute(root, "class", Some("beui-root".to_owned()));
    append(root, child);
    let colors = create("Colors", "style");
    append(root, colors);
    let css = Node::text(String::new());
    if let Some(colors) = element(colors) {
        IntoSlotHost::<Node>::into_slot_host(&colors).append(css.clone());
    }
    let colors = crate::colors::sheet();
    create_binding(move || css.set_text(colors.with(crate::colors::stylesheet)));
    let chosen = crate::page::chosen_theme();
    create_binding(move || {
        let scheme = chosen.get().map(|theme| match ColorScheme::from(theme) {
            ColorScheme::Light => "light".to_owned(),
            ColorScheme::Dark => "dark".to_owned(),
        });
        set_attribute(root, "data-scheme", scheme);
    });
    let background = BACKGROUND.with(|background| *background);
    create_binding(move || {
        let color = background.get().filter(|color| !color.is_clear());
        set_style(root, "background-color", color.map(crate::css::color));
    });
    ROOT.with(|held| held.set(Some(root)));
    crate::raise::work_out();
    crate::insets::settle();
    element(root).expect("the root was just built")
}

/// The markup of the page a server sends, which doesn't know what points at it: each element whose
/// style goes by the main pointer has both in a stylesheet after the root, so the browser lays the
/// page out for its own before any script runs. Nothing else may go by it: a page whose elements do
/// fails where assertions are on, as in its tests.
pub fn render_to_string(build: impl FnOnce() -> NodeId) -> String {
    let _root = RootScope::new();
    let scope = Scope::new();
    let root = scope.run(|| root_element(build));
    let [fine, coarse] = [MainPointer::Fine, MainPointer::Coarse].map(|pointer| {
        crate::page::pointed_at_with(pointer, || {
            let mut styles = Vec::new();
            styles_within(&root, &mut styles);
            let rest =
                root.to_html_with(&|_, attributes| attributes.retain(|(name, _)| name != "style"));
            (styles, rest)
        })
    });
    debug_assert_eq!(
        fine.1, coarse.1,
        "only styles can go by the main pointer in a page a server sends"
    );
    let coarse: BTreeMap<usize, Option<String>> = coarse
        .0
        .into_iter()
        .map(|(node, style)| (node.key(), style))
        .collect();
    let mut css = String::new();
    for (index, (node, fine)) in fine.0.into_iter().enumerate() {
        let Some(coarse) = coarse.get(&node.key()).filter(|coarse| **coarse != fine) else {
            continue;
        };
        // `:is` weighs as much as the id in it, so this wins over the base styles as a style of the
        // element's own does.
        let element = format!(":is(#beui-own, [{POINTED}=\"{index}\"])");
        let [fine, coarse] = [&fine, coarse].map(|style| style.as_deref().unwrap_or_default());
        css.push_str(&format!(
            "@media not all and (pointer: coarse) {{ {element} {{ {fine} }} }}\n\
             @media (pointer: coarse) {{ {element} {{ {coarse} }} }}\n"
        ));
        node.set_attribute("style", None);
        node.set_attribute(POINTED, Some(index.to_string()));
    }
    let mut markup = root.to_html();
    if !css.is_empty() {
        let pointed = Node::element("style");
        pointed.set_attribute("id", Some(POINTED_ID.to_owned()));
        IntoSlotHost::<Node>::into_slot_host(&pointed).append(Node::text(css));
        markup.push_str(&pointed.to_html());
    }
    markup
}

/// The stylesheet of what goes by the main pointer in a page a server sent, until the page is
/// hydrated and its elements hold their styles.
const POINTED_ID: &str = "beui-pointed";
const POINTED: &str = "data-beui-pointed";

fn styles_within(node: &Node, styles: &mut Vec<(Node, Option<String>)>) {
    if node.tag().is_some() {
        styles.push((node.clone(), node.attribute("style")));
    }
    for child in node.children() {
        styles_within(&child, styles);
    }
}

#[cfg(target_arch = "wasm32")]
pub use web::{hydrate, run};

#[cfg(target_arch = "wasm32")]
mod web {
    use std::any::Any;
    use std::cell::RefCell;

    use wasm_bindgen::JsCast;

    use super::root_element;
    use crate::node::NodeId;

    thread_local! {
        static RUNNING: RefCell<Vec<Box<dyn Any>>> = RefCell::default();
    }

    fn container(element_id: &str) -> Result<(web_sys::Document, web_sys::Element), String> {
        let document = crate::dom::document().ok_or("no browser document is available")?;
        let container = document
            .get_element_by_id(element_id)
            .ok_or_else(|| format!("no element has the id {element_id}"))?;
        Ok((document, container))
    }

    fn add_styles(document: &web_sys::Document) {
        if document.get_element_by_id(super::STYLES_ID).is_some() {
            return;
        }
        let (Ok(style), Some(head)) = (document.create_element("style"), document.head()) else {
            return;
        };
        style.set_id(super::STYLES_ID);
        style.set_text_content(Some(&super::stylesheet(".")));
        let _ = head.append_child(&style);
    }

    fn watch_changes(container: &web_sys::Node) -> Option<web_sys::MutationObserver> {
        use wasm_bindgen::closure::Closure;

        let changed = Closure::<dyn FnMut()>::new(|| {
            if crate::measure::watched() {
                crate::frame::request_frame();
            }
        });
        let observer = web_sys::MutationObserver::new(changed.as_ref().unchecked_ref()).ok()?;
        changed.forget();
        let options = web_sys::MutationObserverInit::new();
        options.set_subtree(true);
        options.set_child_list(true);
        options.set_attributes(true);
        options.set_character_data(true);
        observer.observe_with_options(container, &options).ok()?;
        Some(observer)
    }

    fn start(
        document: &web_sys::Document,
        container: &web_sys::Node,
        mount: impl FnOnce() -> beui_html::dom::Mounted,
    ) {
        beui_web_input::keys::name_keys();
        let page = crate::dom::window().map(|window| crate::page::watch(&window));
        let mut held: Vec<Box<dyn Any>> = vec![Box::new(mount()), Box::new(page)];
        held.push(Box::new(watch_changes(container)));
        held.push(Box::new(crate::focus::watch_document(document)));
        held.push(Box::new(crate::jump::watch_document(document)));
        held.push(Box::new(crate::keys::watch_modifiers(document)));
        held.push(Box::new(crate::keys::watch_menu_key(document)));
        RUNNING.with(|running| running.borrow_mut().extend(held));
        crate::frame::start();
    }

    pub fn run(element_id: &str, build: impl FnOnce() -> NodeId) -> Result<(), String> {
        let (document, container) = container(element_id)?;
        add_styles(&document);
        let container: web_sys::Node = container.unchecked_into();
        start(&document, &container, || {
            beui_html::dom::mount(&container, || root_element(build))
        });
        Ok(())
    }

    pub fn hydrate(element_id: &str, build: impl FnOnce() -> NodeId) -> Result<(), String> {
        let (document, container) = container(element_id)?;
        add_styles(&document);
        let container: web_sys::Node = container.unchecked_into();
        if let Some(pointed) = document.get_element_by_id(super::POINTED_ID) {
            pointed.remove();
        }
        start(&document, &container, || {
            beui_html::dom::hydrate(&container, || root_element(build))
        });
        Ok(())
    }
}
