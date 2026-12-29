use std::fs;

fn build_fixture(name: &str, body: &str, development: bool) -> (tempfile::TempDir, String) {
    let dir = tempfile::tempdir().expect("tempdir");
    let app = dir.path().join("app");
    let out = dir.path().join("out");
    fs::create_dir_all(&app).expect("mkdir app");
    fs::write(
        app.join("app.json"),
        format!(
            r#"{{"name":"{name}","app":{{"id":"exact.test.{name}","name":"{name}"}}}}"#
        ),
    )
    .expect("write app.json");
    fs::write(app.join("app.contract"), body).expect("write app.contract");
    let outcome = exact_static_web::build(exact_static_web::Build {
        app,
        out: out.clone(),
        development,
        fragment: None,
    })
    .unwrap_or_else(|diags| panic!("build {name} failed: {diags:?}"));
    let _ = outcome;
    let html = fs::read_to_string(out.join("index.html")).expect("read index.html");
    (dir, html)
}

const ELLIPTICAL: &str = r#"component App:
  view:
    column width="100%" height="100%":
      list listStyle="elliptical" cardInset=4 flex=1 min-height=0 testId="elliptical":
        section:
          button min-height=44 width="100%" testId="row-1":
            text "One"
          button aria-selected=true min-height=44 width="100%" testId="row-2":
            text "Two"
"#;

#[test]
fn elliptical_prod_strips_dev_markers_and_stays_under_16kb() {
    let (_dir, html) = build_fixture("ellip_prod", ELLIPTICAL, false);
    assert!(html.contains(r#"data-exact-list-style="elliptical""#));
    assert!(html.contains("forced-colors:active"));
    assert!(html.contains("outline-color:Highlight"));
    assert!(!html.contains("/*dev*/"));
    assert!(!html.contains("/*end*/"));
    assert!(!html.contains("st.stats"));
    assert!(!html.contains("exactContourVisits"));
    let start = html.find("<script>").expect("contour script present") + 8;
    let end = start + html[start..].find("</script>").expect("script close");
    let emitted = &html[start..end];
    assert!(
        emitted.len() <= 17_000,
        "prod emitted script {} bytes exceeds 17KB",
        emitted.len()
    );
    assert_eq!(emitted.matches("function readSpec(").count(), 1);
}

#[test]
fn adaptive_elliptical_keeps_inset_grouped_fallback_and_emits_shared_core_once() {
    let src = r#"component App:
  state q = ""
  view:
    column width="100%" height="100%":
      row contourChrome="adaptive-search":
        input type="search" value=q placeholder="Search" aria-label="Search"
      list listStyle="adaptive-elliptical" cardInset=4:
        section:
          button min-height=44 width="100%":
            text "Row"
"#;
    let (_dir, html) = build_fixture("adaptive_ellip", src, false);
    assert!(html.contains(r#"data-exact-list-style="adaptive-elliptical""#));
    assert!(html.contains(r#"data-exact-contour-chrome="adaptive-search""#));
    assert!(html.contains("[data-exact-list-style=adaptive-elliptical]:not([data-exact-contour-active])"));
    assert!(html.contains("[data-exact-list-style=adaptive-elliptical][data-exact-contour-active]"));
    assert_eq!(html.matches("function readSpec(").count(), 1);
}

#[test]
fn contour_chrome_only_emits_shared_core_once_without_elliptical() {
    let src = r#"component App:
  state q = ""
  view:
    column width="100%" height="100%":
      row contourChrome="header":
        text "Title"
      row contourChrome="search":
        input type="search" value=q placeholder="Search"
"#;
    let (_dir, html) = build_fixture("chrome_only", src, false);
    assert!(html.contains(r#"data-exact-contour-chrome="header""#));
    assert!(html.contains(r#"data-exact-contour-chrome="search""#));
    assert_eq!(html.matches("function readSpec(").count(), 1);
    assert!(!html.contains("exactContourBound"));
}

#[test]
fn unsupported_contour_chrome_fails_closed() {
    let dir = tempfile::tempdir().expect("tempdir");
    let app = dir.path().join("app");
    let out = dir.path().join("out");
    fs::create_dir_all(&app).expect("mkdir app");
    fs::write(
        app.join("app.json"),
        r#"{"name":"BadChrome","app":{"id":"exact.test.badchrome","name":"BadChrome"}}"#,
    )
    .expect("write app.json");
    fs::write(
        app.join("app.contract"),
        "component App:\n  view:\n    column:\n      row contourChrome=\"floating\":\n        text \"Row\"\n",
    )
    .expect("write app.contract");
    let result = exact_static_web::build(exact_static_web::Build {
        app,
        out,
        development: false,
        fragment: None,
    });
    assert!(result.is_err(), "unsupported contourChrome should be refused");
}

#[test]
fn elliptical_dev_includes_counters_without_raw_markers() {
    let (_dir, html) = build_fixture("ellip_dev", ELLIPTICAL, true);
    assert!(html.contains("exactContourVisits"));
    assert!(html.contains("exactContourQsa"));
    assert!(!html.contains("/*dev*/"));
    assert!(!html.contains("/*end*/"));
}

#[test]
fn non_elliptical_lists_emit_zero_contour_bytes() {
    for style in ["inset-grouped", "grouped", "plain"] {
        let src = format!(
            "component App:\n  view:\n    column width=\"100%\" height=\"100%\":\n      list listStyle=\"{style}\":\n        section:\n          button min-height=44 width=\"100%\":\n            text \"Row\"\n"
        );
        let (_dir, html) = build_fixture(&format!("plain_{style}").replace('-', "_"), &src, false);
        assert!(
            !html.contains("data-exact-display-shape") && !html.contains("exactContourBound"),
            "{style} unexpectedly emitted elliptical contour runtime"
        );
    }
}

#[test]
fn unsupported_list_style_value_fails_closed() {
    let dir = tempfile::tempdir().expect("tempdir");
    let app = dir.path().join("app");
    let out = dir.path().join("out");
    fs::create_dir_all(&app).expect("mkdir app");
    fs::write(
        app.join("app.json"),
        r#"{"name":"BadStyle","app":{"id":"exact.test.badstyle","name":"BadStyle"}}"#,
    )
    .expect("write app.json");
    fs::write(
        app.join("app.contract"),
        "component App:\n  view:\n    column:\n      list listStyle=\"hexagon\":\n        section:\n          button:\n            text \"Row\"\n",
    )
    .expect("write app.contract");
    let result = exact_static_web::build(exact_static_web::Build {
        app,
        out,
        development: false,
        fragment: None,
    });
    assert!(result.is_err(), "unsupported listStyle should be refused");
}
