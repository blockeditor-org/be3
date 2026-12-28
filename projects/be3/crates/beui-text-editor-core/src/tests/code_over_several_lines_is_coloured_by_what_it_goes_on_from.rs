use super::*;

fn coloured(language: TextLanguage, text: &str) -> String {
    let mut tester = EditorTester::with_language(text.as_bytes(), language);
    rendered_highlight(&mut tester, 0)
}

#[test]
fn code_over_several_lines_is_coloured_by_what_it_goes_on_from() {
    let rust = |text: &str| coloured(TextLanguage::Rust, text);
    let toml = |text: &str| coloured(TextLanguage::Toml, text);
    let zig = |text: &str| coloured(TextLanguage::Zig, text);

    // A quote with fewer hashes doesn't end a raw string.
    assert_eq!(
        rust("r##\"a\n\"# b\n\"##;\nlet"),
        "<keyword_storage>r<punctuation>##\"<literal_string>a\n\"# b\n<punctuation>\"##;\n<keyword_storage>let"
    );
    // Comments in a comment, the lines ending as on Windows.
    assert_eq!(
        rust("/* a\r\n/* b */ c\r\n*/ let d;\r\n"),
        "<punctuation>/* <comment>a\r\n<punctuation>/* <comment>b <punctuation>*/ <comment>c\r\n<punctuation>*/ <keyword_storage>let <variable>d<punctuation>;\r\n"
    );
    assert_eq!(
        rust("\"a\\\n  b\";\n\"c\nd\" let"),
        "<punctuation>\"<literal_string>a<punctuation>\\\n  <literal_string>b<punctuation>\";\n\"<literal_string>c\nd<punctuation>\" <keyword_storage>let"
    );
    // Escapes still being typed leave the string its end.
    assert_eq!(
        rust("\"\\x\"; \"\\x4\"; \"\\u{41\"; '\\x';\nlet"),
        "<punctuation>\"\\<keyword_storage>x<punctuation>\"; \"\\<keyword_storage>x<literal>4<punctuation>\"; \"\\<keyword_storage>u<punctuation>{<literal>41<punctuation>\"; '\\<keyword_storage>x<punctuation>';\n<keyword_storage>let"
    );
    assert_eq!(
        rust("//// a\n/*** b */ /**/ /*! c */"),
        "<punctuation>//<comment>// a\n<punctuation>/*<comment>** b <punctuation>*/ /**/ <keyword>/*! <markdown_plain_text>c <keyword>*/"
    );
    assert_eq!(
        rust("fn r#type(x: fn(u32)) { r#do(r#in) }"),
        "<keyword_storage>fn <variable_function>r#type<punctuation>(<variable>x<punctuation_important>: <keyword_storage>fn<punctuation>(<keyword_primitive_type>u32<punctuation>)) { <variable_function>r#do<punctuation>(<variable>r#in<punctuation>) }"
    );

    assert_eq!(
        toml("a = \"\"\"b\n[c]\n\"d\"\"\"\"\n[e]\n"),
        "<variable>a <punctuation_important>= <punctuation>\"\"\"<literal_string>b\n[c]\n\"d\"<punctuation>\"\"\"\n[<keyword_storage>e<punctuation>]\n"
    );
    assert_eq!(
        toml("a = '''b\n\\\n'''\nc = 1"),
        "<variable>a <punctuation_important>= <punctuation>'''<literal_string>b\n\\\n<punctuation>'''\n<variable>c <punctuation_important>= <literal>1"
    );
    assert_eq!(
        toml("a = [\n  [1, 2],\n]\n[b]\n"),
        "<variable>a <punctuation_important>= <punctuation>[\n  [<literal>1<punctuation>, <literal>2<punctuation>],\n]\n[<keyword_storage>b<punctuation>]\n"
    );

    // An array still being typed doesn't take what follows it.
    assert_eq!(
        toml("a = [1,\n[b.c]\n"),
        "<variable>a <punctuation_important>= <punctuation>[<literal>1<punctuation>,\n[<keyword_storage>b<punctuation>.<keyword_storage>c<punctuation>]\n"
    );
    assert_eq!(
        toml("a = [[1,\nb = 2\n[c]\n"),
        "<variable>a <punctuation_important>= <punctuation>[[<literal>1<punctuation>,\n<variable>b <punctuation_important>= <literal>2\n<punctuation>[<keyword_storage>c<punctuation>]\n"
    );
    // Nor does an inline table, and a quoted name begins what follows as a bare one does.
    assert_eq!(
        toml("a = { b = [\n  c = 1\n[d]\ne = 1\n"),
        "<variable>a <punctuation_important>= <punctuation>{ <variable>b <punctuation_important>= <punctuation>[\n  <variable>c <punctuation_important>= <literal>1\n<punctuation>[<keyword_storage>d<punctuation>]\n<variable>e <punctuation_important>= <literal>1\n"
    );
    assert_eq!(
        toml("a = [1,\n\"b\" = 2\n[c]\n"),
        "<variable>a <punctuation_important>= <punctuation>[<literal>1<punctuation>,\n<variable>\"b\" <punctuation_important>= <literal>2\n<punctuation>[<keyword_storage>c<punctuation>]\n"
    );
    assert_eq!(
        toml("a = [1,\n[\"b\".c]\nd = 1\n"),
        "<variable>a <punctuation_important>= <punctuation>[<literal>1<punctuation>,\n[<keyword_storage>\"b\"<punctuation>.<keyword_storage>c<punctuation>]\n<variable>d <punctuation_important>= <literal>1\n"
    );
    assert_eq!(
        toml("a = [\n  [\"b\", 1],\n]\n"),
        "<variable>a <punctuation_important>= <punctuation>[\n  [\"<literal_string>b<punctuation>\", <literal>1<punctuation>],\n]\n"
    );
    assert_eq!(
        toml("a = [{\n  b = 1 },\n  [true],\n  [2]\n]\n"),
        "<variable>a <punctuation_important>= <punctuation>[{\n  <variable>b <punctuation_important>= <literal>1 <punctuation>},\n  [<literal>true<punctuation>],\n  [<literal>2<punctuation>]\n]\n"
    );
    assert_eq!(
        zig("const a =\n    \\\\b \"c\n;\nconst d = '\"';\nvar"),
        "<keyword_storage>const <variable_constant>a <keyword>=\n    <punctuation>\\\\<literal_string>b \"c\n<punctuation>;\n<keyword_storage>const <variable_constant>d <keyword>= <punctuation>'<literal_string>\"<punctuation>';\n<keyword_storage>var"
    );
}
