use super::*;

#[test]
fn a_new_account_writes_down_its_recovery_words() {
    paintings_of("a_new_account_writes_down_its_recovery_words", || {
        let words = "amber basin cedar delta ember fjord grove haven inlet jetty knoll larch";
        let words: Vec<String> = words.split(' ').map(str::to_owned).collect();
        view! {
            <RecoveryWords
                who={said("ada@files.example")}
                words={create_memo(move || words.clone())}
                replacing={create_memo(|| false)}
                back={|| {}}
                on_switch={|| {}}
                on_copy={|| {}}
                on_written={|| {}}
            />
        }
    });
}
