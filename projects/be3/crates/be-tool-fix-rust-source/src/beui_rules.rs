use ra_ap_syntax::ast::{self, AstNode, HasArgList, HasAttrs};
use ra_ap_syntax::{SourceFile, SyntaxNode};
use std::collections::BTreeSet;

const SIGNAL_WRITES: [&str; 3] = ["set", "update", "set_unconditionally"];

const PRIMITIVE_USERS: [&str; 15] = [
    "projects/be3/crates/beui/",
    "projects/be3/crates/beui-documents/",
    "projects/be3/crates/beui-host/",
    "projects/be3/crates/beui-view/",
    "projects/be3/crates/beui-components-styled/",
    "projects/be3/crates/beui-components-unstyled/",
    "projects/be3/crates/beui-dock/",
    "projects/be3/crates/beui-dock-host/",
    "projects/be3/crates/beui-inspector/",
    "projects/be3/crates/beui-keyboard/",
    "projects/be3/crates/beui-layer-space/",
    "projects/be3/crates/beui-renderer-wgpu/",
    "projects/be3/crates/beui-demo/src/base_pages.rs",
    "projects/be3/crates/beui-demo/src/unstyled_pages.rs",
    "projects/be3/crates/beui-tests/",
];

/// Outside beui's own crates, only these name the unstyled layer: be-sdk-beui's popover of a
/// child app, whose surface shows only once the child has drawn, on `unstyled::Popover`.
const UNSTYLED_USERS: [&str; 1] = ["projects/be3/crates/be-sdk-beui/src/popover.rs"];

/// Outside beui's own crates, only these use `beui::canvas`
/// (projects/be3/decisions/beui_outside_crates_use_only_the_styled_layer.md).
const CANVAS_USERS: [&str; 22] = [
    // They draw their own content.
    "projects/be3/crates/be-app-database/",
    "projects/be3/crates/be-app-deterministic-game/",
    "projects/be3/crates/be-app-example-pan-zoom/",
    "projects/be3/crates/be-app-image/",
    "projects/be3/crates/be-app-infinite-canvas/",
    "projects/be3/crates/be-app-map/",
    "projects/be3/crates/be-app-pdf/",
    "projects/be3/crates/be-app-presentation/",
    "projects/be3/crates/be-app-scene-3d/",
    "projects/be3/crates/be-app-settings/src/display/arrangement.rs",
    "projects/be3/crates/be-app-text/src/hex.rs",
    "projects/be3/crates/be-app-video/",
    "projects/be3/crates/be-sdk-terminal/",
    "projects/be3/crates/be-tool-paint-review/",
    // The level display, a layer that comes and goes over everything and takes nothing.
    "projects/be3/crates/be-app-desktop/src/root/osd.rs",
    // They show what other programs draw, and carry input to them.
    "projects/be3/crates/be-host/",
    "projects/be3/crates/be-host-desktop/",
    "projects/be3/crates/be-host-wayland/",
    "projects/be3/crates/be-root/",
    "projects/be3/crates/be-sdk-beui/",
    "projects/be3/crates/be-sdk-beui-platform/",
    "projects/be3/crates/be-sdk-test/",
];

/// The colours of a control's hovered and pressed states, which only beui's own crates draw.
const STATE_SHADES: [&str; 10] = [
    "Hover",
    "Pressed",
    "AccentHover",
    "AccentActive",
    "AccentSoftHover",
    "DangerFillHover",
    "DangerFillActive",
    "ScrollThumbHover",
    "ScrollThumbActive",
    "TrackHover",
];

const COMPONENT_CRATES: [&str; 5] = [
    "projects/be3/crates/beui-components-styled/",
    "projects/be3/crates/beui-components-unstyled/",
    "projects/be3/crates/beui-dock/",
    "projects/be3/crates/beui-dock-host/",
    "projects/be3/crates/beui-keyboard/",
];

const BASE_CRATES: [&str; 2] = [
    "projects/be3/crates/beui-core/",
    "projects/be3/crates/beui-types/",
];

