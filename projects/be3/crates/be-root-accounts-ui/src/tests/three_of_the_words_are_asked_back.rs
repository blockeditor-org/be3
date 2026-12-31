use super::*;

/// The words that are not right are named, and what was typed stays to be put right.
#[test]
fn three_of_the_words_are_asked_back() {
    paintings_of("three_of_the_words_are_asked_back", || {
        let typed = ["cedar", "groove", ""].map(|word| create_signal(word.to_owned()));
        view! {
            <RecoveryCheck
                asked={create_memo(|| vec![3, 7, 11])}
                typed={typed.to_vec()}
                error={create_memo(|| Some("Word 7 isn’t right.".to_owned()))}
                busy={create_memo(|| false)}
                back={|| {}}
                on_done={|| {}}
            />
        }
    });
}
