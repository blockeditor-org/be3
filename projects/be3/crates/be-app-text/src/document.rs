use be_sdk_beui::be_block_content::be_block_model::{Document as Content, Edit, ObjectId};
use be_sdk_beui::be_block_content::block_url::{BLOCK_URL_MAX_BYTES, parse_block_urls};

use be_sdk_text::live_text::{LiveText, TextField};
use beui_text_editor_core::{TextIndentation, TextLanguage};

pub use be_sdk_text::live_text::History;
use be_type_text::TextBlock;

#[cfg(test)]
mod tests;

pub struct TextBody;

pub type BlockDocument = LiveText<TextBody>;

impl TextField for TextBody {
    type Root = TextBlock;

    fn object(&self) -> ObjectId {
        ObjectId::ROOT
    }

    fn field(&self) -> u16 {
        TextBlock::BODY.index()
    }

    fn settings(&self, content: &Content<TextBlock>) -> Option<(TextLanguage, TextIndentation)> {
        Some((
            editor_language(&content.field(ObjectId::ROOT, TextBlock::LANGUAGE)),
            editor_indentation(content.field(ObjectId::ROOT, TextBlock::INDENTATION)),
        ))
    }

    fn set_language(&self, language: TextLanguage) -> Option<Edit> {
        Some(TextBlock::set_language(block_language(language)))
    }

    fn set_indentation(&self, indentation: TextIndentation) -> Option<Edit> {
        Some(TextBlock::set_indentation(block_indentation(indentation)))
    }
}

pub fn inside_block_url(bytes: &[u8], index: usize) -> bool {
    let start = index.saturating_sub(BLOCK_URL_MAX_BYTES);
    let end = (index + BLOCK_URL_MAX_BYTES).min(bytes.len());
    parse_block_urls(&bytes[start..end])
        .iter()
        .any(|url| url.range.start + start < index && index < url.range.end + start)
}

pub fn block_language(language: TextLanguage) -> be_type_text::TextLanguage {
    be_type_text::TextLanguage::of(match language {
        TextLanguage::Markdown | TextLanguage::RichText => "md",
        TextLanguage::PlainText => "txt",
        TextLanguage::Rust => "rs",
        TextLanguage::Zig => "zig",
        TextLanguage::Toml => "toml",
    })
}

/// What the editor takes a text to be in: one of a language it does not know is plain.
pub fn editor_language(language: &be_type_text::TextLanguage) -> TextLanguage {
    match language.extension() {
        "md" => TextLanguage::Markdown,
        "rs" => TextLanguage::Rust,
        "zig" => TextLanguage::Zig,
        "toml" => TextLanguage::Toml,
        _ => TextLanguage::PlainText,
    }
}

pub const fn block_indentation(indentation: TextIndentation) -> be_type_text::TextIndentation {
    match indentation {
        TextIndentation::Tabs => be_type_text::TextIndentation::Tabs,
        TextIndentation::Spaces { width } => be_type_text::TextIndentation::Spaces { width },
    }
}

pub const fn editor_indentation(indentation: be_type_text::TextIndentation) -> TextIndentation {
    match indentation {
        be_type_text::TextIndentation::Tabs => TextIndentation::Tabs,
        be_type_text::TextIndentation::Spaces { width } => TextIndentation::Spaces { width },
    }
}
