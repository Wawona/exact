use crate::control_emission::pick;
use crate::diagnostic::{invalid, refusal, IO};
use crate::output_measure::{brotli_bytes, measure_brotli_parallel, Measure};
use crate::plan::Plan;
use crate::projection::{escape, Page};
use exact_diag::Diagnostic;
use exact_op::{Artifact, Outcome};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::OpenOptions,
    io::Write,
    path::Path,
};

pub(crate) const DOCUMENT_END: &str = "</body></html>";

pub(crate) fn plan_has_tabpanel(plan: &Plan) -> bool {
    *plan
        .facts
        .has_tabpanel
        .get_or_init(|| (0..plan.nodes.len()).any(|site| is_tabpanel(plan, site)))
}

pub(crate) fn plan_has_inert(plan: &Plan) -> bool {
    crate::plan::has_prop(plan.bindings.iter(), exact_kernel_style::PropId::Inert)
}

// Cancelling an inherited transition can start another one level down.
// Count descendants only when a second pass is necessary.
const PANE_INPUT: &str = "for(let c=1,k=0,n=1;c&&k<=n;k++){c=0;\
for(const a of node.getAnimations?.({subtree:true})||[])\
if(a.transitionProperty==='interactivity'||a.transitionProperty==='pointer-events'){a.cancel();c++;}\
if(c&&!k)n=node.querySelectorAll?.('*').length||0;}";
const PANEL_INPUT: &str = "if(node.parentElement?.getAttribute?.('role')==='tabpanel')\
for(const a of node.parentElement.getAnimations?.()||[])\
if(a.transitionProperty==='pointer-events'||a.transitionProperty==='interactivity')a.cancel();";

pub(crate) fn split_input_js(plan: &Plan) -> String {
    let tab = plan_has_tabpanel(plan).then_some(PANEL_INPUT).unwrap_or("");
    format!("function routeSettleInput(node){{{tab}{PANE_INPUT}}}")
}

pub(crate) fn inert_patch(plan: &Plan, control_end: bool, split: bool) -> (&'static str, String) {
    let has_tabpanel = plan_has_tabpanel(plan);
    let has_inert = plan_has_inert(plan);
    let (tab, snap) = if split {
        ("", "routeSettleInput(node);")
    } else {
        (if has_tabpanel { PANEL_INPUT } else { "" }, PANE_INPUT)
    };
    let end = control_end
        .then_some("if(node.inert)controlInside(node,controlEnd);")
        .unwrap_or("");
    if has_tabpanel && has_inert && !split {
        let guard = "if(name==='inert'&&row.inert!==undefined)continue;if(name==='data-route-pane'&&node._cov===undefined)node._cov=node.getAttribute(name)==='';";
        let patch = format!(
            "if(row.inert!==undefined){{\
             const cov=!!row.inert,inert=cov||row.attrs.inert==='',\
             flip=node.inert!==inert,cf=node._cov!==undefined&&node._cov!==cov;\
             node._cov=cov;if(flip)node.inert=inert;\
             if(flip||cf){{{tab}}}if(flip){{{snap}{end}}}}}"
        );
        return (guard, patch);
    }
    let (guard, expr) = if has_inert {
        (
            "if(name==='inert'&&row.inert!==undefined)continue;",
            "!!row.inert||row.attrs.inert===''",
        )
    } else {
        ("", "!!row.inert")
    };
    let patch = format!("if(row.inert!==undefined){{const inert={expr};if(node.inert!==inert){{node.inert=inert;{tab}{snap}{end}}}}}");
    (guard, patch)
}

pub(crate) fn is_tabpanel(plan: &Plan, site: usize) -> bool {
    crate::projection::props::literal(plan, site, exact_kernel_style::PropId::AccessibilityRole)
        .is_some_and(|role| role == "tabpanel")
}

