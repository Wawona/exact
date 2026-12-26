//! A linked presenter accepts only its own app and provider inputs (LLP 1231.000 D29).
use super::*;

pub fn describe(root: &Path, p: &Plan, dev: bool, input: [u8; 32]) -> Result<App, String> {
    describe_inner(root, p, dev, Some(Payload::Providers(input)))
}

pub fn identity(app: &App) -> Option<[u8; 32]> {
    match &app.payload {
        Some(Payload::Providers(id)) => Some(*id),
        #[cfg(feature = "script")]
        Some(Payload::ProviderScript(id, _)) => Some(*id),
        _ => None,
    }
}

#[cfg(feature = "script")]
pub fn describe_script(
    root: &Path,
    p: &Plan,
    dev: bool,
    input: [u8; 32],
    module: Vec<u8>,
) -> Result<App, String> {
    describe_inner(root, p, dev, Some(Payload::ProviderScript(input, module)))
}

pub(super) fn validate(app: &App, plan: &Plan) -> Result<(), String> {
    if identity(app).is_none()
        || (plan.modules.is_empty()
            && plan.views.is_empty()
            && !exact_core_plan::clipboard_writer_required(plan))
        || plan
            .views
            .iter()
            .any(|v| !plan.str(v.package).starts_with("local/"))
        || app.workspace.is_some()
        || plan.modules.iter().any(|m| {
            m.live
                || !(plan.str(m.package).starts_with("local/")
                    || exact_core_plan::clipboard_module(plan, m))
                || !plan.str(m.request).starts_with("schema:core:")
        })
    {
        return Err(
            "Linux providers support local operations, views and standard clipboard writes without streams".into(),
        );
    }
    #[cfg(feature = "script")]
    if let Some(Payload::ProviderScript(_, module)) = &app.payload {
        if app.images.remote()
            || !plan.fetches.is_empty()
            || !exact_core_plan::has_app_sources(plan)
        {
            return Err("Linux script/module presenter requires offline application calls".into());
        }
        script::IbexAppCarrier::verify_partition(plan, module, &[])?;
    }
    network(app, plan)
}

pub fn links(plan: &Plan) -> exact_core_plan::Links {
    exact_core_plan::Links {
        clipboard: Some(exact_core_plan::admit_clipboard::<true>),
        ..desktop_links()
    }
    .with_clipboard_writer(exact_core_plan::clipboard_writer_required(plan))
}

#[derive(Clone, Copy)]
pub enum Transport {
    Offline,
    Reads,
    Sends,
}

pub fn transport(app: &App, plan: &Plan) -> Transport {
    if plan.fetches.iter().any(|f| plan.str(f.method) != "GET") {
        Transport::Sends
    } else if app.images.remote() || !plan.fetches.is_empty() {
        Transport::Reads
    } else {
        Transport::Offline
    }
}

pub fn decode(bytes: &[u8], expected: [u8; 32]) -> Result<(App, Plan), String> {
    if Sha256::digest(bytes)[..] != expected {
        return Err("Linux executable and application come from different builds".into());
    }
    let (mut header, payload) = unpack(bytes)?;
    let (identity, data) = payload
        .split_at_checked(32)
        .ok_or("missing Linux module identity")?;
    header.app.payload = Some(Payload::Providers(identity.try_into().unwrap()));
    let plan = Plan::decode(data).map_err(|e| format!("{e:?}"))?;
    Ok((validate_header::<false, true>(header, &plan)?, plan))
}

#[cfg(feature = "script")]
pub fn decode_script(bytes: &[u8], expected: [u8; 32]) -> Result<(App, Plan), String> {
    if Sha256::digest(bytes)[..] != expected {
        return Err("Linux executable and application come from different builds".into());
    }
    let (mut header, payload) = unpack(bytes)?;
    let (identity, data) = payload
        .split_at_checked(32)
        .ok_or("missing Linux module identity")?;
    let (plan, module) = script::split_module(data)?;
    let plan = Plan::decode(plan).map_err(|e| format!("{e:?}"))?;
    header.app.payload = Some(Payload::ProviderScript(
        identity.try_into().unwrap(),
        module.to_owned(),
    ));
    Ok((validate_header::<false, true>(header, &plan)?, plan))
}