/// The crates that choose by cfg(beui_html): the cores, the facades over them, and
/// beui-host-window, which runs a program on whichever core it was built for.
const CORE_CHOOSERS: [&str; 5] = [
    "projects/be3/crates/beui/",
    "projects/be3/crates/beui-documents/",
    "projects/be3/crates/beui-view/",
    "projects/be3/crates/beui-core-html/",
    "projects/be3/crates/beui-host-window/",
];

/// The crates that name beui_macros: the macros themselves, and beui-tree, whose reactive module
/// re-exports them for every crate above it.
const MACRO_NAMERS: [&str; 2] = [
    "projects/be3/crates/beui-macros/",
    "projects/be3/crates/beui-tree/",
];

const DOCUMENT_ACCESS: [&str; 5] = [
    "with_document",
    "try_with_document",
    "NodeOf",
    "set_component_state",
    "component_state",
];

pub(crate) fn beui_violations(tree: &SourceFile, source: &str, relative: &str) -> Vec<String> {
    let at = |node: &SyntaxNode| {
        let offset = u32::from(node.text_range().start()) as usize;
        let line = source[..offset].matches('\n').count() + 1;
        format!("{relative}:{line}")
    };
    let mut violations = Vec::new();
    let test_source = relative.contains("/tests/") || relative.ends_with("/tests.rs");
    for call in tree.syntax().descendants().filter_map(ast::CallExpr::cast) {
        if test_source || !calls(&call, "create_memo") {
            continue;
        }
        let Some(arguments) = call.arg_list() else {
            continue;
        };
        for write in arguments
            .syntax()
            .descendants()
            .filter_map(ast::MethodCallExpr::cast)
        {
            if write
                .name_ref()
                .is_some_and(|name| SIGNAL_WRITES.contains(&name.text()))
            {
                violations.push(format!(
                    "memo write: {} a memo must not write signals",
                    at(write.syntax())
                ));
            }
        }
    }
    for call in tree.syntax().descendants().filter_map(ast::CallExpr::cast) {
        if test_source || !(calls(&call, "with_document") || calls(&call, "try_with_document")) {
            continue;
        }
        let Some(arguments) = call.arg_list() else {
            continue;
        };
        for read in arguments
            .syntax()
            .descendants()
            .filter_map(ast::MethodCallExpr::cast)
        {
            let closures = read
                .syntax()
                .ancestors()
                .take_while(|node| node != arguments.syntax())
                .filter(|node| ast::ClosureExpr::can_cast(node.kind()))
                .count();
            if closures <= 1
                && read.name_ref().is_some_and(|name| name.text() == "get")
                && read
                    .arg_list()
                    .is_some_and(|arguments| arguments.args().next().is_none())
            {
                violations.push(format!(
                    "signal read under the document: {} read signals before with_document, since a memo they refresh may need the document itself",
                    at(read.syntax())
                ));
            }
        }
    }
    if !PRIMITIVE_USERS
        .iter()
        .any(|allowed| relative.starts_with(allowed))
    {
        violations.extend(primitive_uses(tree, source, relative));
        if !BASE_CRATES.iter().any(|base| relative.starts_with(base)) {
            violations.extend(fixed_extent_uses(tree, source, relative));
        }
    }
    let beui_crate = relative.starts_with("projects/be3/crates/beui");
    if !beui_crate
        && !UNSTYLED_USERS
            .iter()
            .any(|allowed| relative.starts_with(allowed))
    {
        violations.extend(unstyled_uses(tree, source, relative));
    }
    if !beui_crate
        && !CANVAS_USERS
            .iter()
            .any(|allowed| relative.starts_with(allowed))
    {
        violations.extend(canvas_uses(tree, source, relative));
    }
    if !beui_crate {
        violations.extend(state_shade_uses(tree, source, relative));
    }
    if !MACRO_NAMERS
        .iter()
        .any(|allowed| relative.starts_with(allowed))
    {
        violations.extend(macro_uses(tree, source, relative));
    }
    if !CORE_CHOOSERS
        .iter()
        .any(|allowed| relative.starts_with(allowed))
    {
        violations.extend(core_cfg_uses(tree, source, relative));
    }
    if !test_source
        && !crate::core_api::CORE_FILES
            .iter()
            .any(|file| relative.starts_with(file))
    {
        violations.extend(component_uses(tree, source, relative));
    }
    if !test_source
        && COMPONENT_CRATES
            .iter()
            .any(|component| relative.starts_with(component))
    {
        violations.extend(document_uses(tree, source, relative));
    }
    violations
}

