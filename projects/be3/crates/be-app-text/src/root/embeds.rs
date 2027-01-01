use std::collections::{HashMap, HashSet};
use std::ops::Range;

use be_sdk_beui::be_block_content::be_block_model::Sequence;
use be_sdk_beui::be_block_content::block_url::{block_url, block_urls_in};
use be_sdk_beui::be_sdk_ui::{BlockLabel, Reach};
use be_sdk_beui::{BlockQuery, LiveExt, label_glyph};
use beui::reactive::{Get, Pending};
use beui::styled::TextWidget;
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
    /// Its picture, in place of its line.
    Pictured,
    /// Its name in place of its line, and why nothing else is shown once that is known.
    Missing(Option<&'static str>),
}

impl ResolvedEmbed {
    pub fn widget(&self) -> TextWidget {
        TextWidget {
            range: self.range.clone(),
            label: self.label.clone(),
            note: self.note().unwrap_or_default().to_owned(),
            icon: self.icon,
            italic: self.automatic,
            broken: !self.available,
            block: self.form != EmbedForm::Link,
        }
    }

    /// Why it cannot be shown, where that is known, or that it is deleted.
    pub fn note(&self) -> Option<&'static str> {
        match self.form {
            EmbedForm::Missing(why) => why,
            _ => self.deleted.then_some("In Recently Deleted"),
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
    /// The name the text has for it, if it is shown in place of its line.
    pub large: Option<String>,
    /// Whether it names another organization: a block of this one that came from there, with the
    /// text or since (an account attached), or a link to what is not here.
    pub elsewhere: bool,
}

pub(crate) fn resolve_embeds(state: &State) -> Vec<ResolvedEmbed> {
    let markdown = state.text.language().get_untracked() == TextLanguage::Markdown;
    let parsed = state
        .inner()
        .document
        .with_text(|text| parse_embeds(text, state.organization_id, markdown));
    let references = state.inner().dependencies.get();
    let answered = !matches!(references, Err(Pending::Loading));
    let references = references.unwrap_or_default();
    let types = state.editor.block_types().get();
    let referenced = references
        .iter()
        .map(|reference| (reference.id, reference))
        .collect::<HashMap<_, _>>();
    let block_id = state.block_id;
    let unlisted: HashSet<Uuid> = parsed
        .iter()
        .filter(|embed| answered && embed.large.is_some())
        .map(|embed| embed.reference)
        .filter(|id| *id != block_id && !referenced.contains_key(id))
        .collect();
    let inner = state.inner();
    let mut asked = inner.unlisted.borrow_mut();
    asked.retain(|id, _| unlisted.contains(id));
    for id in unlisted {
        (asked.entry(id)).or_insert_with(|| state.editor.blocks(BlockQuery::Block(id)));
    }
    parsed
        .into_iter()
        .filter(|embed| embed.reference != block_id)
        .filter_map(|embed| {
            let id = embed.reference;
            let unlisted = asked.get(&id).map(|unlisted| unlisted.get());
            let absent = unlisted.as_ref().is_some_and(|unlisted| match unlisted {
                Ok(found) => found.is_empty(),
                Err(waits) => matches!(waits, Pending::Failed(_)),
            });
            let found = unlisted.and_then(Result::ok).unwrap_or_default();
            let info = match referenced.get(&id) {
                Some(info) => Some((*info).clone()),
                None => (found.into_iter().next()).or_else(|| state.editor.info(id).get()),
            };
            let available = info.is_some();
            if embed.elsewhere && !available {
                return None;
            }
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
            let form = match (&embed.large, available, label.reach) {
                (None, ..) => EmbedForm::Link,
                (Some(_), false, _) => EmbedForm::Missing(absent.then_some("Block unavailable")),
                (Some(_), true, Reach::NoAccess) => EmbedForm::Missing(Some("No access")),
                _ => EmbedForm::Pictured,
            };
            let name = match (form, embed.large) {
                (EmbedForm::Missing(_), Some(name)) => name,
                _ => label.name.clone(),
            };
            Some(ResolvedEmbed {
                range: embed.range,
                id,
                block_type: label.block_type,
                icon: label_glyph(&label),
                label: name,
                automatic: label.automatic,
                form,
                available,
                deleted: label.deleted,
                thumbhash: thumbhash.map(|thumbhash| Thumbhash {
                    hash: thumbhash.hash,
                    width: thumbhash.width,
                    height: thumbhash.height,
                }),
            })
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
        .map(|url| {
            let name = markdown.then(|| picture_name(&bytes, &url.range)).flatten();
            ParsedEmbed {
                range: url.range,
                reference: url.block,
                large: name,
                elsewhere: url.organization_id != organization_id,
            }
        })
        .collect()
}

/// The name a line gives `url`, where all it holds is a picture of that.
fn picture_name(bytes: &[u8], url: &Range<usize>) -> Option<String> {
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
    .then(|| String::from_utf8_lossy(&bytes[image_start + 2..url.start - 2]).into_owned())
}
