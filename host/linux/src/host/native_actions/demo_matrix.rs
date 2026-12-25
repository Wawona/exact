//! Full checkout catalog smoke. Real Contract compilation and shared CPU
//! frames, not a native watch acceptance or visual quality score.
use super::*;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeSet,
    fs,
    io::BufWriter,
    path::{Path, PathBuf},
};

fn walk_contracts(dir: &Path, files: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            walk_contracts(&path, files);
        } else if path.extension().and_then(|s| s.to_str()) == Some("contract") {
            files.push(path);
        }
    }
}

fn clean_error(root: &Path, error: impl std::fmt::Debug) -> String {
    format!("{error:?}").replace(&root.display().to_string(), "<checkout>")
}

fn reference_png(frame: &Frame, path: &Path) -> Result<(String, bool), String> {
    let mut rgba = Vec::new();
    let baseline = frame.pixel(0, 0);
    let mut uniform = true;
    for y in 0..frame.height as i32 {
        for x in 0..frame.width as i32 {
            let p = frame.pixel(x, y).ok_or("pixel missing")?;
            uniform &= Some(p) == baseline;
            rgba.extend([(p >> 16) as u8, (p >> 8) as u8, p as u8, (p >> 24) as u8]);
        }
    }
    let file = fs::File::create(path).map_err(|e| e.to_string())?;
    let mut encoder = png::Encoder::new(BufWriter::new(file), frame.width, frame.height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
    writer.write_image_data(&rgba).map_err(|e| e.to_string())?;
    writer.finish().map_err(|e| e.to_string())?;
    let bytes = fs::read(path).map_err(|e| e.to_string())?;
    Ok((format!("{:x}", Sha256::digest(&bytes)), uniform))
}

fn inspect(root: &Path, path: &Path, out: &Path) -> Value {
    let relative = path.strip_prefix(root).unwrap().to_string_lossy();
    let name = path.file_name().unwrap().to_string_lossy();
    let entry = match name.as_ref() {
        "app.contract" => "app",
        "panel.contract" => "panel",
        "watch.contract" => "watch",
        "terminal.contract" => "terminal",
        "widget.contract" => "widget",
        "activities.contract" => "activities",
        _ if name.ends_with(".test.contract") => "test-source",
        _ => "auxiliary-source",
    };
    let mut row = json!({
        "contract": relative,
        "entry_kind": entry,
        "native_visual": "blocked_missing_native_toolkit_and_image",
        "native_screenshot": null,
        "native_interaction": "not_run",
        "native_support": "unverified"
    });
    if entry == "terminal" {
        match contract::compile_path_terminal(path) {
            Ok(_) => row["terminal_compile"] = json!("pass"),
            Err(e) => {
                row["terminal_compile"] = json!("failed");
                row["diagnostic"] = json!(clean_error(root, e));
            }
        }
        row["headless_watch"] = json!("not_run_terminal_specific");
        return row;
    }
    let plan = match contract::compile_path(path) {
        Ok(plan) => {
            row["compile"] = json!("pass");
            plan
        }
        Err(e) => {
            row["compile"] = json!("failed");
            row["diagnostic"] = json!(clean_error(root, e));
            return row;
        }
    };
    if !matches!(entry, "app" | "panel" | "watch") {
        row["headless_watch"] = json!("not_run_auxiliary_or_specialized_source");
        return row;
    }
    let mut host = match Host::boot_on_platform(plan, "/", (), (), (240, 240), "asteroidos") {
        Ok(host) => host,
        Err(e) => {
            row["headless_watch"] = json!("boot_failed");
            row["diagnostic"] = json!(clean_error(root, e));
            return row;
        }
    };
    let frame = match host.frame() {
        Ok(frame) => frame.clone(),
        Err(e) => {
            row["headless_watch"] = json!("frame_failed");
            row["diagnostic"] = json!(clean_error(root, e));
            return row;
        }
    };
    let model = host.project_native_actions();
    let unsupported: BTreeSet<_> = model
        .rows
        .iter()
        .filter_map(|r| match r.kind {
            NativeActionKind::Unsupported { kind } => Some(kind),
            _ => None,
        })
        .collect();
    row["headless_watch"] = json!("frame_presented_cpu_reference_only");
    row["route"] = json!(model.route);
    row["viewport"] = json!([frame.width, frame.height]);
    row["native_action_rows"] = json!(model.rows.len());
    row["unsupported_action_kinds"] = json!(unsupported);
    let filename = format!(
        "cpu-reference-{}.png",
        relative.replace('/', "__").replace(".contract", "")
    );
    match reference_png(&frame, &out.join(&filename)) {
        Ok((digest, uniform)) => {
            row["cpu_reference"] = json!({"file":filename,"sha256":digest,"scope":"headless_only_not_native","uniform_frame":uniform})
        }
        Err(e) => row["cpu_reference_error"] = json!(e),
    }
    row
}

#[test]
#[ignore = "explicit full Exact demo catalog: writes actual CPU reference captures to EXACT_WATCH_DEMO_OUTPUT"]
fn native_watch_demo_catalog() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    let output = PathBuf::from(
        std::env::var_os("EXACT_WATCH_DEMO_OUTPUT").expect("provide an explicit output directory"),
    );
    fs::create_dir_all(&output).unwrap();
    let mut contracts = Vec::new();
    walk_contracts(&root.join("apps"), &mut contracts);
    contracts.sort();
    let mut app_roots: Vec<_> = fs::read_dir(root.join("apps"))
        .unwrap()
        .flatten()
        .filter(|e| e.path().is_dir())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    app_roots.sort();
    let mut manifest = json!({
        "schema":1,
        "framework_base":"0be9b7aa70e4313a5b7e77402a4897b6b3cb431f",
        "catalog_scope":"every contract source beneath apps, including nested example fixtures and modules",
        "app_roots":app_roots,
        "expected_contracts":contracts.len(),
        "capture_scope":"real shared Exact CPU reference frames 240x240 only; no native QML, physical panel or interaction proof",
        "contract_rows":[],
        "complete":false
    });
    for path in &contracts {
        let row = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| inspect(&root,path,&output)))
            .unwrap_or_else(|_| json!({"contract":path.strip_prefix(&root).unwrap().to_string_lossy(),"headless_watch":"panic","native_visual":"blocked_missing_native_toolkit_and_image","native_support":"unverified"}));
        println!("{}", row);
        manifest["contract_rows"].as_array_mut().unwrap().push(row);
        fs::write(
            output.join("exact-demo-matrix.json"),
            serde_json::to_vec_pretty(&manifest).unwrap(),
        )
        .unwrap();
    }
    manifest["complete"] = json!(true);
    fs::write(
        output.join("exact-demo-matrix.json"),
        serde_json::to_vec_pretty(&manifest).unwrap(),
    )
    .unwrap();
    assert_eq!(
        manifest["contract_rows"].as_array().unwrap().len(),
        contracts.len()
    );
}
