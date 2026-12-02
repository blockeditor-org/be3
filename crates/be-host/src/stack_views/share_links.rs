//! A share link being opened as be-host's own dialog shows it (`ShareLinkView`), from the block
//! stack's state of it (`ShareLinks`, which also words a root guest's `ShareLinksArea`).

use be_host_stack::SharePreview;

use crate::ui::ShareLinkView;
use be_host_core::share_link::ShareLinks;

/// The host's own share link dialog, while it is open.
pub(crate) fn view(links: &ShareLinks) -> Option<ShareLinkView> {
    if !links.open {
        return None;
    }
    Some(ShareLinkView {
        offer: links.offered.as_ref().map(|(_, preview)| offered(preview)),
        opened: links.opened.as_ref().map(|opened| {
            format!(
                "{} is open to you: you find it under Shared with me in {}.",
                named(opened),
                organization(opened)
            )
        }),
        busy: links.busy,
        error: links.error.clone(),
    })
}

/// The most of a block's name the dialog shows: the name is its maker's word, sealed with the
/// link's code, so it is shown as text on one line and cut short.
const MAX_NAME_CHARS: usize = 60;

fn named(preview: &SharePreview) -> String {
    let words: Vec<&str> = preview
        .name
        .split(|character: char| character.is_whitespace() || character.is_control())
        .filter(|word| !word.is_empty())
        .collect();
    let name: String = words
        .join(" ")
        .chars()
        .filter(|character| !character.is_control())
        .collect();
    match name.chars().count() {
        0 => "The block".to_owned(),
        count if count > MAX_NAME_CHARS => format!(
            "“{}…”",
            name.chars().take(MAX_NAME_CHARS).collect::<String>()
        ),
        _ => format!("“{name}”"),
    }
}

fn organization(preview: &SharePreview) -> String {
    match preview.organization_name.trim().is_empty() {
        true => "its organization".to_owned(),
        false => preview.organization_name.clone(),
    }
}

/// What the person is asked before opening a link: what it shares, where, what it lets them
/// do, and whether they join the organization as a guest.
fn offered(preview: &SharePreview) -> String {
    let can = match preview.access {
        be_block_graph::Access::Edit => "view and edit it",
        be_block_graph::Access::Join => "join it while someone hosts it",
        _ => "view it",
    };
    let guest = match preview.guest {
        true => format!(
            " You will join {} as a guest: you see only what links share with you there.",
            organization(preview)
        ),
        false => String::new(),
    };
    format!(
        "Open {} in {}? You can {can}.{guest}",
        named(preview),
        organization(preview)
    )
}