// Normal declarations in the first layer yield to authored table collapse.
// Important declarations there keep later layers from delaying the clip.
pub(crate) fn covering_css<'a>(plan: &'a Plan) -> &'a str {
    plan.facts.covering_css.get_or_init(|| {
        // A modal leaves its immediate presenter inert but visible. A retained
        // modal in another tab is itself inert and must reveal nothing.
        let overlay = plan.bindings.iter().any(|b| {
            b.kind == exact_plan::BindingKind::Prop
                && b.id == exact_kernel_style::PropId::NavigationPresentation as u16
                && crate::routes::split::literal_value(plan, b.expr)
                    .is_none_or(|v| matches!(v, "modal" | "sheet"))
        });
        let covered = if overlay {
            r#"[data-route-pane=""][inert]:not(:has(+[data-route-modal]:not([inert],[navigationpresentation=fullscreen])))"#
        } else {
            r#"[data-route-pane=""][inert]"#
        };
        let panel = pick(plan_has_tabpanel(plan), r#"[role=tabpanel]:has(>[data-route-pane=""][inert]):not(:has(>[data-route-pane]:not([data-route-pane=""][inert]))){pointer-events:none!important}"#);
        format!(
            "@layer{{:where({covered}){{visibility:hidden}}\
             [data-route-pane]{{transition-behavior:normal!important}}\
             {covered}{{clip-path:polygon(0 0)!important}}{panel}}}"
        )
    })
}

pub(crate) fn covering_script_if(plan: &Plan, needed: bool) -> String {
    if !needed {
        return String::new();
    }
    let css = crate::sanitize::escape_inline_style(covering_css(plan));
    format!("document.head.insertAdjacentHTML('afterbegin','<style>{css}</style>');")
}

pub(crate) fn append_scheme(css: &mut String, scheme: &str) {
    use std::fmt::Write;
    write!(css, "html{{color-scheme:{scheme}}}").expect("writing CSS into a string");
}

