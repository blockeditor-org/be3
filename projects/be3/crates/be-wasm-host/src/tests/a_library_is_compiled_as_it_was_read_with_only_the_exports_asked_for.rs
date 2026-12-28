use super::*;

/// A library is tens of megabytes, nearly all of it code: a start that copies, hashes or walks it
/// for the exports it keeps does so on the thread the root waits for.
#[test]
fn a_library_is_compiled_as_it_was_read_with_only_the_exports_asked_for() {
    let functions: String = (0..200)
        .map(|index| format!("(func (export \"f{index}\") (result i32) (i32.const {index}))"))
        .collect();
    let bytes = wat::parse_str(format!("(module {functions} (memory (export \"m\") 1))")).unwrap();
    let sections = engine::sections(&bytes).map(Result::unwrap);
    // The header, and types, functions, memories, exports and code.
    assert_eq!(sections.count(), 6, "no function is walked");

    let shape = || Arc::new(engine::Shape::read(&bytes).unwrap());
    let library = |kept: &'static str| {
        engine::Source::library(bytes.clone(), shape(), "it".into(), move |name| {
            name == kept
        })
    };
    let source = library("f7").unwrap();
    let made = source.parts().concat();
    wasmparser::validate(&made).unwrap();
    let exported: Vec<String> = engine::sections(&made)
        .filter_map(|section| match section.unwrap().1 {
            wasmparser::Payload::ExportSection(exports) => Some(exports),
            _ => None,
        })
        .flatten()
        .map(|export| export.unwrap().name.to_owned())
        .collect();
    assert_eq!(exported, ["f7", "m"]);
    let [before, new, after] = source.parts();
    assert!(new.len() < 20 && bytes.starts_with(before) && bytes.ends_with(after));
    assert!(source.is(&made) && !source.is(&bytes));
    assert!(!library("f8").unwrap().is(&made));

    let cut = &bytes[..bytes.len() - 3];
    let read = engine::Source::whole(cut).err().expect("it is refused");
    assert!(read.contains("the module"), "{read}");
}