fn attribute_named(node: &impl HasAttrs, name: &str) -> bool {
    node.attrs().any(|attribute| {
        attribute
            .path()
            .and_then(|path| path.segment())
            .and_then(|segment| segment.name_ref())
            .is_some_and(|found| found.text() == name)
    })
}

fn has_receiver(function: &ast::Fn) -> bool {
    function
        .param_list()
        .is_some_and(|params| params.self_param().is_some())
}

fn component_uses(tree: &SourceFile, source: &str, relative: &str) -> Vec<String> {
    let mut violations = Vec::new();
    for function in tree.syntax().descendants().filter_map(ast::Fn::cast) {
        if attribute_named(&function, "component") {
            let block = function.syntax().parent().and_then(|list| list.parent());
            let unmarked = block.is_some_and(|block| {
                ast::Trait::cast(block.clone())
                    .is_some_and(|block| !attribute_named(&block, "component"))
                    || ast::Impl::cast(block)
                        .is_some_and(|block| !attribute_named(&block, "component"))
            });
            if unmarked {
                let offset = u32::from(function.syntax().text_range().start()) as usize;
                let line = source[..offset].matches('\n').count() + 1;
                violations.push(format!("component method outside a component block: {relative}:{line} a #[component] method needs #[component] on its trait or impl block too"));
            }
            continue;
        }
        if attribute_named(&function, "test") || has_receiver(&function) {
            continue;
        }
        let uncovered = function
            .syntax()
            .descendants()
            .filter_map(ast::MacroCall::cast)
            .any(|call| {
                if !call
                    .path()
                    .and_then(|path| path.segment())
                    .and_then(|segment| segment.name_ref())
                    .is_some_and(|name| name.text() == "view")
                {
                    return false;
                }
                let mut deferred = false;
                for parent in call.syntax().ancestors().skip(1) {
                    deferred |= ast::ClosureExpr::can_cast(parent.kind());
                    if let Some(owner) = ast::Fn::cast(parent.clone()) {
                        return owner.syntax() == function.syntax();
                    }
                    if let Some(renderer) = ast::MethodCallExpr::cast(parent.clone())
                        && renderer.name_ref().is_some_and(|name| {
                            matches!(name.text(), "with_sheet" | "with_toolbar" | "build")
                        })
                    {
                        return false;
                    }
                    if let Some(renderer) = ast::CallExpr::cast(parent)
                        && (calls(&renderer, "render")
                            || calls(&renderer, "render_fragment")
                            || calls(&renderer, "render_to_string")
                            || calls(&renderer, "build")
                            || calls(&renderer, "enter")
                            || calls(&renderer, "run")
                            || calls(&renderer, "hydrate")
                            || calls(&renderer, "mount")
                            || deferred_renderer(&renderer)
                            || (deferred && calls(&renderer, "store")))
                    {
                        return false;
                    }
                }
                false
            });
        if uncovered {
            let offset = u32::from(function.syntax().text_range().start()) as usize;
            let line = source[..offset].matches('\n').count() + 1;
            violations.push(format!("view outside component: {relative}:{line} a function using view! must be #[component], except a top-level renderer"));
        }
    }
    violations
}

fn deferred_renderer(call: &ast::CallExpr) -> bool {
    let Some(ast::Expr::PathExpr(expression)) = call.expr() else {
        return false;
    };
    let Some(path) = expression.path() else {
        return false;
    };
    let constructor = path.segment().and_then(|segment| segment.name_ref());
    let kind = path
        .qualifier()
        .and_then(|path| path.segment())
        .and_then(|segment| segment.name_ref());
    constructor.is_some_and(|name| name.text() == "new")
        && kind.is_some_and(|name| {
            matches!(
                name.text(),
                "Render" | "RenderFn" | "Build" | "BuildFn" | "CompletionMenu"
            )
        })
}

