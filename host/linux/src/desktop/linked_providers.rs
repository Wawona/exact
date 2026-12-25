//! Package-local native views and independently verified application calls.
use super::*;

#[cfg(feature = "providers")]
pub fn run_providers(
    identity: [u8; 32],
    release: &[u8],
    packages: Vec<crate::providers::Package>,
    factories: &[views::Bindings],
) -> Result<(), String> {
    run_linked_providers(
        api::Provider::Providers,
        identity,
        release,
        packages,
        factories,
    )
}

#[cfg(all(feature = "providers", feature = "script"))]
pub fn run_script_providers(
    identity: [u8; 32],
    release: &[u8],
    packages: Vec<crate::providers::Package>,
    factories: &[views::Bindings],
) -> Result<(), String> {
    run_linked_providers(
        api::Provider::ScriptProviders,
        identity,
        release,
        packages,
        factories,
    )
}

#[cfg(feature = "providers")]
fn run_linked_providers(
    provider: api::Provider,
    identity: [u8; 32],
    release: &[u8],
    packages: Vec<crate::providers::Package>,
    factories: &[views::Bindings],
) -> Result<(), String> {
    let Some((bundle, dev, entry)) = package_for::<false>(provider)? else {
        return Ok(());
    };
    let (app, plan) = bundle.decode(|data| {
        #[cfg(feature = "script")]
        if provider == api::Provider::ScriptProviders {
            return api::providers::decode_script(data, identity);
        }
        api::providers::decode(data, identity)
    })?;
    entry.check(&plan)?;
    if dev && !app.dev {
        return Err("wrong Linux module launch mode".into());
    }
    let catalogue = vector::decode(&app)?;
    let release: exact_module_schema::local::Release =
        serde_json::from_slice(release).map_err(|e| e.to_string())?;
    if release.surface.artifact_id != app.id {
        return Err("Linux module application identity changed".into());
    }
    let schemas = packages.iter().map(|p| &p.schema).collect::<Vec<_>>();
    let grants = exact_module_door::SessionGrants {
        capabilities: release.linux_capabilities(&schemas)?,
        ..Default::default()
    };
    let mut calls =
        crate::providers::Services::start(&plan, packages, grants, data_dir(&app).ok().as_deref())?;
    let views = views::Registry::bind(&plan, &calls, factories)?;
    if cfg!(feature = "clipboard") != exact_core_plan::clipboard_writer_required(&plan) {
        return Err("Linux clipboard writer and application disagree".into());
    }
    let editors = editor::Inbox::connect(&mut calls, factories, &views)?;
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--verify")) {
        return Ok(());
    }
    use api::providers::Transport;
    #[cfg(feature = "script")]
    if let Some(api::Payload::ProviderScript(_, module)) = &app.payload {
        let options = Options {
            views,
            editors,
            ..Options::single(&app, &plan, entry, dev)
        };
        let calls = script::LinkedCalls::open(&plan, module.clone(), calls)?;
        let start = worker::work::<false, _, _>(plan, false, catalogue, move |_| {
            Ok((app.images, calls, ()))
        });
        return window(app.name, options, start);
    }
    let options = Options {
        views,
        editors,
        entry,
        dev,
        settings: Some(crate::settings::Scope::new(app.id.clone(), dev)),
        ..Default::default()
    };
    match api::providers::transport(&app, &plan) {
        Transport::Offline => {
            let start = worker::work::<false, _, _>(plan, false, catalogue, move |_| {
                Ok((app.images, calls, ()))
            });
            window(app.name, options, start)
        }
        #[cfg(feature = "reads")]
        Transport::Reads => {
            let start = worker::work::<false, _, _>(plan, false, catalogue, move |_| {
                let reads = crate::reads::Reads::open()?;
                Ok((app.images, calls, reads))
            });
            window(app.name, options, start)
        }
        #[cfg(feature = "sends")]
        Transport::Sends => with_sends(app, plan, calls, catalogue, options),
        #[cfg(not(feature = "sends"))]
        _ => Err("Linux module presenter lacks the required HTTP transport".into()),
    }
}
