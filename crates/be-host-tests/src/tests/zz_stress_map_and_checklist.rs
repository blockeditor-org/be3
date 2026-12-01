#[test]
fn zz_stress_map_and_checklist() {
    let mut threads = Vec::new();
    for copy in 0..8 {
        threads.push(std::thread::spawn(move || {
            (copy, "map", std::panic::catch_unwind(|| super::a_drag_across_an_empty_map_pans_it::a_drag_across_an_empty_map_pans_it()))
        }));
        threads.push(std::thread::spawn(move || {
            (copy, "checklist", std::panic::catch_unwind(|| super::a_checklist_on_a_canvas_works_in_place_and_zooms_with_it::a_checklist_on_a_canvas_works_in_place_and_zooms_with_it()))
        }));
    }
    let mut failed = 0;
    for thread in threads {
        let (copy, name, result) = thread.join().unwrap();
        if let Err(error) = result {
            failed += 1;
            let text = error
                .downcast_ref::<String>()
                .cloned()
                .or_else(|| error.downcast_ref::<&str>().map(|s| s.to_string()))
                .unwrap_or_default();
            eprintln!("STRESS {name} {copy} FAILED:\n{}\n", &text[..text.len().min(200000)]);
        } else {
            eprintln!("STRESS {name} {copy} ok");
        }
    }
    assert_eq!(failed, 0);
}
