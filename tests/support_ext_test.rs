use pakem::prelude::*;
use pakem::support::{OFFSET_UTC, OFFSET_WIB, OFFSET_WIT, OFFSET_WITA};

#[derive(PakemFields)]
struct ApSpjDetail {
    id: i64,
    kode_rekening: Option<String>,
    nama_barang: String,
    total_dpp: Option<f64>,
    status: String,
}

#[derive(Debug, PartialEq, Eq, Hash)]
struct CustomKey(&'static str);

struct CustomRow {
    tag: CustomKey,
    val: i64,
}

#[test]
fn prelude_exports_ext_date_option_a_and_option_b_pakem_fields() {
    // 1. Lapis 1 Non-Date & Numeric
    let opt: Option<String> = Some("  RSUD Kraton  ".into());
    assert_eq!(opt.or_dash(), "RSUD Kraton");
    assert_eq!("  Obat  \t BHP \n 2026  ".collapse_ws(), "Obat BHP 2026");
    assert_eq!("Halo dunia".limit_ellipsis(4, "..."), "Halo...");
    assert_eq!("Rp 1.500.000,-".only_digits(), "1500000");
    assert_eq!(Some(1234.5).round_i64(), 1235);
    assert_eq!(50.0_f64.div_or_zero(0.0), 0.0);

    // 2. Atomic Date & Time
    assert_eq!("29/12/2026".try_iso_date(), Some("2026-12-29".into()));
    assert_eq!("29-02-1900".try_iso_date(), None);
    let dt = PakemDateTime::from_unix_secs(-1, OFFSET_UTC).unwrap();
    assert_eq!(dt.to_offset(OFFSET_WIB).unwrap().date, PakemDate::new(1970, 1, 1).unwrap());
    assert_eq!(dt.to_offset(OFFSET_WITA).unwrap().hour, 7);
    assert_eq!(dt.to_offset(OFFSET_WIT).unwrap().hour, 8);

    // 3. Option B #[derive(PakemFields)]
    let details = vec![
        ApSpjDetail {
            id: 10,
            kode_rekening: Some("5.1.02".into()),
            nama_barang: "Amoxicillin".into(),
            total_dpp: Some(150_000.0),
            status: "1".into(),
        },
        ApSpjDetail {
            id: 10,
            kode_rekening: Some("5.1.02".into()),
            nama_barang: "Paracetamol".into(),
            total_dpp: Some(f64::NAN),
            status: "1".into(),
        },
        ApSpjDetail {
            id: 20,
            kode_rekening: None,
            nama_barang: "Kasa".into(),
            total_dpp: Some(50_000.0),
            status: "0".into(),
        },
    ];

    let active_names = details
        .where_eq(ApSpjDetailFields::status, "1")
        .distinct_by(ApSpjDetailFields::id)
        .pluck(ApSpjDetailFields::nama_barang);
    assert_eq!(active_names, vec!["Amoxicillin"]);
    assert_eq!(
        details
            .where_eq(ApSpjDetailFields::status, "1")
            .sum_of(ApSpjDetailFields::total_dpp),
        150_000.0
    );
    assert_eq!(
        details
            .where_eq(ApSpjDetailFields::status, "1")
            .key_by(ApSpjDetailFields::kode_rekening)
            .get(&Some("5.1.02"))
            .unwrap()
            .nama_barang,
        "Paracetamol"
    );

    // 4. Option A macros without internal __private imports + PakemKeyFallback
    let custom = vec![
        CustomRow { tag: CustomKey("A"), val: 10 },
        CustomRow { tag: CustomKey("A"), val: 20 },
    ];
    let grouped = group_by!(custom, tag);
    assert_eq!(grouped.get(&CustomKey("A")).unwrap().len(), 2);
    assert_eq!(sum_by!(custom, val), 30);
    assert_eq!(join_by!(details, ",", id), "10,10,20");
}
