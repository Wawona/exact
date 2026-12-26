use super::*;

#[test]
fn seeded_resource_inventory_refuses_replaced_files_and_unrelated_providers() {
    use verify::Entry;
    let record = |table: &'static [u8], value: Option<&'static [u8]>| {
        let mut receipt = Receipt::default();
        for (name, data) in [
            ("resources.arsc", Some(table)),
            ("res/layout/card.xml", value),
        ] {
            if let Some(data) = data {
                receipt
                    .record(&Entry {
                        name,
                        data,
                        uncompressed_len: data.len(),
                        method: 0,
                    })
                    .unwrap();
            }
        }
        receipt
    };
    let modules = b"local/card";
    let mut reference = record(b"table", Some(b"view"));
    reference.modules = digest(modules);
    let receipt = serde_json::to_vec(&reference).unwrap();
    let verify = |r: Receipt| r.verify(Some(&receipt), Some(modules));
    verify(record(b"table", Some(b"view"))).unwrap();
    assert!(verify(record(b"other", Some(b"view"))).is_err());
    assert!(verify(record(b"table", Some(b"edit"))).is_err());
    assert!(verify(record(b"table", None)).is_err());
    assert!(record(b"table", Some(b"view"))
        .verify(Some(&receipt), Some(b"other"))
        .is_err());
    assert!(record(b"table", Some(b"view")).verify(None, None).is_err());
}

#[test]
fn preview_reads_only_the_declared_entries() {
    let mut apk = crate::hybrid_fixture::build_zip(
        &[
            ("AndroidManifest.xml", b"manifest", 0),
            ("resources.arsc", b"table", 0),
            ("res/layout/card.xml", b"view", 0),
        ],
        false,
    );
    let counts = apk.len() - 14;
    apk[counts..counts + 4].copy_from_slice(&[2, 0, 2, 0]);
    let receipt = Receipt::preview(&apk, b"modules").unwrap();
    assert_eq!(receipt.files.len(), 1);
    assert!(receipt.files.contains_key("resources.arsc"));
}

#[test]
fn gradle_preview_requires_complete_unique_resource_directory() {
    let entries = [
        ("AndroidManifest.xml", &b"manifest"[..], 0),
        ("resources.arsc", &b"table"[..], 0),
        ("res/layout/card.xml", &b"view"[..], 0),
    ];
    let mut zip = crate::hybrid_fixture::build_zip(&entries, false);
    let receipt = Receipt::gradle_preview(&zip, b"modules").unwrap();
    assert_eq!(receipt.files.len(), 2);
    let bytes = serde_json::to_vec(&receipt).unwrap();
    Receipt::gradle_preview(&zip, b"modules").unwrap().verify(Some(&bytes), Some(b"modules")).unwrap();
    let counts = zip.len() - 14;
    zip[counts..counts+4].copy_from_slice(&[2,0,2,0]);
    assert!(Receipt::gradle_preview(&zip, b"modules").is_err());
    let duplicate = [entries[0], entries[1], entries[2], entries[2]];
    assert!(Receipt::gradle_preview(&crate::hybrid_fixture::build_zip(&duplicate,false), b"modules").is_err());
    let missing = [entries[0], entries[2]];
    assert!(Receipt::gradle_preview(&crate::hybrid_fixture::build_zip(&missing,false), b"modules").is_err());
}

#[test]
fn compiled_aapt_inline_drawable_is_narrow_and_bound() {
    let valid = [
        "res/drawable/$wear_m3c_check_animation__0.xml",
        "res/drawable/$wear_m3c_open_on_phone_animation__25.xml",
        "res/drawable-v24/$a__1.xml",
    ];
    for name in valid {
        let mut receipt = Receipt::default();
        receipt.record(&verify::Entry { name, data: b"xml", uncompressed_len: 3, method: 0 }).unwrap();
        assert!(receipt.files.contains_key(name));
    }
    for name in [
        "res/raw/$wear_m3c_check_animation__0.xml",
        "res/drawable/$../escape__0.xml",
        "res/drawable/$a__-1.xml",
        "res/drawable/$a__.xml",
        "res/drawable/$a__1.png",
        "res/drawable/$A__1.xml",
        "res/drawable/$$a__1.xml",
        "res/drawable/$a__1.xml/other",
        "res/drawable/$a__1.xml..",
    ] {
        assert!(Receipt::default().record(&verify::Entry { name, data: b"xml", uncompressed_len: 3, method: 0 }).is_err(), "{name}");
    }
}