fn primitive_uses(tree: &SourceFile, source: &str, relative: &str) -> Vec<String> {
    module_lines(tree, source, "primitives")
        .into_iter()
        .map(|line| {
            format!(
                "primitive outside beui: {relative}:{line} only beui's own crates use beui::primitives; import beui::styled::* instead"
            )
        })
        .collect()
}

fn canvas_uses(tree: &SourceFile, source: &str, relative: &str) -> Vec<String> {
    module_lines(tree, source, "canvas")
        .into_iter()
        .map(|line| {
            format!(
                "beui::canvas not enabled: {relative}:{line} only a crate drawing its own content (a canvas, a map, a game board) uses beui::canvas, and beui_rules.rs lists those; use a component of beui::styled, or add the one that is missing"
            )
        })
        .collect()
}

fn state_shade_uses(tree: &SourceFile, source: &str, relative: &str) -> Vec<String> {
    tree.syntax()
        .descendants()
        .filter_map(ast::Path::cast)
        .filter_map(|path| {
            let kind = path.qualifier()?.segment()?.name_ref()?;
            let role = path.segment()?.name_ref()?;
            (matches!(kind.text(), "ColorRole" | "TextColor") && STATE_SHADES.contains(&role.text()))
                .then(|| (path, role.text().to_owned()))
        })
        .map(|(path, role)| {
            let offset = u32::from(path.syntax().text_range().start()) as usize;
            let line = source[..offset].matches('\n').count() + 1;
            format!(
                "state shade outside beui: {relative}:{line} `{role}` is how a control of beui::styled looks while hovered or pressed; use a role that says what this is, or a component that has the state"
            )
        })
        .collect()
}

/// The lines naming beui's module `module`, by path or in a `use beui::{..}` list.
fn module_lines(tree: &SourceFile, source: &str, module: &str) -> BTreeSet<usize> {
    let line = |offset: ra_ap_syntax::TextSize| {
        source[..u32::from(offset) as usize].matches('\n').count() + 1
    };
    let tokens: Vec<_> = tree
        .syntax()
        .descendants_with_tokens()
        .filter_map(|element| element.into_token())
        .filter(|token| !token.kind().is_trivia() && !matches!(token.text(), ":" | "::"))
        .collect();
    let paths = tokens
        .windows(2)
        .filter(|pair| matches!(pair[0].text(), "beui" | "beui_view") && pair[1].text() == module)
        .map(|pair| line(pair[1].text_range().start()));
    let grouped = tree
        .syntax()
        .descendants()
        .filter_map(ast::Use::cast)
        .flat_map(|import| import.syntax().descendants())
        .filter_map(ast::UseTree::cast)
        .filter(|leaf| {
            let named = |tree: &ast::UseTree, last: bool| {
                tree.path().is_some_and(|path| {
                    let path = path.syntax().text().to_string();
                    match last {
                        true => matches!(path.rsplit("::").next(), Some("beui" | "beui_view")),
                        false => path.split("::").next() == Some(module),
                    }
                })
            };
            let group = leaf
                .syntax()
                .ancestors()
                .skip(1)
                .find_map(ast::UseTree::cast);
            named(leaf, false) && group.is_some_and(|group| named(&group, true))
        })
        .map(|leaf| line(leaf.syntax().text_range().start()));
    paths.chain(grouped).collect()
}

fn unstyled_uses(tree: &SourceFile, source: &str, relative: &str) -> Vec<String> {
    let tokens: Vec<_> = tree
        .syntax()
        .descendants_with_tokens()
        .filter_map(|element| element.into_token())
        .filter(|token| !token.kind().is_trivia() && !matches!(token.text(), ":" | "::"))
        .collect();
    tokens
        .iter()
        .filter(|token| {
            token.kind() == ra_ap_syntax::SyntaxKind::IDENT
                && matches!(token.text(), "unstyled" | "beui_components_unstyled")
        })
        .map(|token| {
            let offset = u32::from(token.text_range().start()) as usize;
            let line = source[..offset].matches('\n').count() + 1;
            format!(
                "unstyled outside beui: {relative}:{line} only beui's own crates use the unstyled layer; import beui::styled::* (Pressable makes content of your own pressable)"
            )
        })
        .collect()
}

