use std::collections::HashMap;
use std::ops::Range;

use be_sdk_beui::be_block_content::be_block_model::Sequence;
use be_sdk_beui::be_block_content::block_url::{block_url, block_urls_in};
use be_sdk_beui::be_sdk_ui::{BlockLabel, Reach};
use be_sdk_beui::{LiveExt, label_glyph};
use beui::reactive::Get;
use beui::styled::TextWidget;
use beui_text_editor_core::TextLanguage;
use uuid::Uuid;

use super::state::State;

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ResolvedEmbed {
    pub range: Range<usize>,
    pub id: Uuid,
    pub block_type: Uuid,
    pub label: String,
    pub icon: Option<be_sdk_beui::beui::icons::Glyph>,
    pub automatic: bool,
    pub large: bool,
    pub available: bool,
    pub deleted: bool,
}

impl ResolvedEmbed {
    pub fn widget(&self) -> TextWidget {
        TextWidget {
            range: self.range.clone(),
            label: self.label.clone(),
            icon: self.icon,
            italic: self.automatic,
            broken: !self.available,
            block: self.large,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ParsedEmbed {
    pub range: Range<usize>,
    pub reference: Uuid,
    pub large: bool,
}

pub(crate) fn resolve_embeds(state: &State) -> Vec<ResolvedEmbed> {
    let markdown = state.text.language().get_untracked() == TextLanguage::Markdown;
    let parsed = state
        .inner()
        .document
        .with_text(|text| parse_embeds(text, state.organization_id, markdown));
    let references = state.inner().dependencies.read().unwrap_or_default();
    let types = state.editor.block_types().read();
    let referenced = references
        .iter()
        .map(|reference| (reference.id, reference.label(types.as_ref())))
        .collect::<HashMap<_, _>>();
    let block_id = state.block_id;
    parsed
        .into_iter()
        .filter(|embed| embed.reference != block_id)
        .map(|embed| {
            let id = embed.reference;
            let label = referenced.get(&id).cloned().or_else(|| {
                state
                    .inner()
                    .client
                    .info(id)
                    .read()
                    .map(|block| block.label(types.as_ref()))
            });
            let available = label.is_some();
            let label = label.unwrap_or_else(|| BlockLabel {
                block_type: Uuid::nil(),
                icon: None,
                name: "Broken link".to_owned(),
                automatic: true,
                reach: Reach::Open,
                deleted: false,
            });
            ResolvedEmbed {
                range: embed.range,
                id,
                block_type: label.block_type,
                icon: label_glyph(&label),
                label: label.name,
                automatic: label.automatic,
                large: embed.large,
                available,
                deleted: label.deleted,
            }
        })
        .collect()
}

pub(crate) fn image_embed_directive(
    link_base: &str,
    organization_id: Uuid,
    reference: &Uuid,
    source_name: &str,
    markdown: bool,
) -> String {
    let url = block_url(link_base, organization_id, *reference);
    if markdown {
        format!("![{source_name}]({url})")
    } else {
        url
    }
}

pub(crate) fn parse_embeds(
    text: &Sequence<u8>,
    organization_id: Uuid,
    markdown: bool,
) -> Vec<ParsedEmbed> {
    let bytes = text.visible();
    block_urls_in(text)
        .into_iter()
        .filter(|url| url.organization_id == organization_id)
        .map(|url| {
            let image_range = markdown
                .then(|| markdown_image_range(&bytes, &url.range))
                .flatten();
            ParsedEmbed {
                range: url.range,
                reference: url.block,
                large: image_range.is_some(),
            }
        })
        .collect()
}

fn markdown_image_range(bytes: &[u8], url: &Range<usize>) -> Option<Range<usize>> {
    if url.start < 3
        || bytes.get(url.start - 2..url.start)? != b"]("
        || bytes.get(url.end) != Some(&b')')
    {
        return None;
    }
    let line_start = bytes[..url.start - 2]
        .iter()
        .rposition(|byte| *byte == b'\n')
        .map_or(0, |newline| newline + 1);
    let image_start = bytes[line_start..url.start - 2]
        .windows(2)
        .rposition(|window| window == b"![")?
        + line_start;
    let image_end = url.end + 1;
    let line_end = bytes[image_end..]
        .iter()
        .position(|byte| *byte == b'\n')
        .map_or(bytes.len(), |newline| image_end + newline);
    let whitespace = |byte: &u8| matches!(*byte, b' ' | b'\t' | b'\r');
    (bytes[line_start..image_start].iter().all(whitespace)
        && bytes[image_end..line_end].iter().all(whitespace))
    .then_some(image_start..image_end)
}
