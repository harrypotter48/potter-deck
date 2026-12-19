//! Spec 017 RF-4, INV-2: el JSON de la Varita acepta lo justo y nunca falla de mala manera.
use potterdeck::wand::json::{Json, MAX_DEPTH, parse};

#[test]
fn reads_and_writes_the_shapes_the_protocol_uses() {
    let value = parse(r#" {"v":1,"id":"a\"b","args":{"n":[1,2.5,-3e2],"ok":true,"no":null}} "#).unwrap();
    assert_eq!(value.get("v").and_then(Json::whole), Some(1));
    assert_eq!(value.get("id").and_then(Json::text), Some("a\"b"));
    let again = parse(&value.write()).unwrap();
    assert_eq!(again, value);
}

#[test]
fn escapes_round_trip_including_unicode_and_surrogate_pairs() {
    let value = parse(r#""caf\u00e9 \ud83d\ude00 \n\t\\""#).unwrap();
    assert_eq!(value.text(), Some("café 😀 \n\t\\"));
    assert_eq!(parse(&value.write()).unwrap(), value);
    assert_eq!(Json::from_text("\u{1}x").write(), "\"\\u0001x\"");
}

#[test]
fn whole_numbers_print_without_a_fraction() {
    assert_eq!(Json::from_count(7.0).write(), "7");
    assert_eq!(Json::Number(1.5).write(), "1.5");
    assert_eq!(Json::Number(f64::NAN).write(), "null");
}

#[test]
fn malformed_input_is_an_error_not_a_panic() {
    for bad in [
        "", "{", "}", "[", "{\"a\"}", "{\"a\":}", "{\"a\":1,}", "[1,]", "tru", "nul", "01x", "-", "1.", "1e", "\"abc",
        "\"\\x\"", "\"\\u12\"", "\"\\ud800\"", "\"\\ud800\\u0041\"", "\"a\nb\"", "{\"a\":1,\"a\":2}", "1 2", "{} {}", "\u{0}",
    ] {
        assert!(parse(bad).is_err(), "debía rechazar {bad:?}");
    }
}

#[test]
fn deep_nesting_is_rejected_without_exhausting_the_stack() {
    let ok = format!("{}1{}", "[".repeat(MAX_DEPTH), "]".repeat(MAX_DEPTH));
    assert!(parse(&ok).is_ok());
    let deep = format!("{}1{}", "[".repeat(MAX_DEPTH + 1), "]".repeat(MAX_DEPTH + 1));
    assert!(parse(&deep).unwrap_err().contains("anidación"));
    let huge = "[".repeat(1_000_000);
    assert!(parse(&huge).is_err());
}

#[test]
fn whole_rejects_fractions_negatives_and_huge_numbers() {
    assert_eq!(Json::Number(3.0).whole(), Some(3));
    assert_eq!(Json::Number(3.5).whole(), None);
    assert_eq!(Json::Number(-1.0).whole(), None);
    assert_eq!(Json::Number(1e300).whole(), None);
}
