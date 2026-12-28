use super::*;

/// The words of a phrase and the entropy they stand for are BIP 39's own: its English list, as it
/// is published, and one of its test vectors.
#[test]
fn the_words_of_a_phrase_are_what_they_were_before() {
    let list: String = (bip39::Language::English.word_list().iter())
        .map(|word| format!("{word}\n"))
        .collect();
    assert_eq!(
        hex::encode(Sha256::digest(list)),
        "2f5eed53a4727b4bf8880d8f3f199efc90e58503646d9ff8eff3a2ed3b24dbda"
    );
    assert_eq!(phrase().entropy, [0x7f; 16]);
}
