use exact_android_tool::{
    bind_gradle_optimized_reference, bind_gradle_resource_preview, verify_gradle_optimized_resource_dumps, build, build_game, export_gradle_sdk, generate_world_table, parse_verify_hybrid_args, preflight, stage_gradle_provider_sources, stage_hybrid,
    verify_hybrid_apk, AndroidAbi, Baker, Product, Result,
};
use std::path::Path;
use std::process::ExitCode;

const USAGE: &str = "use exact-android-tool preflight, exact-android-tool package-hybrid <stage> <app-dir> (Windows), exact-android-tool build <hello|reference> <build-directory>, exact-android-tool game <build-directory>, exact-android-tool gen-world-table <app-dir> <out-dir>, exact-android-tool ibex-links <bytecode>, exact-android-tool gen-launch-exls <plan-file> <out-file>, exact-android-tool bake-vectors <plan-file> <out-file>, exact-android-tool stage-native-views <plan-file> <app-dir> <out-dir>, exact-android-tool export-gradle-sdk <app-dir> <local/package> <out-dir>, exact-android-tool stage-gradle-provider-sources <plan-file> <app-dir> <out-dir>, exact-android-tool bind-gradle-optimized-reference <plan> <app> <signed-candidate> <prior-inventory> <out>, exact-android-tool verify-gradle-optimized-dumps <prior-dump> <optimized-dump> <prior-inventory> <optimized-inventory>, exact-android-tool bind-gradle-resources <plan-file> <app-dir> <processed-resources.ap_> <out-dir>, exact-android-tool verify-gradle-reference-payload <apk> <canonical-host>, exact-android-tool verify-gradle-product-payload <apk> <canonical-host> <app-dir>, exact-android-tool check-hybrid-entries <apk>, or exact-android-tool verify-hybrid <apk> [--abi <arm64-v8a|x86_64>] [--app-dir <dir>] [--package <pkg>] [--expect-world <name> | --no-world] [--expect-native-views | --no-native-views] [--unstripped-android <so>] [--unstripped-surface <so>] [--allow-cleartext] [--expect-dynamic-colours]";

