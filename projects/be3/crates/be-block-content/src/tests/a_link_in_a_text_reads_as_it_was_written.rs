use crate::block_url::{block_url, parse_block_urls};
use uuid::Uuid;

/// A text holds its links as this text, which every later build must find in it.
#[test]
fn a_link_in_a_text_reads_as_it_was_written() {
    const WRITTEN: &str = "https://example.com/app#block/\
        0a1b2c3d-4e5f-4061-8273-8495a6b7c8d9/f0e1d2c3-b4a5-4697-8877-665544332211";
    let organization = Uuid::from_u128(0x0a1b_2c3d_4e5f_4061_8273_8495_a6b7_c8d9);
    let block = Uuid::from_u128(0xf0e1_d2c3_b4a5_4697_8877_6655_4433_2211);
    assert_eq!(
        block_url("https://example.com/app", organization, block),
        WRITTEN
    );
    let read = parse_block_urls(format!("see {WRITTEN}, then").as_bytes());
    assert_eq!(read.len(), 1);
    assert_eq!(
        (read[0].organization_id, read[0].block),
        (organization, block)
    );
}
