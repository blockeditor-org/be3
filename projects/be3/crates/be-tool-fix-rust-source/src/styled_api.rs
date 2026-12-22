//! What beui's styled layer may offer: components that say what they are for, not the boxes and
//! faces they are made of (projects/be3/decisions/beui_styled_api_is_semantic.md).

use ra_ap_syntax::ast::{self, AstNode, HasName, HasVisibility};
use ra_ap_syntax::{SourceFile, SyntaxNode};

const STYLED: &str = "projects/be3/crates/beui-components-styled/src/";

/// The base pieces styled passes on: they lay out or keep content, with no look or input of
/// their own.
const LAYOUT: [&str; 9] = [
    "Break",
    "GridCell",
    "KeepAlive",
    "Kept",
    "Layers",
    "ListItem",
    "TextChild",
    "TextItem",
    "VirtualList",
];

/// The unstyled pieces that are `beui::canvas`'s, not styled's.
const CANVAS: [&str; 5] = [
    "Overlay",
    "PanZoom",
    "PanZoomApi",
    "PanZoomHandle",
    "PanZoomView",
];

/// The state a control's face is painted from, which only the control knows.
const STATE: &str = "hovered";

pub(crate) fn styled_api_violations(
    tree: &SourceFile,
    source: &str,
    relative: &str,
) -> Vec<String> {
    if !relative.starts_with(STYLED) {
        return Vec::new();
    }
    let at = |node: &SyntaxNode| {
        let offset = u32::from(node.text_range().start()) as usize;
        format!("{relative}:{}", source[..offset].matches('\n').count() + 1)
    };
    let mut violations = Vec::new();
    for node in tree.syntax().descendants() {
        if let Some(import) = ast::Use::cast(node.clone())
            && public(&import)
        {
            for leaf in crate::use_leaves(&import) {
                let Some((module, name)) = leaf.rsplit_once("::") else {
                    continue;
                };
                let primitive = module.starts_with("beui_view::primitives")
                    && !LAYOUT.contains(&name.split(' ').next().unwrap_or(name));
                let canvas = module.starts_with("beui_components_unstyled")
                    && CANVAS.contains(&name.split(' ').next().unwrap_or(name));
                if primitive || canvas {
                    violations.push(format!(
                        "primitive in the styled API: {} `{name}` is not beui::styled's to offer; what draws its own content takes it from beui::canvas",
                        at(import.syntax())
                    ));
                }
            }
        }
        if let Some(function) = ast::Fn::cast(node.clone())
            && public(&function)
            && function.param_list().is_some_and(|parameters| {
                parameters.params().any(|parameter| {
                    parameter
                        .pat()
                        .is_some_and(|pattern| pattern.syntax().text() == STATE)
                })
            })
        {
            violations.push(state(&at(function.syntax()), function.name()));
        }
        if let Some(record) = ast::Struct::cast(node)
            && public(&record)
            && let Some(ast::FieldList::RecordFieldList(fields)) = record.field_list()
            && fields.fields().any(|field| {
                public(&field) && field.name().is_some_and(|name| name.text() == STATE)
            })
        {
            violations.push(state(&at(record.syntax()), record.name()));
        }
    }
    violations
}

fn public(item: &impl HasVisibility) -> bool {
    item.visibility()
        .is_some_and(|visibility| visibility.syntax().text() == "pub")
}

fn state(place: &str, name: Option<ast::Name>) -> String {
    let name = name.map(|name| name.text().to_string()).unwrap_or_default();
    format!(
        "face in the styled API: {place} `{name}` takes `{STATE}`, which only the control it is the face of knows; make it pub(crate), and offer the control"
    )
}