fn run() -> Result<()> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    match args.as_slice() {
        [command, abi] if command == "android-rust-target" => {
            let abi = AndroidAbi::parse(abi.to_str().ok_or("Android ABI must be UTF-8")?)?;
            println!("{}", abi.rust_target());
        }
        [command] if command == "preflight" => {
            preflight()?;
            println!("Android preflight passed");
        }
        [command, directory] if command == "game" => {
            let directory = Path::new(directory);
            let sizes = build_game(directory)?;
            println!("{} {sizes:?}", directory.join("game.apk").display());
        }
        [command, product, directory] if command == "build" => {
            let product = match product.to_str() {
                Some("hello") => Product::Hello,
                Some("reference") => Product::Reference,
                _ => return Err(format!("unsupported Android product {product:?}; {USAGE}")),
            };
            let directory = Path::new(directory);
            let sizes = build(product, directory, &[])?;
            println!("{} {sizes:?}", directory.join(product.apk_name()).display());
        }
        [command, app_dir, out_dir] if command == "gen-world-table" => {
            // The generator resolves the checkout only after it finds a world.
            let workspace = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
            match generate_world_table(&workspace, Path::new(app_dir), Path::new(out_dir))? {
                Some(gen) => {
                    let mode = match gen.baker {
                        Baker::Shaders => "shaders",
                        Baker::Assets => "assets",
                        Baker::Standalone => "standalone",
                    };
                    println!("world_baker={mode}");
                    println!(
                        "world_manifest={}",
                        gen.package_dir.join("Cargo.toml").display()
                    );
                    println!("world_package={}", gen.spec.package);
                    println!("world_stem={}", gen.spec.stem);
                    println!("manifest={}", gen.manifest.display());
                }
                None => {
                    println!("world_none=1");
                }
            }
        }
        [command, file] if command == "ibex-links" => {
            let ibc = std::fs::read(file)
                .map_err(|e| format!("read {}: {e}", Path::new(file).display()))?;
            print!("{}", exact_js_ibex::links::for_module(&ibc));
        }
        [command, plan_file, out_file] if command == "gen-launch-exls" => {
            let plan = std::fs::read(plan_file)
                .map_err(|e| format!("read plan {}: {e}", Path::new(plan_file).display()))?;
            if let Some(exls) = exact_loader::exls::encode_for_plan(&plan) {
                std::fs::write(out_file, &exls)
                    .map_err(|e| format!("write exls {}: {e}", Path::new(out_file).display()))?;
                println!("exls_bytes={}", exls.len());
            } else {
                println!("exls_none=1");
            }
        }
        [command, plan_file, out_file] if command == "bake-vectors" => {
            let bytes = std::fs::read(plan_file)
                .map_err(|e| format!("read plan {}: {e}", Path::new(plan_file).display()))?;
            let plan = exact_plan::Plan::decode(&bytes)
                .map_err(|e| format!("decode plan {}: {e}", Path::new(plan_file).display()))?;
            let baked = exact_vector::bake_android(&plan)
                .map_err(|e| format!("bake vectors {}: {e}", Path::new(plan_file).display()))?;
            std::fs::write(out_file, &baked)
                .map_err(|e| format!("write vectors {}: {e}", Path::new(out_file).display()))?;
            println!("vectors_bytes={}", baked.len());
        }
        [command, app_dir, package, out] if command == "export-gradle-sdk" => {
            let package = package.to_str().ok_or("Module package must be UTF-8")?;
            let count = export_gradle_sdk(Path::new(app_dir), package, Path::new(out))?;
            println!("exported_sdk_artifacts={count}");
        }
        [command, plan_file, app_dir, out_dir] if command == "stage-gradle-provider-sources" => {
            let bytes = std::fs::read(plan_file).map_err(|e| format!("read plan: {e}"))?;
            let plan = exact_plan::Plan::decode(&bytes).map_err(|e| format!("decode plan: {e}"))?;
            let (count, min_sdk) = stage_gradle_provider_sources(&plan, Path::new(app_dir), Path::new(out_dir))?;
            println!("unlinked_provider_sources={count}");
            println!("min_sdk={min_sdk}");
            println!("package=not-run");
        }
        [command, plan_file, app_dir, candidate, prior, out_dir] if command == "bind-gradle-optimized-reference" => {
            let bytes = std::fs::read(plan_file).map_err(|e| format!("read plan: {e}"))?;
            let plan = exact_plan::Plan::decode(&bytes).map_err(|e| format!("decode plan: {e}"))?;
            bind_gradle_optimized_reference(&plan, &bytes, Path::new(app_dir), Path::new(candidate), Path::new(prior), Path::new(out_dir))?;
            println!("actual_optimized_reference_binding=verified");
        }
        [command, before, after, prior, optimized] if command == "verify-gradle-optimized-dumps" => {
            verify_gradle_optimized_resource_dumps(Path::new(before), Path::new(after), Path::new(prior), Path::new(optimized))?;
            println!("actual_optimized_resource_table_ids_and_values=verified");
        }
        [command, plan_file, app_dir, preview, out_dir] if command == "bind-gradle-resources" => {
            let bytes = std::fs::read(plan_file).map_err(|e| format!("read plan: {e}"))?;
            let plan = exact_plan::Plan::decode(&bytes).map_err(|e| format!("decode plan: {e}"))?;
            bind_gradle_resource_preview(&plan, Path::new(app_dir), Path::new(preview), Path::new(out_dir))?;
            println!("gradle_resource_binding=verified");
        }
        [command, plan_file, app_dir, out_dir] if command == "stage-native-views" => {
            let bytes = std::fs::read(plan_file)
                .map_err(|e| format!("read plan {}: {e}", Path::new(plan_file).display()))?;
            let plan = exact_plan::Plan::decode(&bytes)
                .map_err(|e| format!("decode plan {}: {e}", Path::new(plan_file).display()))?;
            let (count, min_sdk) = stage_hybrid(&plan, Path::new(app_dir), Path::new(out_dir))?;
            println!("staged_native_views={count}");
            println!("min_sdk={min_sdk}");
        }
        #[cfg(windows)]
        [command, stage, app] if command == "package-hybrid" => {
            let stage = Path::new(stage);
            let sizes = exact_android_tool::package_hybrid(stage, Path::new(app))?;
            println!("{} {sizes:?}", stage.join("signed.apk").display());
        }
        [command, apk, host, app] if command == "verify-gradle-product-payload" => {
            exact_android_tool::verify_gradle_product_payload(Path::new(apk), Path::new(host), Path::new(app))?;
            println!("actual_gradle_product_bound_payload=verified");
        }
        [command, apk, host] if command == "verify-gradle-reference-payload" => {
            exact_android_tool::verify_gradle_reference_payload(Path::new(apk), Path::new(host))?;
            println!("actual_gradle_reference_bound_payload=verified");
        }
        [command, apk] if command == "check-hybrid-entries" => {
            exact_android_tool::check_hybrid_entries(Path::new(apk))?;
        }
        [command, rest @ ..] if command == "verify-hybrid" => {
            let opts = parse_verify_hybrid_args(rest, USAGE)?;
            let sizes = verify_hybrid_apk(&opts)?;
            println!("{} {sizes:?}", opts.apk.display());
        }
        _ => return Err(format!("unsupported Android arguments {args:?}; {USAGE}")),
    }
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("exact-android-tool: {error}");
            ExitCode::FAILURE
        }
    }
}
