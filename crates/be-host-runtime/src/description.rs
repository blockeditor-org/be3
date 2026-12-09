use be_sdk_app_host::accessibility::DOCUMENT_SHIFT;


const _: () = assert!(
    DOCUMENT_SHIFT == beui::native::accessibility::DOCUMENT_SHIFT,
    "a graft's host ids are in beui's documents"
);
