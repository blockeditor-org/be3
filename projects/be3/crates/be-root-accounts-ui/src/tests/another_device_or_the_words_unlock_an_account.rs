use super::*;

#[test]
fn another_device_or_the_words_unlock_an_account() {
    paintings_of("another_device_or_the_words_unlock_an_account", || {
        view! {
            <UnlockPage
                who={said("ada@files.example")}
                code={create_memo(|| Some("K7QM-4RTX".to_owned()))}
                pending={create_memo(|| false)}
                error={none()}
                on_switch={|| {}}
                on_show_code={|| {}}
                on_hide_code={|| {}}
                on_unlock={|_: String| {}}
            />
        }
    });
}
