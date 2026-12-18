use super::*;

/// A guest makes a resource, which its host takes with a handle, and calls a method of it,
/// which names that handle; the host's answer reaches the guest.
#[test]
fn a_resource_is_made_and_its_methods_name_it() {
    let read: Shared<Result<Option<String>, be_wasm_ops::OpError>> = Rc::default();
    let kept = Rc::clone(&read);
    let (executor, mut host, mut outbound) = guest_running(move || {
        guest::spawn(async move {
            let book = shelf::guest::Book::new("Dune".to_owned());
            let page = book.read(3).await;
            kept.borrow_mut().push(page);
            drop(book);
        });
    });

    let heard = step(&executor, &mut host, &mut outbound);
    let mut calls = calls(&mut host, heard).into_iter();
    let Some(Call::BookNew { resource, title }) = calls.next() else {
        panic!("the host was not asked to make a book");
    };
    assert_eq!(title, "Dune");
    let Some(Call::BookRead { this, at, reply }) = calls.next() else {
        panic!("the host was not asked to read the book");
    };
    assert_eq!((this, at), (resource, 3));
    reply.send(&mut host, &Some("It begins.".to_owned()));
    step(&executor, &mut host, &mut outbound);
    assert_eq!(*read.borrow(), vec![Ok(Some("It begins.".to_owned()))]);
}