const DOCUMENT_BASE_CSS: &str = "html{color-scheme:light dark;min-height:100%;background:light-dark(#f2f2f7,#000)}body{margin:0;min-height:100%;background:light-dark(#f2f2f7,#000);color:CanvasText;font:1rem system-ui,-apple-system,sans-serif}input,select,textarea,button{font:inherit;box-sizing:border-box}button{display:inline-flex;align-items:center;justify-content:center}:where(button){border-radius:var(--exact-native-corner-radius,revert)}:where(button[data-exact-button-style=bordered-prominent],button[data-exact-button-style=bordered]){border-radius:var(--exact-native-corner-radius,10px)}button[data-exact-button-style=bordered-prominent]{appearance:none!important;background:AccentColor;color:AccentColorText;border:0;padding:7px 14px;font-weight:600;cursor:pointer}button[data-exact-button-style=bordered-prominent]:hover:not(:disabled){filter:brightness(1.06)}button[data-exact-button-style=bordered-prominent]:active:not(:disabled){filter:brightness(.94)}button[data-exact-button-style=bordered-prominent]:disabled{opacity:.45;cursor:default}button[data-exact-button-style=bordered]{appearance:none!important;background:light-dark(rgba(0,0,0,.05),rgba(255,255,255,.12));color:CanvasText;border:1px solid color-mix(in srgb,currentColor 14%,transparent);padding:7px 14px;font-weight:500;cursor:pointer}[role=radiogroup]:has(>button[role=radio]){gap:2px;padding:3px;border-radius:10px;background:color-mix(in srgb,CanvasText 8%,transparent);box-sizing:border-box}:where([role=radiogroup]>button[role=radio]){border-radius:var(--exact-native-corner-radius,7px)}[role=radiogroup]>button[role=radio]{appearance:none!important;border:0;background:transparent;color:inherit;cursor:pointer;padding:6px 10px;font-weight:500}[role=radiogroup]>button[role=radio][aria-checked=true]{background:light-dark(#fff,#3a3a3c);color:CanvasText;font-weight:600;box-shadow:0 1px 2px rgba(0,0,0,.16)}:where([role=radiogroup]+button[aria-haspopup=menu]){border-radius:var(--exact-native-corner-radius,10px)}[role=radiogroup]+button[aria-haspopup=menu]{appearance:none!important;border:0;background:color-mix(in srgb,CanvasText 8%,transparent);color:CanvasText;cursor:pointer;flex-shrink:0}[role=radiogroup]+button[aria-haspopup=menu]:hover{background:color-mix(in srgb,CanvasText 14%,transparent)}[popover][role=menu]{position:fixed;inset:auto;top:148px;right:16px;margin:0;padding:6px;border:1px solid color-mix(in srgb,currentColor 14%,transparent);border-radius:12px;background:light-dark(#fff,#2c2c2e);color:CanvasText;box-shadow:0 12px 32px rgba(0,0,0,.2);min-width:200px;max-width:min(320px,calc(100vw - 24px));max-height:min(70vh,calc(100vh - 160px));overflow-y:auto;flex-direction:column;gap:2px}[popover][role=menu]:popover-open{display:flex}[popover][role=menu]>hr{border:0;border-top:1px solid color-mix(in srgb,currentColor 12%,transparent);margin:4px 6px;width:auto}:where([popover][role=menu]>button[role=menuitemradio]){border-radius:var(--exact-native-corner-radius,8px)}[popover][role=menu]>button[role=menuitemradio]{appearance:none!important;width:100%;justify-content:flex-start;gap:8px;border:0;background:transparent;color:CanvasText;padding:7px 10px;font-size:.9375rem;font-weight:400;cursor:pointer;text-align:left}[popover][role=menu]>button[role=menuitemradio]::before{content:'';width:14px;flex-shrink:0;text-align:center;font-weight:700}[popover][role=menu]>button[role=menuitemradio]:hover{background:color-mix(in srgb,CanvasText 8%,transparent)}[popover][role=menu]>button[role=menuitemradio][aria-checked=true]{background:color-mix(in srgb,CanvasText 6%,transparent);color:CanvasText;font-weight:600}[popover][role=menu]>button[role=menuitemradio][aria-checked=true]::before{content:'\u{2713}';color:AccentColor}@media (min-width:700px){[popover][role=menu]{left:60px;right:auto}}nav[aria-label='Primary navigation']{position:sticky;bottom:0;z-index:20;padding:10px 14px max(12px,env(safe-area-inset-bottom));background:light-dark(rgba(242,242,247,.94),rgba(0,0,0,.92));border-top:1px solid color-mix(in srgb,currentColor 10%,transparent);box-sizing:border-box}nav[aria-label='Primary navigation'] [role=tablist]{background:light-dark(#e5e5ea,#1c1c1e);border-radius:999px;padding:3px;box-sizing:border-box}nav[aria-label='Primary navigation'] [role=tab]{appearance:none!important;border:0;border-radius:999px;background:transparent;cursor:pointer;padding:6px 12px;font-weight:500}nav[aria-label='Primary navigation'] [role=tab][aria-selected=true]{background:light-dark(#fff,#3a3a3c);box-shadow:0 1px 3px rgba(0,0,0,.14);font-weight:600}nav[aria-label='Primary navigation']>button{appearance:none!important;border:1px solid color-mix(in srgb,currentColor 12%,transparent);background:light-dark(#fff,#1c1c1e);color:CanvasText;cursor:pointer;box-shadow:0 1px 3px rgba(0,0,0,.08)}nav[aria-label='Primary navigation']>button:hover{background:light-dark(#f0f0f5,#2c2c2e)}@media (pointer:fine){[role=radiogroup]:has(>button[role=radio]){min-height:0!important;padding:2px}[role=radiogroup]>button[role=radio]{min-height:28px!important;padding:4px 10px;font-size:.875rem}[role=radiogroup]+button[aria-haspopup=menu]{min-height:32px!important;height:32px!important;width:32px!important;min-width:32px!important}button[data-exact-button-style=bordered-prominent]{min-height:32px!important;min-width:32px!important;padding:5px 12px;font-size:.875rem}}div:has(>input[type=search]):focus-within{outline:2px solid AccentColor;outline-offset:1px}div:has(>input[type=search])>input[type=search]:focus-visible{outline:none}textarea{resize:none;padding:8px 10px;border-radius:8px;border:1px solid color-mix(in srgb,currentColor 14%,transparent);background:transparent}mark{background:color-mix(in srgb,AccentColor 22%,transparent);color:CanvasText;border-radius:3px;padding:0 1px}input[type=text],input[type=search],select{padding:7px 10px;border-radius:8px;border:1px solid color-mix(in srgb,currentColor 14%,transparent);background:color-mix(in srgb,Canvas 94%,CanvasText 6%);color:CanvasText}input[type=search]{border-radius:999px;padding:7px 14px;border-color:transparent;background:color-mix(in srgb,CanvasText 8%,transparent)}input[type=checkbox][switch],input[type=checkbox][role=switch]{appearance:none;-webkit-appearance:none;position:relative;width:var(--exact-sw-w,44px);height:var(--exact-sw-h,26px);border-radius:999px;background:color-mix(in srgb,CanvasText 22%,transparent);cursor:pointer;border:0;flex-shrink:0;vertical-align:middle}input[type=checkbox][switch]::before,input[type=checkbox][role=switch]::before{content:'';position:absolute;top:var(--exact-sw-p,3px);inset-inline-start:var(--exact-sw-p,3px);width:var(--exact-sw-t,20px);height:var(--exact-sw-t,20px);border-radius:50%;background:#fff;box-shadow:0 1px 3px rgba(0,0,0,.22)}input[type=checkbox][switch]:checked,input[type=checkbox][role=switch]:checked{background:AccentColor}input[type=checkbox][switch]:checked::before,input[type=checkbox][role=switch]:checked::before{transform:translateX(var(--exact-sw-x,18px))}input[type=checkbox][switch]:dir(rtl):checked::before,input[type=checkbox][role=switch]:dir(rtl):checked::before{transform:translateX(calc(-1 * var(--exact-sw-x,18px)))}h1[tabindex='-1']:focus,[role=heading][tabindex='-1']:focus,header[tabindex='-1']:focus,div[tabindex='-1']:focus,[data-route-frame]:focus,dialog:focus,dialog[tabindex='-1']:focus{outline:none}input[type=checkbox][switch]:focus-visible,input[type=checkbox][role=switch]:focus-visible,button:focus-visible,input:focus-visible,select:focus-visible,textarea:focus-visible{outline:2px solid AccentColor;outline-offset:2px}@media (forced-colors:active){button[data-exact-button-style=bordered-prominent],[role=radiogroup]>button[role=radio][aria-checked=true],[popover][role=menu]>button[role=menuitemradio][aria-checked=true]{outline:2px solid Highlight;outline-offset:-2px}}@media (prefers-reduced-motion:no-preference){input[type=checkbox][switch],input[type=checkbox][switch]::before,input[type=checkbox][role=switch],input[type=checkbox][role=switch]::before,[role=radiogroup]>button[role=radio],button[data-exact-button-style],[role=radiogroup]+button[aria-haspopup=menu]{transition:background-color .16s ease,transform .16s ease,box-shadow .16s ease,filter .12s ease}}";

