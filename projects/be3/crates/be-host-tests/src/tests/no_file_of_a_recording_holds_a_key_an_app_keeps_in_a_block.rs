use be_sim_host::Answer;

use super::{no_file_of_a_recording_holds_a_secret::holding, *};

const KEY: &str = "boat_test_0123456789abcdef";

/// The app is given its key with the block's content as it opens again, with no field for it in
/// between, and is recorded no further than that.
#[test]
fn no_file_of_a_recording_holds_a_key_an_app_keeps_in_a_block() {
    let mut host = HostTest::start(Options {
        reports: true,
        ..Options::default()
    });
    host.serve_web(|url| {
        let body = match url {
            url if url.ends_with("/me") => {
                r#"{"ok":true,"type":"user.info","user":{"id":"1","login":"sam@example.com",
                    "email":"sam@example.com","displayName":"Sam Sailor"}}"#
            }
            _ => {
                r#"{"ok":true,"type":"sandbox.list","sandboxes":[],
                    "pageInfo":{"nextCursor":null,"hasMore":false,"limit":200}}"#
            }
        };
        Answer::Body(body.as_bytes().to_vec())
    });
    add_to_my_files(&mut host, "boat.dev");
    host.click("#boat.sign-in.key");
    host.type_text(KEY);
    host.click("#boat.sign-in.connect");
    host.wait("#boat.list");
    host.restart();
    host.wait("#boat.list");
    host.wait("boat (a secret)");
    assert_eq!(holding(&host, KEY), Vec::<String>::new());
    host.close();
}
