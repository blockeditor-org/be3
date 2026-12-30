use super::*;

#[test]
fn branches_and_commits_are_found_and_open_to_their_commits() {
    let mut phone = Phone::start(PHONE, |network, _| {
        network.answer(OPEN, 200, some_pull_requests());
        let refs = [
            "001e# service=git-upload-pack\n0000",
            "0155aaaa HEAD\0multi_ack thin-pack symref=HEAD:refs/heads/main\n",
            "003daaaa refs/heads/ada/sheet\n",
            "003daaaa refs/heads/main\n",
            "003daaaa refs/heads/sheet-speed\n",
            "003daaaa refs/pull/7/head\n0000",
        ];
        let url = "https://github.com/blockeditor-org/be3.git/info/refs?service=git-upload-pack";
        network.answer(url, 200, refs.concat());
        for reference in ["ada/sheet", "0123456"] {
            let url = format!("{API}/commits?sha={reference}&per_page=50");
            network.answer(&url, 200, some_commits());
        }
    });
    assert!(phone.test.shown("launcher.branch.main"));
    phone.model.search("sheet".to_owned());
    phone.until(|model| matches!(model.branches.get(), Some(Loaded::Ready(_))));
    assert!(phone.test.shown("launcher.branch.sheet-speed"));
    assert!(!phone.test.shown("launcher.branch.main"));
    assert!(phone.test.shown("launcher.pull_request.412"));
    phone.test.snapshot("branches_and_pull_requests_are_found");

    phone.press("launcher.branch.ada/sheet");
    phone.until(|model| matches!(model.commits("ada/sheet").get(), Loaded::Ready(_)));
    assert!(phone.test.shown("launcher.commit.fedcba9"));
    phone.test.snapshot("the_commits_of_a_branch");

    phone.press("launcher.back");
    phone.model.search("0123456".to_owned());
    phone.test.settle();
    phone.press("launcher.branch.0123456");
    phone.until(|model| matches!(model.commits("0123456").get(), Loaded::Ready(_)));
    assert!(phone.test.shown("launcher.commit.0123456"));
}
