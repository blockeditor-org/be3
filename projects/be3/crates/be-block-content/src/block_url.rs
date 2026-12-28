use std::ops::Range;

use be_block_model::{Search, Sequence};
use uuid::Uuid;

pub const MARKER: &str = "#block/";
const UUID_TEXT_BYTES: usize = 36;
pub const MAX_BASE_BYTES: usize = 512;
pub const BLOCK_URL_FRAGMENT_BYTES: usize = MARKER.len() + UUID_TEXT_BYTES * 2 + 1;
pub const BLOCK_URL_MAX_BYTES: usize = MAX_BASE_BYTES + BLOCK_URL_FRAGMENT_BYTES;
const SCHEMES: [&[u8]; 2] = [b"https://", b"http://"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BlockUrl {
    pub range: Range<usize>,
    pub block: Uuid,
    pub organization_id: Uuid,
}

pub fn block_url(base: &str, organization_id: Uuid, id: Uuid) -> String {
    let base = base.split('#').next().unwrap_or_default();
    format!("{base}{MARKER}{organization_id}/{id}")
}

fn parse_uuid_at(bytes: &[u8], start: usize, end: usize) -> Option<Uuid> {
    std::str::from_utf8(bytes.get(start..end)?)
        .ok()
        .and_then(|text| Uuid::parse_str(text).ok())
}

fn parse_fragment(bytes: &[u8], start: usize) -> Option<(usize, Uuid, Uuid)> {
    let organization_end = start + UUID_TEXT_BYTES;
    let organization_id = parse_uuid_at(bytes, start, organization_end)?;
    if bytes.get(organization_end) != Some(&b'/') {
        return None;
    }
    let id_start = organization_end + 1;
    let id_end = id_start + UUID_TEXT_BYTES;
    let id = parse_uuid_at(bytes, id_start, id_end)?;
    Some((id_end, id, organization_id))
}

fn ends_a_url(byte: u8) -> bool {
    byte.is_ascii_whitespace() || matches!(byte, b'(' | b')' | b'<' | b'>' | b'"' | b'\'' | b'`')
}

fn base_start(bytes: &[u8], marker: usize, floor: usize) -> usize {
    let lowest = marker.saturating_sub(MAX_BASE_BYTES).max(floor);
    let mut start = marker;
    while start > lowest && !ends_a_url(bytes[start - 1]) {
        start -= 1;
    }
    SCHEMES
        .iter()
        .filter_map(|scheme| {
            memchr::memmem::rfind(&bytes[start..marker], scheme).map(|found| start + found)
        })
        .max()
        .unwrap_or(marker)
}

pub fn parse_block_urls(bytes: &[u8]) -> Vec<BlockUrl> {
    let finder = memchr::memmem::Finder::new(MARKER.as_bytes());
    let mut urls = Vec::new();
    let mut from = 0;
    let mut floor = 0;
    while let Some(found) = finder.find(&bytes[from..]) {
        let marker = from + found;
        from = marker + 1;
        let Some((end, block, organization_id)) = parse_fragment(bytes, marker + MARKER.len())
        else {
            continue;
        };
        if bytes
            .get(end)
            .is_some_and(|byte| byte.is_ascii_alphanumeric() || matches!(*byte, b'-' | b'_' | b'/'))
        {
            continue;
        }
        urls.push(BlockUrl {
            range: base_start(bytes, marker, floor)..end,
            block,
            organization_id,
        });
        from = end;
        floor = end;
    }
    urls
}

struct BlockUrls;

impl Search<u8> for BlockUrls {
    /// The one before it, up to whose end one may start, and that one's own.
    const REACH: usize = 2 * BLOCK_URL_MAX_BYTES;

    fn find(bytes: &[u8]) -> Vec<Range<usize>> {
        let urls = parse_block_urls(bytes).into_iter();
        urls.map(|url| url.range).collect()
    }
}

/// `parse_block_urls` of a text that is edited, which goes over what changed alone.
pub fn block_urls_in(text: &Sequence<u8>) -> Vec<BlockUrl> {
    let read = |range: &Range<usize>| {
        let ids = range.end - UUID_TEXT_BYTES * 2 - 1..range.end;
        let (_, block, organization_id) = parse_fragment(&text.items_in(ids), 0)?;
        Some(BlockUrl {
            range: range.clone(),
            block,
            organization_id,
        })
    };
    text.found::<BlockUrls>().iter().filter_map(read).collect()
}

/// Where the id of `block` sits in each block URL in `text` that names it: the ranges to
/// rewrite to point those URLs at another block.
pub fn block_id_ranges(text: &Sequence<u8>, block: Uuid) -> Vec<Range<usize>> {
    block_urls_in(text)
        .into_iter()
        .filter(|url| url.block == block)
        .map(|url| url.range.end - UUID_TEXT_BYTES..url.range.end)
        .collect()
}
