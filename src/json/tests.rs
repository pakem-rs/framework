use serde::{Serialize, Serializer};

use super::{PakemJsonExt, to_script_json_or, to_string_or};

#[derive(Serialize)]
struct SampleDto<'a> {
    id: i64,
    nama: &'a str,
}

struct AlwaysFail;

impl Serialize for AlwaysFail {
    fn serialize<S: Serializer>(&self, _serializer: S) -> Result<S::Ok, S::Error> {
        Err(serde::ser::Error::custom("gagal uji"))
    }
}

#[test]
fn fluent_json_helpers_serialize_normal_payloads() {
    let dto = SampleDto {
        id: 7,
        nama: "Resep — Pekalongan",
    };

    assert_eq!(
        dto.to_json().unwrap(),
        r#"{"id":7,"nama":"Resep — Pekalongan"}"#
    );
    assert_eq!(
        dto.to_json_or("{}"),
        r#"{"id":7,"nama":"Resep — Pekalongan"}"#
    );
    assert_eq!(
        dto.to_script_json_or("{}"),
        r#"{"id":7,"nama":"Resep — Pekalongan"}"#
    );
}

#[test]
fn script_json_escapes_html_and_line_separators() {
    let xss = "<script>alert(1)&x</script>";
    assert_eq!(
        to_script_json_or(xss, "\"\""),
        r#""\u003cscript\u003ealert(1)\u0026x\u003c/script\u003e""#
    );

    let line_sep = "a\u{2028}b\u{2029}c";
    assert_eq!(
        to_script_json_or(line_sep, "\"\""),
        r#""a\u2028b\u2029c""#
    );
}

#[test]
fn fallback_returned_on_serialize_error() {
    assert_eq!(to_string_or(&AlwaysFail, "{}"), "{}");
    assert_eq!(AlwaysFail.to_json_or("[]"), "[]");
    assert_eq!(AlwaysFail.to_script_json_or("null"), "null");
    assert!(AlwaysFail.to_json().is_err());
}