fn macro_uses(tree: &SourceFile, source: &str, relative: &str) -> Vec<String> {
    tree.syntax()
        .descendants_with_tokens()
        .filter_map(|element| element.into_token())
        .filter(|token| token.text() == "beui_macros")
        .map(|token| {
            let offset = u32::from(token.text_range().start()) as usize;
            let line = source[..offset].matches('\n').count() + 1;
            format!(
                "beui_macros outside beui-tree: {relative}:{line} component, view and sample come with the reactive module beui's crates export (beui::reactive::*)"
            )
        })
        .collect()
}

fn fixed_extent_uses(tree: &SourceFile, source: &str, relative: &str) -> Vec<String> {
    let tokens: Vec<_> = tree
        .syntax()
        .descendants_with_tokens()
        .filter_map(|element| element.into_token())
        .filter(|token| !token.kind().is_trivia() && !matches!(token.text(), ":" | "::"))
        .collect();
    tokens
        .windows(2)
        .filter(|pair| pair[0].text() == "Extent" && pair[1].text() == "px")
        .map(|pair| {
            let offset = u32::from(pair[1].text_range().start()) as usize;
            let line = source[..offset].matches('\n').count() + 1;
            format!(
                "fixed extent outside beui: {relative}:{line} a styled length takes a Size for a fixed length (Size::Custom for one that comes from content); keep Extent for intrinsic, fill, fraction and bounds"
            )
        })
        .collect()
}

fn core_cfg_uses(tree: &SourceFile, source: &str, relative: &str) -> Vec<String> {
    let attributes = tree
        .syntax()
        .descendants()
        .filter_map(ast::Attr::cast)
        .filter(|attribute| {
            matches!(
                attribute.meta(),
                Some(ast::Meta::CfgMeta(_) | ast::Meta::CfgAttrMeta(_))
            )
        })
        .map(|attribute| attribute.syntax().clone());
    let macros = tree
        .syntax()
        .descendants()
        .filter_map(ast::MacroCall::cast)
        .filter(|call| {
            call.path()
                .is_some_and(|path| path.syntax().text() == "cfg")
        })
        .filter_map(|call| call.token_tree())
        .map(|tokens| tokens.syntax().clone());
    attributes
        .chain(macros)
        .filter_map(|node| {
            node.descendants_with_tokens()
                .filter_map(|element| element.into_token())
                .find(|token| token.text() == "beui_html")
        })
        .map(|token| {
            let offset = u32::from(token.text_range().start()) as usize;
            let line = source[..offset].matches('\n').count() + 1;
            format!(
                "core cfg outside the cores: {relative}:{line} only beui-view, beui-documents, beui, beui-core-html and beui-host-window choose by cfg(beui_html); elsewhere branch on `if CORE == Core::Html`"
            )
        })
        .collect()
}

fn document_uses(tree: &SourceFile, source: &str, relative: &str) -> Vec<String> {
    let tokens: Vec<_> = tree
        .syntax()
        .descendants_with_tokens()
        .filter_map(|element| element.into_token())
        .filter(|token| !token.kind().is_trivia() && !matches!(token.text(), ":" | "::"))
        .collect();
    tokens
        .iter()
        .enumerate()
        .filter(|(index, token)| {
            DOCUMENT_ACCESS.contains(&token.text())
                || (token.text() == "Document"
                    && index
                        .checked_sub(1)
                        .is_some_and(|before| tokens[before].text() == "document"))
        })
        .map(|(_, token)| {
            let offset = u32::from(token.text_range().start()) as usize;
            let line = source[..offset].matches('\n').count() + 1;
            format!(
                "document in a component: {relative}:{line} components reach the tree through beui::reactive's node functions and test helpers through Inspect, never through Document"
            )
        })
        .collect()
}

fn calls(call: &ast::CallExpr, function: &str) -> bool {
    let Some(ast::Expr::PathExpr(callee)) = call.expr() else {
        return false;
    };
    callee
        .path()
        .and_then(|path| path.segment())
        .and_then(|segment| segment.name_ref())
        .is_some_and(|name| name.text() == function)
}
