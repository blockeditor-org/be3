use super::*;

/// Under these seeds the workspace hears that it is to show the new chat once the files have drawn
/// it, and nothing else is left to do in that frame.
#[test]
fn on_e_paper_making_a_chat_is_drawn_once_whichever_app_hears_of_it_last() {
    for seed in [6, 13, 21] {
        on_e_paper_in_the_orders_of(seed..=seed, |host| {
            open_add_to_my_files(host);
            tap(host, "#picker.more");
            host.wait("#picker.search");
            host.type_text("Chat");
            host.settles_at_once("a chat made", |host| {
                tap(host, "ListBoxOption \"Chat\" selected #picker.item.")
            });
        });
    }
}
