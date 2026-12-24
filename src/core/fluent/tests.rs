use super::*;
use serde_json::json;

#[test]
fn fluent_nested_dot_path_and_defaults() {
    let data = PakemData::new(json!({
        "pasien": { "nama": "Budi", "umur": 32, "aktif": true, "berat": 68.5 },
        "items": [
            { "kode": "OBT-01", "qty": 2 },
            { "kode": "OBT-02", "qty": 5 }
        ]
    }));

    assert_eq!(data.str("pasien.nama"), Some("Budi"));
    assert_eq!(data.str_or("pasien.alamat", "-"), "-");
    assert_eq!(data.i64("pasien.umur"), Some(32));
    assert_eq!(data.i64_or("pasien.missing", 99), 99);
    assert_eq!(data.f64("pasien.berat"), Some(68.5));
    assert_eq!(data.f64_or("pasien.tinggi", 170.0), 170.0);
    assert!(data.bool("pasien.aktif"));
    assert!(!data.bool("pasien.missing"));
    assert_eq!(data.str("items.1.kode"), Some("OBT-02"));
    assert_eq!(data.i64("items.0.qty"), Some(2));
    assert_eq!(data.get("items.99.kode"), None);
}

#[test]
fn fluent_json_merge_overrides_matching_keys() {
    let mut base = JsonMap::new();
    base.insert("a".to_string(), json!(1));
    base.insert("b".to_string(), json!("old"));

    let mut overlay = JsonMap::new();
    overlay.insert("b".to_string(), json!("new"));
    overlay.insert("c".to_string(), json!(true));

    let merged = json_merge(base, overlay);
    assert_eq!(merged.get("a"), Some(&json!(1)));
    assert_eq!(merged.get("b"), Some(&json!("new")));
    assert_eq!(merged.get("c"), Some(&json!(true)));
}

#[test]
fn fluent_array_pluck_chunk_and_zero_copy_slices() {
    let data = PakemData::new(json!({
        "obat": [
            { "kode_obat": "A" },
            { "kode_obat": "B" },
            { "kode_obat": "C" },
            { "kode_obat": "D" },
            { "kode_obat": "E" }
        ]
    }));

    assert_eq!(data.raw_array("obat").len(), 5);
    assert_eq!(data.pluck("obat", "kode_obat"), vec!["A", "B", "C", "D", "E"]);
    assert_eq!(data.array("obat").len(), 5);

    let zero_chunks: Vec<&[Value]> = data.raw_chunks("obat", 2).collect();
    assert_eq!(zero_chunks.len(), 3);
    assert_eq!(zero_chunks[2].len(), 1);

    assert!(data.chunk("obat", 0).is_empty());
    let owned_chunks = data.chunk("obat", 2);
    assert_eq!(owned_chunks.len(), 3);
    assert_eq!(owned_chunks[1][0].str("kode_obat"), Some("C"));
}
