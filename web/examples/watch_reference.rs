//! Publish the unchanged Exact demo Contracts using the actual supported web
//! renderer for matched CPU-reference comparison. No synthetic UI or skins.
use exact_static_web::{Build, build_unmeasured};
use std::{fs, path::PathBuf};

fn main() {
    let mut args = std::env::args_os().skip(1);
    let out = PathBuf::from(args.next().expect("output directory"));
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../apps");
    fs::create_dir_all(&out).unwrap();
    let mut rows = Vec::new();
    for name in args {
        let name = name.to_string_lossy();
        let destination = out.join(name.replace('/', "__"));
        let result = build_unmeasured(&Build {
            app: root.join(name.as_ref()),
            out: destination.clone(),
            development: false,
            fragment: None,
        });
        rows.push(serde_json::json!({"app":name,"web_build_exit":result.exit_code,"findings":result.findings,"output":destination.file_name().unwrap().to_string_lossy(),"index_exists":destination.join("index.html").is_file()}));
        println!("{}", rows.last().unwrap());
        fs::write(
            out.join("web-build-results.json"),
            serde_json::to_vec_pretty(&rows).unwrap(),
        )
        .unwrap();
    }
}
