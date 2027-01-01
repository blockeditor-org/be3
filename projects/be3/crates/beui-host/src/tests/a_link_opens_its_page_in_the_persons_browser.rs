use super::*;
use crate::native::testing::{Showing, Stepped};
use be_lib_window_system::links::{LinkOpen, Unopened};
use be_lib_window_system::window::WindowSize;

const PAGE: &str = "https://be3.example/";

#[test]
fn a_link_opens_its_page_in_the_persons_browser() {
    let _root = RootScope::new();
    let clicks = create_signal(0);
    let href = |url: &str| Some(url.to_owned());
    let document = build_node(move || {
        view! {
            <List spacing=0.0>
                <Link
                    @test_id={"page"}
                    label="A page"
                    href={href(PAGE)}
                    on_click={move || clicks.update(|clicks| *clicks += 1)}
                />
                <Link @test_id={"none"} label="Unavailable" href={href(PAGE)} disabled=true />
                <Link @test_id={"program"} label="A program" href={href("intent://example")} />
            </List>
        }
    });
    let window = WindowSize {
        size: VIEWPORT,
        scale: 1.0,
    };
    let mut program = Stepped::new(context(), Showing(document), window, None);
    program.frame(Vec::new());
    let opened = |program: &mut Stepped<Showing>| {
        std::mem::take(&mut program.simulation().expect("a simulated window").opened)
    };
    program.click("page");
    assert_eq!(opened(&mut program), [PAGE]);
    assert_eq!(clicks.get_untracked(), 1, "its press is heard too");
    program.drive(&["key", "Enter"]);
    assert_eq!(opened(&mut program), [PAGE]);
    program.click("program");
    assert_eq!(
        opened(&mut program),
        [""; 0],
        "only a page of the web opens, whatever the link's text came from"
    );

    // A program hears that the browser blocked the tab, to offer it again.
    let answered: Rc<RefCell<Vec<Result<(), Unopened>>>> = Rc::default();
    let ask = |program: &mut Stepped<Showing>, unopened: Option<Unopened>| {
        program.simulation().expect("a simulated window").unopened = unopened;
        let answered = Rc::clone(&answered);
        let link = LinkOpen::new(PAGE, move |opened| answered.borrow_mut().push(opened));
        program.context().requests().open_link(link);
        program.frame(Vec::new());
    };
    ask(&mut program, Some(Unopened::Blocked));
    ask(&mut program, None);
    assert_eq!(*answered.borrow(), [Err(Unopened::Blocked), Ok(())]);
}
