//! Proof-only exporter for the existing locked transitive test fixture.
//! It is not a runtime provider and is run explicitly by the candidate workflow.
mod provider_crate_fixture;

#[test]
#[ignore = "explicit proof-only export, invoked by the PE-link gate"]
fn export_locked_provider_fixture() {
    let output = std::path::PathBuf::from(
        std::env::var_os("EXACT_WINDOWS_PROOF_FIXTURE_DIR").expect("private output path"),
    );
    assert!(output.is_absolute() && !output.exists());
    let fixture = provider_crate_fixture::app();
    provider_crate_fixture::copy(fixture.path(), &output);
    assert!(output.join("modules/check/windows/crates.lock.json").is_file());
}
