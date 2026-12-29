use super::*;
use crate::plain::export_name;
use be_wasm_schema::Schema;
use uuid::Uuid;

mod a_blob_decoded_without_its_payload_keeps_its_payloads_range_as_its_header_grows;
mod a_blob_made_of_a_stored_part_reuses_it_without_its_bytes;
mod a_blob_puts_its_header_before_its_payload;
mod a_blob_saves_its_header_and_payload_as_separate_parts;
mod a_block_link_is_found_by_its_fragment_whatever_its_host;
mod a_decoded_blob_reads_its_payload_from_where_it_was_stored;
mod a_link_in_a_text_reads_as_it_was_written;
mod a_long_name_is_cut_and_keeps_its_extension;
mod a_set_absorbed_drops_an_earlier_set_only_when_nothing_else_reads_it;
mod a_view_keeps_a_kind_of_the_blocks_written_last;
mod a_view_state_is_written_read_and_skipped_when_unchanged;
mod a_view_states_refs_are_repointed_and_blanked_by_its_children;
mod an_exported_files_name_holds_no_path;
mod block_metadata_keeps_keys_it_does_not_know_and_reads_each_key_alone;
mod block_urls_include_organization_and_reject_malformed_paths;
mod block_urls_kept_through_edits_are_those_of_the_text_read_whole;
mod defined_metadata_merges_key_by_key;
mod each_metadata_key_is_found_by_its_id_and_reads_as_its_type;
mod icon_overrides_round_trip_and_merge_independently;
mod metadata_that_points_to_a_block_lists_it_as_a_reference;

#[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
#[schema(unfrozen)]
struct Header {
    source_name: String,
    media_type: String,
}

struct Bytes;

impl crate::blob::BlobKind for Bytes {
    const CONTENT_TYPE: Uuid = Uuid::from_u128(0x6279_7465_732d_626c_6f63_6b2d_7465_7374);

    type Header = Header;

    fn name(header: &Header) -> &str {
        &header.source_name
    }
}

type BytesContent = crate::blob::Blob<Bytes>;

fn header(name: &str) -> Header {
    Header {
        source_name: name.into(),
        media_type: "image/png".into(),
    }
}

fn image(name: &str, payload: &[u8]) -> BytesContent {
    BytesContent::new(header(name), payload.to_vec())
}
mod view_states_of_blocks_written_apart_merge;

#[derive(Debug, PartialEq, Schema)]
#[schema(unfrozen)]
struct Sorted(u32);

impl ViewStateKind for Sorted {
    const ID: Uuid = Uuid::from_u128(1);
}

fn numbered(number: usize) -> Uuid {
    Uuid::from_u128(number as u128 + 1)
}

fn keep(view: &mut EditorViewContent, of: Option<usize>, value: Option<u32>, time: u64) {
    let edit = view.root().set_view_state(
        of.map(numbered),
        value.map(Sorted).as_ref(),
        time,
        Uuid::nil(),
    );
    view.apply(&edit.expect("encodes").expect("a change"));
}

fn kept(view: &EditorViewContent) -> Vec<(Uuid, u32)> {
    let mut kept: Vec<_> = view
        .root()
        .by_block::<Sorted>()
        .map(|(of, sorted)| (of, sorted.0))
        .collect();
    kept.sort_unstable();
    kept
}
