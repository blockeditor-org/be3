use super::*;

/// A guest's stream reaches its host as the `Call` it names, and each item the host sends
/// reaches the guest in order, then its end.
#[test]
fn a_stream_carries_each_item_as_its_schema_bytes() {
    let pages: Shared<Option<Vec<u8>>> = Rc::default();
    let kept = Rc::clone(&pages);
    let (executor, mut host, mut outbound) = guest_running(move || {
        guest::spawn(async move {
            let mut stream = shelf::guest::pages("Dune".to_owned());
            loop {
                let page = stream.recv().await;
                let end = page.is_none();
                kept.borrow_mut().push(page);
                if end {
                    break;
                }
            }
        });
    });

    let heard = step(&executor, &mut host, &mut outbound);
    let [Call::Pages { title, stream }] = <[Call; 1]>::try_from(calls(&mut host, heard)).unwrap()
    else {
        panic!("the host was not asked for pages");
    };
    assert_eq!(title, "Dune");
    stream.send(&mut host, &vec![1, 2]).unwrap();
    stream.send(&mut host, &vec![3]).unwrap();
    stream.finish(&mut host);
    for _ in 0..3 {
        step(&executor, &mut host, &mut outbound);
    }
    assert_eq!(*pages.borrow(), vec![Some(vec![1, 2]), Some(vec![3]), None]);
}