pub(crate) fn document_sheet(css: &str) -> String {
    format!("{css}{DOCUMENT_BASE_CSS}")
}

/// Hash the final script after CSS expansion. Keep its position and execution order.
pub(crate) fn cache_session(
    files: &mut BTreeMap<String, Vec<u8>>,
    activations: &BTreeMap<String, std::ops::Range<usize>>,
) {
    for (document, range) in activations {
        let html = files
            .get_mut(document)
            .expect("a published document exists");
        let activation = std::str::from_utf8(&html[range.clone()]).expect("generated script");
        let Some(script) = activation
            .strip_prefix("<script>")
            .and_then(|s| s.strip_suffix("</script>"))
            .filter(|s| !s.contains("</script>"))
        else {
            continue;
        };
        let digest = format!("{:x}", Sha256::digest(script.as_bytes()));
        let file = format!("assets/session.{}.js", &digest[..12]);
        let bytes = script.as_bytes().to_vec();
        let tag = format!(r#"<script src="/{file}"></script>"#);
        html.splice(range.clone(), tag.bytes());
        files.insert(file, bytes);
    }
}

pub(crate) fn open_document(
    title: &str,
    lang: &str,
    page: &Page,
    styles: (&str, &str, &str),
    viewport: &str,
    editable_sheet: bool,
) -> String {
    let (order, css, sizes) = styles;
    let editable = pick(editable_sheet, " data-exact-edit-sheet");
    let mode = crate::window_mode::attribute(&page.root_mode);
    let title = page.head.title.as_deref().unwrap_or(title);
    let metadata = crate::head::tags(&page.head);
    let launch = &page.request_head.html;
    let (markup, scripts) = if launch.is_empty() {
        (page.html.as_str(), "")
    } else {
        // Projection appends these two fields after the rendered markup.
        page.html
            .split_at(page.html.len() - page.shape_data.len() - page.activation.len())
    };
    let css = crate::sanitize::escape_inline_style(css);
    let preconnect = &page.request_head.preconnect;
    let preloads: String = page
        .hero_preloads
        .iter()
        .map(|href| {
            format!(
                r#"<link rel="preload" as="image" href="{}" fetchpriority="high">"#,
                escape(href)
            )
        })
        .collect();
    // Preserve comparison operators in the media prelude. Only raw-text
    // terminators need escaping in the generated size sheet.
    let sizes = if sizes.is_empty() {
        String::new()
    } else {
        format!(
            "<style>{}</style>",
            crate::sanitize::escape_inline_style(sizes)
        )
    };
    let app_head = &page.app_head;
    let root = pick(
        !app_head.is_empty() && !markup.contains(r#" id="exact-root""#),
        r#" id="exact-root""#,
    );
    let icon = if app_head.contains(r#"<link rel="icon""#) {
        ""
    } else {
        r#"<link rel="icon" href="data:,">"#
    };
    let mut html = format!("<!doctype html><html lang=\"{}\"><head><meta charset=\"utf-8\"><title>{}</title><meta name=\"viewport\" content=\"width=device-width,initial-scale=1{viewport}\">{icon}{preconnect}{preloads}{order}<style{editable}>{css}{DOCUMENT_BASE_CSS}</style>{sizes}{metadata}{}{app_head}</head><body{mode}{root}>", escape(lang), escape(title), page.host_head);
    // Leave room for the closing tags before retaining the document for assembly.
    html.reserve_exact(page.html.len() + launch.len() + DOCUMENT_END.len());
    html.push_str(markup);
    html.push_str(launch);
    html.push_str(scripts);
    html
}

#[cfg(test)]
pub(crate) fn publish(
    out: &Path,
    files: BTreeMap<String, Vec<u8>>,
) -> Result<Outcome, Box<Diagnostic>> {
    publish_with_measure(out, files, Measure::ExactBrotli)
}

#[cfg(test)]
pub(crate) fn publish_with_measure(
    out: &Path,
    files: BTreeMap<String, Vec<u8>>,
    measure: Measure,
) -> Result<Outcome, Box<Diagnostic>> {
    publish_recorded(out, files, None, &mut Default::default(), measure)
}

/// The name a case-insensitive filesystem that ignores canonical Unicode equivalence
/// compares: the canonical caseless key, NFD(case fold(NFD(name))).
pub(crate) fn folded(name: &str) -> String {
    if name.is_ascii() {
        return name.to_ascii_lowercase();
    }
    let nfd = icu_normalizer::DecomposingNormalizerBorrowed::new_nfd();
    let fold = icu_casemap::CaseMapper::new();
    nfd.normalize(&fold.fold_string(&nfd.normalize(name)))
        .into_owned()
}

/// The refusal for an external entry that collides with a published file: a
/// prefix that covers one, or an exact path that names one or the directory of
/// an `index.html` in any letter case.
pub(crate) fn external_collision<'a>(
    paths: &contract_syntax::ExternalPaths,
    names: impl Iterator<Item = &'a String> + Clone,
) -> Option<Box<Diagnostic>> {
    for prefix in &paths.prefixes {
        let covered = |f: &&String| contract_types::routes::under_prefix(f, &prefix[1..]);
        if let Some(file) = names.clone().find(covered) {
            return Some(invalid(
                format!("web_routes.external_paths covers /{file}"),
                "Remove the overlapping prefix from app.json",
            ));
        }
    }
    if paths.exact.is_empty() {
        return None;
    }
    let published: BTreeMap<_, _> = names.map(|f| (folded(f), f)).collect();
    paths.exact.iter().find_map(|path| {
        let file = folded(&path[1..]);
        let index = if file.is_empty() {
            "index.html".into()
        } else {
            format!("{file}/index.html")
        };
        let name = published.get(&file).or_else(|| published.get(&index))?;
        Some(invalid(
            format!("web_routes.external_exact entry {path} overlaps /{name}"),
            "Remove the overlapping path from app.json",
        ))
    })
}

fn overlap(previous: &str, name: &str) -> Box<Diagnostic> {
    invalid(
        format!("Publication paths overlap: {previous} and {name}"),
        "Choose output paths that differ on a case-insensitive filesystem",
    )
}

// Exact route rows take precedence over files. Decode one segment as the
// host does, so an escaped slash never turns into a path separator.
fn check_path(kind: &str, url: &str) -> Result<(), Box<Diagnostic>> {
    let Some(path) = url.strip_prefix('/') else {
        return Ok(());
    };
    let root = path.split(['/', '?', '#']).next().unwrap();
    let decoded = root
        .contains('%')
        .then(|| exact_location::decode_url(root, false));
    let root = decoded.as_deref().unwrap_or(root);
    let suffix = if contract::WEB_OUTPUT_DIRECTORIES.contains(&root) {
        "/"
    } else if matches!(
        root,
        "404.html"
            | "delivery.js"
            | "delivery.json"
            | "exact-modules.mjs"
            | "exact-motion.mjs"
            | "exact-preview.mjs"
            | "index.html"
            | "index.js"
            | "motion.wasm"
            | "provenance.json"
            | "routes.json"
            | "sdui-csp.json"
    ) {
        ""
    } else {
        return Ok(());
    };
    Err(invalid(
        format!("{kind} {url} uses reserved prefix /{root}{suffix}"),
        "Choose a path outside the web publisher's reserved paths",
    ))
}

pub(crate) fn check_declared_paths(
    plan: &Plan,
    manifest: &serde_json::Value,
) -> Result<(), Box<Diagnostic>> {
    for row in &plan.routes {
        check_path("Route", plan.str(row.pattern))?;
    }
    for row in &plan.redirects {
        check_path("Redirect", plan.str(row.from_pattern))?;
    }
    if let Some(entries) = manifest["web_entries"].as_array() {
        for entry in entries.iter().filter_map(serde_json::Value::as_str) {
            check_path("web_entries URL", entry)?;
        }
    }
    Ok(())
}

/// Check before generated documents enter the file map or reach staging.
pub(crate) fn check_document_assets(
    documents: &[(String, String)],
    assets: &crate::assets::Cache,
) -> Result<(), Box<Diagnostic>> {
    let mut keys: BTreeMap<_, _> = BTreeMap::new();
    for (authored, fp) in assets {
        keys.insert(folded(authored), authored.as_str());
        keys.insert(folded(&fp.published_path), fp.published_path.as_str());
    }
    for (url, doc) in documents {
        // A capture can materialize a reserved name through pages, links or snapshots.
        check_path("Document", url)?;
        let fdoc = folded(doc);
        if let Some(file) = keys.get(&fdoc) {
            return Err(invalid(
                format!("Generated document overlaps referenced asset {file}"),
                "Move the asset or choose a route with a different output path",
            ));
        }
        // Also refuse routes whose directory prefix collides with any authored asset file name.
        for (end, _) in fdoc.match_indices('/') {
            if let Some(previous) = keys.get(&fdoc[..end]) {
                return Err(overlap(previous, doc));
            }
        }
    }
    Ok(())
}

fn io_error(action: &'static str, fix: &'static str) -> impl FnOnce(std::io::Error) -> Diagnostic {
    move |error| refusal(IO, format!("Cannot {action}: {error}"), fix)
}

pub(crate) fn publish_recorded(
    out: &Path,
    files: BTreeMap<String, Vec<u8>>,
    receipt: Option<crate::build_record::Receipt>,
    assets: &mut crate::assets::Cache,
    measure: Measure,
) -> Result<Outcome, Box<Diagnostic>> {
    let mut assets: BTreeMap<_, _> = assets
        .values_mut()
        .map(|fp| (fp.published_path.clone(), fp))
        .collect();
    let names: BTreeSet<_> = files.keys().chain(assets.keys()).cloned().collect();
    let mut keys = BTreeMap::new();

    for name in &names {
        if let Some(previous) = keys.insert(folded(name), name) {
            return Err(overlap(previous, name));
        }
    }
    for (path, name) in &keys {
        for (end, _) in path.match_indices('/') {
            if let Some(previous) = keys.get(&path[..end]) {
                return Err(overlap(previous, name));
            }
        }
    }
    if out.exists() {
        return Err(refusal(
            IO,
            "Output already exists; a build cannot erase unrelated files",
            "Choose a new output destination",
        )
        .into());
    }
    let parent = out
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    std::fs::create_dir_all(parent).map_err(io_error(
        "create output parent",
        "Choose a writable output parent directory",
    ))?;
    let mut stage = tempfile::Builder::new()
        .prefix(".exact-site-")
        .tempdir_in(parent)
        .map_err(io_error(
            "create staging directory",
            "Choose a writable output parent",
        ))?;
    // Pre-hash all in-memory artifacts and deduplicate distinct blobs so
    // ExactBrotli runs in parallel across distinct digests while RawOnly
    // skips Brotli compression altogether (`LLP 1243.001` D1).
    let mut revisions: BTreeMap<&str, String> = BTreeMap::new();
    let mut distinct_blobs: BTreeMap<String, &[u8]> = BTreeMap::new();
    for (name, bytes) in &files {
        let revision = assets.get(name).map_or_else(
            || format!("{:x}", Sha256::digest(bytes)),
            |asset| asset.published_digest().to_owned(),
        );
        if measure == Measure::ExactBrotli {
            distinct_blobs.entry(revision.clone()).or_insert(bytes);
        }
        revisions.insert(name, revision);
    }
    let (compressed, compression_bytes) = match measure {
        Measure::ExactBrotli => measure_brotli_parallel(distinct_blobs.into_iter().collect())?,
        Measure::RawOnly => (BTreeMap::new(), 0),
    };
    #[cfg(not(test))]
    let _ = compression_bytes;
    let mut artifacts = Vec::new();
    let mut measured = Vec::new();
    for name in &names {
        let path = stage.path().join(name);
        std::fs::create_dir_all(path.parent().unwrap()).map_err(io_error(
            "create artifact directory",
            "Restore write access to the output parent and retry",
        ))?;
        let write_refusal = |e| {
            refusal(
                IO,
                format!("Cannot write artifact {name}: {e}"),
                "Restore output write access and free disk space, then retry",
            )
        };
        let published = out.join(name);
        let asset = assets.get_mut(name);
        let (raw, brotli, revision) = if let Some(bytes) = files.get(name) {
            let revision = revisions
                .remove(name.as_str())
                .expect("precomputed revision for in-memory file");
            let brotli = (measure == Measure::ExactBrotli).then(|| compressed[&revision]);
            OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&path)
                .and_then(|mut file| file.write_all(bytes))
                .map_err(write_refusal)?;
            (bytes.len() as u64, brotli, revision)
        } else {
            let asset = asset
                .as_ref()
                .expect("only a retained asset can lack file bytes");
            let (raw, cached_brotli) = asset.reuse(&path).map_err(write_refusal)?;
            let brotli = match (measure, cached_brotli) {
                (Measure::RawOnly, _) => None,
                (_, Some(size)) => Some(size),
                (_, None) => Some(brotli_bytes(&std::fs::read(&path).map_err(write_refusal)?)?),
            };
            (raw, brotli, asset.published_digest().to_owned())
        };
        if let Some(asset) = asset {
            asset
                .installed(&path, published.clone(), brotli)
                .map_err(write_refusal)?;
        }
        artifacts.push(Artifact {
            path: published.to_string_lossy().into_owned(),
            revision,
            bytes: raw,
        });
        let entry = match brotli {
            Some(b) => json!({"file": name, "raw": raw, "brotli": b}),
            None => json!({"file": name, "raw": raw}),
        };
        measured.push(entry);
    }
    let mut receipt = receipt.map(|r| r.stage(out, stage.path())).transpose()?;
    std::fs::rename(stage.path(), out).map_err(io_error(
        "publish staging directory",
        "Choose a new output destination in a writable parent and retry",
    ))?;
    stage.disable_cleanup(true);
    if let Some(receipt) = &mut receipt {
        receipt.disable_cleanup(true);
    }
    let mut outcome = Outcome::new(
        json!({"files":measured}),
        format!("Built {} files", names.len()),
    );
    outcome.artifacts = artifacts;
    #[cfg(test)]
    {
        outcome.result["compression_work"] = json!({
            "artifacts": compressed.len(), "bytes": compression_bytes
        });
    }
    Ok(outcome)
}

#[cfg(test)]
#[path = "publication_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "output_tests.rs"]
mod list_maximum_tests;
