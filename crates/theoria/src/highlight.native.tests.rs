//! Unit tests for the Rust syntax highlighter.

use super::{Token, TokenKind, to_html, tokenize};

fn highlighted(source: &str) -> Vec<(TokenKind, &str)> {
    let tokens = tokenize(source);
    let reconstructed: String = tokens.iter().map(|t| t.text).collect();
    assert_eq!(reconstructed, source, "tokenize must be lossless");
    tokens
        .into_iter()
        .filter(|t| t.kind != TokenKind::Plain)
        .map(|t| (t.kind, t.text))
        .collect()
}

#[test]
fn empty_source_produces_no_tokens() {
    assert_eq!(tokenize(""), Vec::<Token<'_>>::new());
    assert_eq!(to_html(""), "");
}

#[test]
fn rust_keywords_are_tagged_and_plain_identifiers_are_not() {
    assert_eq!(
        highlighted("pub fn demo(mut x: bool) -> bool { let y = true; return y; }"),
        vec![
            (TokenKind::Keyword, "pub"),
            (TokenKind::Keyword, "fn"),
            (TokenKind::Keyword, "mut"),
            (TokenKind::Type, "bool"),
            (TokenKind::Type, "bool"),
            (TokenKind::Keyword, "let"),
            (TokenKind::Keyword, "true"),
            (TokenKind::Keyword, "return"),
        ]
    );
}

#[test]
fn pascal_case_identifiers_and_primitives_are_tagged_as_types() {
    assert_eq!(
        highlighted("let v: Option<Yard> = Some(MAX_WIDTH); fn g(a: f64, b: usize, c: &str) {}"),
        vec![
            (TokenKind::Keyword, "let"),
            (TokenKind::Type, "Option"),
            (TokenKind::Type, "Yard"),
            (TokenKind::Type, "Some"),
            (TokenKind::Keyword, "fn"),
            (TokenKind::Type, "f64"),
            (TokenKind::Type, "usize"),
            (TokenKind::Type, "str"),
        ]
    );
}

#[test]
fn macro_invocations_include_the_bang() {
    assert_eq!(
        highlighted("view! { <Yard label=format!(\"hi\") ok=(x!=y) /> }"),
        vec![
            (TokenKind::Macro, "view!"),
            (TokenKind::Type, "Yard"),
            (TokenKind::Macro, "format!"),
            (TokenKind::String, "\"hi\""),
        ]
    );
}

#[test]
fn line_and_nested_block_comments_are_tagged() {
    assert_eq!(
        highlighted("/* outer /* inner */ end */ let x = 1; // tail\nlet y = 2;"),
        vec![
            (TokenKind::Comment, "/* outer /* inner */ end */"),
            (TokenKind::Keyword, "let"),
            (TokenKind::Number, "1"),
            (TokenKind::Comment, "// tail"),
            (TokenKind::Keyword, "let"),
            (TokenKind::Number, "2"),
        ]
    );
}

#[test]
fn strings_handle_escapes_raw_hashes_and_prefixes() {
    let src = concat!(
        "let a = \"he\\\"llo\\\\\"; ",
        "let b = r##\"a\"#b\"##; ",
        "let c = b\"bytes\"; ",
        "let d = br\"raw\"; ",
        "let e = c\"cstr\"; ",
        "let f = cr\"craw\";"
    );
    assert_eq!(
        highlighted(src),
        vec![
            (TokenKind::Keyword, "let"),
            (TokenKind::String, "\"he\\\"llo\\\\\""),
            (TokenKind::Keyword, "let"),
            (TokenKind::String, "r##\"a\"#b\"##"),
            (TokenKind::Keyword, "let"),
            (TokenKind::String, "b\"bytes\""),
            (TokenKind::Keyword, "let"),
            (TokenKind::String, "br\"raw\""),
            (TokenKind::Keyword, "let"),
            (TokenKind::String, "c\"cstr\""),
            (TokenKind::Keyword, "let"),
            (TokenKind::String, "cr\"craw\""),
        ]
    );
}

#[test]
fn char_literals_and_lifetimes_are_distinguished() {
    assert_eq!(
        highlighted(
            "fn f<'a, '_>(s: &'static str) -> (char, char, char, u8) { ('x', '\\n', '\\'', b'z') }"
        ),
        vec![
            (TokenKind::Keyword, "fn"),
            (TokenKind::Lifetime, "'a"),
            (TokenKind::Lifetime, "'_"),
            (TokenKind::Lifetime, "'static"),
            (TokenKind::Type, "str"),
            (TokenKind::Type, "char"),
            (TokenKind::Type, "char"),
            (TokenKind::Type, "char"),
            (TokenKind::Type, "u8"),
            (TokenKind::String, "'x'"),
            (TokenKind::String, "'\\n'"),
            (TokenKind::String, "'\\''"),
            (TokenKind::String, "b'z'"),
        ]
    );
}

#[test]
fn stray_apostrophes_and_empty_quotes_are_not_char_literals_or_lifetimes() {
    assert_eq!(highlighted("'' ; '! ; '\n' ; '\\a\n'"), vec![]);
}

#[test]
fn numbers_cover_integers_floats_radices_and_suffixes() {
    assert_eq!(
        highlighted(
            "let xs = (42, 70.0, 0xff_u16, 0x1e-1, 0X1e-1, 1_000, 1e-5, 2E+3, 0..10, 1e-x, 1a+2, x1);"
        ),
        vec![
            (TokenKind::Keyword, "let"),
            (TokenKind::Number, "42"),
            (TokenKind::Number, "70.0"),
            (TokenKind::Number, "0xff_u16"),
            (TokenKind::Number, "0x1e"),
            (TokenKind::Number, "1"),
            (TokenKind::Number, "0X1e"),
            (TokenKind::Number, "1"),
            (TokenKind::Number, "1_000"),
            (TokenKind::Number, "1e-5"),
            (TokenKind::Number, "2E+3"),
            (TokenKind::Number, "0"),
            (TokenKind::Number, "10"),
            (TokenKind::Number, "1e"),
            (TokenKind::Number, "1a"),
            (TokenKind::Number, "2"),
        ]
    );
}

#[test]
fn outer_and_inner_attributes_are_tagged() {
    let src = concat!(
        "#![allow(dead_code)]\n",
        "#[story(name = \"a\\\"b]c\", items = [1, 2])]\n",
        "#[doc = r#\"say \"hi]\"\"#]\n",
        "#[sep = ']', quote = '\"']\n",
        "fn demo() {}"
    );
    assert_eq!(
        highlighted(src),
        vec![
            (TokenKind::Attribute, "#![allow(dead_code)]"),
            (
                TokenKind::Attribute,
                "#[story(name = \"a\\\"b]c\", items = [1, 2])]"
            ),
            (TokenKind::Attribute, "#[doc = r#\"say \"hi]\"\"#]"),
            (TokenKind::Attribute, "#[sep = ']', quote = '\"']"),
            (TokenKind::Keyword, "fn"),
        ]
    );
}

#[test]
fn to_html_escapes_html_special_characters_inside_and_outside_spans() {
    assert_eq!(
        to_html("view! { <Yard a=\"x & y\" /> }"),
        "<span class=\"theoria-hl-macro\">view!</span> { &lt;<span class=\"theoria-hl-type\">Yard</span> a=<span class=\"theoria-hl-str\">\"x &amp; y\"</span> /&gt; }"
    );
}

#[test]
fn unterminated_delimiters_consume_to_eof_without_spinning() {
    for src in [
        "\"unterminated",
        "r#\"unterminated",
        "/* unclosed",
        "#[unclosed",
    ] {
        let tokens = tokenize(src);
        let reconstructed: String = tokens.iter().map(|t| t.text).collect();
        assert_eq!(reconstructed, src, "lossless for {src:?}");
        assert_eq!(tokens.len(), 1, "single token for {src:?}");
        assert_ne!(tokens[0].kind, TokenKind::Plain, "tagged for {src:?}");
    }
}
