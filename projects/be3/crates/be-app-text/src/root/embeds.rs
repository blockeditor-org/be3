use std::collections::HashMap;
use std::ops::Range;

use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::be_block_content::be_block_model::Sequence;
use be_sdk_beui::be_block_content::block_url::{block_url, block_urls_in};
use be_sdk_beui::be_sdk_ui::{BlockLabel, Reach};
use be_sdk_beui::{LiveExt, label_glyph};
use be_type_image::ImageContent;
use beui::reactive::Get;
use beui::styled::{TextWidget, WidgetPlace};
use beui::{Thumbhash, Vec2};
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
    pub form: EmbedForm,
    pub available: bool,
    pub deleted: bool,
    /// What a picture looks like until it is drawn, which says its size too.
    pub thumbhash: Option<Thumbhash>,
}

/// How a block a text names is shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum EmbedForm {
    /// Among the words.
    Link,
    /// The text's blocks are not known yet, so nothing in its place.
    Waiting,
    /// A picture alone, in place of its line.
    Picture,
    /// Any other block, under its name, below its line.
    Card,
    /// Why nothing is shown, in place of its line.
    Missing(&'static str),
}

impl ResolvedEmbed {
    pub fn widget(&self) -> TextWidget {
        TextWidget {
            range: self.range.clone(),
            label: self.label.clone(),
            icon: self.icon,
            italic: self.automatic,
            broken: !self.available,
            place: match self.form {
                EmbedForm::Link => WidgetPlace::Inline,
                EmbedForm::Card => WidgetPlace::Below,
                EmbedForm::Waiting | EmbedForm::Picture | EmbedForm::Missing(_) => {
                    WidgetPlace::Instead
                }
            },
        }
    }

    /// How large a picture is, as its block says.
    pub fn size(&self) -> Option<Vec2> {
        let thumbhash = self.thumbhash.as_ref()?;
        Some(Vec2::new(thumbhash.width as f32, thumbhash.height as f32))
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
    let references = state.inner().dependencies.get();
    let waiting = references.is_err();
    let references = references.unwrap_or_default();
    let types = state.editor.block_types().get();
    let referenced = references
        .iter()
        .map(|reference| (reference.id, reference))
        .collect::<HashMap<_, _>>();
    let block_id = state.block_id;
    parsed
        .into_iter()
        .filter(|embed| embed.reference != block_id)
        .map(|embed| {
            let id = embed.reference;
            let info = match referenced.get(&id) {
                Some(info) => Some((*info).clone()),
                None => state.editor.info(id).get(),
            };
            let available = info.is_some();
            let thumbhash = (info.as_ref()).and_then(|info| info.thumbhash());
            let label = info.map(|info| info.label(types.as_ref()));
            let label = label.unwrap_or_else(|| BlockLabel {
                block_type: Uuid::nil(),
                icon: None,
                name: "Broken link".to_owned(),
                automatic: true,
                reach: Reach::Open,
                deleted: false,
            });
            let form = match (embed.large, available, label.reach) {
                (false, ..) => EmbedForm::Link,
                (true, false, _) if waiting => EmbedForm::Waiting,
                (true, false, _) => EmbedForm::Missing("Block unavailable"),
                (true, true, Reach::NoAccess) => EmbedForm::Missing("No access"),
                _ if label.block_type == ImageContent::CONTENT_TYPE => EmbedForm::Picture,
                _ => EmbedForm::Card,
            };
            ResolvedEmbed {
                range: embed.range,
                id,
                block_type: label.block_type,
                icon: label_glyph(&label),
                label: label.name,
                automatic: label.automatic,
                form,
                available,
                deleted: label.deleted,
                thumbhash: thumbhash.map(|thumbhash| Thumbhash {
                    hash: thumbhash.hash,
                    width: thumbhash.width,
                    height: thumbhash.height,
                }),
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
