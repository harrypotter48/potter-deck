use potterdeck::links::{is_openable, url_at};

fn at(text: &str, needle: &str) -> Option<String> {
    let chars: Vec<char> = text.chars().collect();
    let column = text.find(needle).map(|byte| text[..byte].chars().count()).unwrap();
    url_at(&chars, column)
}

#[test]
fn finds_a_url_anywhere_inside_it() {
    // 011 RF-1
    let line = "ver https://example.com/x?y=1 ahora";
    assert_eq!(at(line, "https").as_deref(), Some("https://example.com/x?y=1"));
    assert_eq!(at(line, "example").as_deref(), Some("https://example.com/x?y=1"));
    assert_eq!(at(line, "y=1").as_deref(), Some("https://example.com/x?y=1"));
}

#[test]
fn text_around_the_url_is_not_a_link() {
    // 011 RF-5
    let line = "ver https://example.com/x ahora";
    assert_eq!(at(line, "ver"), None);
    assert_eq!(at(line, "ahora"), None);
    assert_eq!(at("solo texto http:// nada", "http"), None, "sin nada tras el esquema");
    assert_eq!(at("https://example.com.", "com."), Some("https://example.com".to_owned()));
    let chars: Vec<char> = "https://example.com.".chars().collect();
    assert_eq!(url_at(&chars, chars.len() - 1), None, "el punto final no es del enlace");
}

#[test]
fn trailing_punctuation_and_unbalanced_closers_are_cut() {
    // 011 RF-3
    assert_eq!(at("ve a https://example.com/x?y=1.", "example").as_deref(), Some("https://example.com/x?y=1"));
    assert_eq!(at("(https://example.com/a_(b))", "example").as_deref(), Some("https://example.com/a_(b)"));
    assert_eq!(at("[https://example.com/a]", "example").as_deref(), Some("https://example.com/a"));
    assert_eq!(at("url: https://example.com/a, y más", "example").as_deref(), Some("https://example.com/a"));
    assert_eq!(at("<https://example.com/a>", "example").as_deref(), Some("https://example.com/a"));
}

#[test]
fn only_web_and_mail_schemes_open() {
    // 011 INV-1
    assert!(is_openable("https://example.com"));
    assert!(is_openable("HTTP://example.com"));
    assert!(is_openable("mailto:a@b.c"));
    assert!(!is_openable("file:///etc/passwd"));
    assert!(!is_openable("javascript:alert(1)"));
    assert!(!is_openable("https://"));
}
