use super::*;

#[test]
fn block_types_round_trip() {
    let catalog = Catalog {
        types: vec![BlockTypeDescriptor {
            block_type: Uuid::from_bytes([7; 16]),
            display_name: "Folder".into(),
            color: Some([65, 145, 210]),
            icon_codepoint: "\u{e0d7}".into(),
            children: ChildOperations {
                add: true,
                delete: true,
                replace: false,
                reorder: true,
            },
            press: Press::Zoom,
            plain_file: true,
            early: false,
        }],
        templates: vec![TemplateDescriptor {
            editor: Uuid::from_bytes([7; 16]),
            template: "main".into(),
            block_type: Uuid::from_bytes([7; 16]),
            name: "Folder".into(),
            icon_codepoint: "\u{e0d7}".into(),
            category: TemplateCategory::Regular,
            common: Some(1),
            file: Some(FileFilter::new("Folders", &["zip"], &["application/zip"])),
        }],
        editors: vec![EditorDescriptor {
            editor: Uuid::from_bytes([8; 16]),
            edits: Edits::Any,
            name: "Debug view".into(),
            icon_codepoint: "\u{e093}".into(),
            extensions: Vec::new(),
            exporters: Vec::new(),
        }],
    };
    assert_eq!(
        crate::ops::decode::<Catalog>(&crate::ops::encode(&catalog)),
        Some(catalog)
    );
}
