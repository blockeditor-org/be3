use super::*;

#[test]
fn bytes_travel_as_one_run() {
    let data: Vec<u8> = (0..1000).map(|i| (i % 251) as u8).collect();
    let encoded = bytes(&Blob { data: data.clone() });
    // Two keys, each with a length of three bytes, and the bytes as they are.
    assert_eq!(encoded.len(), 2 * (1 + 3) + 1000);
    assert_eq!(&encoded[8..], &data[..]);
    assert_eq!(decode::<Blob>(&encoded), Ok(Blob { data }));
}
