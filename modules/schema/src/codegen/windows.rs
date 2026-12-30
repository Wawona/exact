//! Typed Win32 child bindings for local Windows view providers.
//!
//! The rooted `windows/lib.rs` provider implements one `Implementation` per
//! view. The generated adapter decodes the engine's property payload into typed
//! `Props`, encodes typed events, and registers each view under its host tag
//! with the schema digest the release recorded, so the host can refuse a stale
//! or mismatched provider before it mounts anything.
use super::*;
use crate::local::windows_view;
use crate::Target;

/// The Rust type and `views::Fields` reader of a scalar Windows property.
fn prop(field: &FieldDecl) -> Result<(String, &'static str), String> {
    let (ty, optional) = match &field.ty {
        TypeRef::Option { inner } => (&**inner, true),
        ty => (ty, field.optional),
    };
    let (base, reader) = match ty {
        TypeRef::Bool => ("bool", "bool"),
        TypeRef::Int { .. } => ("i64", "int"),
        TypeRef::Float { .. } => ("f64", "float"),
        TypeRef::String { .. } => ("String", "string"),
        _ => return Err(format!("unsupported Windows view property {}", field.name)),
    };
    Ok(if optional {
        (format!("Option<{base}>"), reader)
    } else {
        (base.to_owned(), reader)
    })
}

fn event(payload: &TypeRef) -> Option<(&'static str, &'static str)> {
    Some(match payload {
        TypeRef::Unit => ("", "Unit"),
        TypeRef::Bool => (", value: bool", "Bool(value)"),
        TypeRef::Int { .. } => (", value: i64", "Int(value)"),
        TypeRef::Float { .. } => (", value: f64", "Float(value)"),
        TypeRef::String { .. } => (", value: String", "Text(value)"),
        TypeRef::Option { inner } => match **inner {
            TypeRef::Bool => (", value: Option<bool>", "from(value)"),
            TypeRef::Int { .. } => (", value: Option<i64>", "from(value)"),
            TypeRef::Float { .. } => (", value: Option<f64>", "from(value)"),
            TypeRef::String { .. } => (", value: Option<String>", "from(value)"),
            _ => return None,
        },
        _ => return None,
    })
}

/// Emit the `api` module a Windows presenter compiles beside `windows/lib.rs`.
pub fn generate_windows(schema: &ModuleSchema) -> Result<String, String> {
    windows_view(schema)?;
    let id = &schema.package_id;
    let digest = crate::digest::target_schema_digest(schema, "default", "core", Target::Windows)?;
    let mut out = String::new();
    writeln!(
        out,
        "//! Generated Windows view bindings for {id}. Do not edit."
    )
    .unwrap();
    writeln!(out, "pub const PACKAGE: &str = {id:?};").unwrap();
    writeln!(out, "pub const SCHEMA: &str = {digest:?};").unwrap();
    let mut registry = String::new();
    let mut modules = BTreeSet::new();
    for view in &schema.views {
        let tag = crate::local::view_tag(id, &view.name);
        let module = snake_slug(&view.name);
        if !modules.insert(module.clone()) {
            return Err(format!("{id} has two Windows views named {module}"));
        }
        let class = pascal_slug(&view.name);
        writeln!(registry, "({tag:?}, {module}::open),").unwrap();
        let mut fields = String::new();
        let mut names = String::new();
        let mut values = String::new();
        for field in &view.props {
            let (ty, reader) = prop(field)?;
            let key = snake_case(&field.name);
            let (name, _) = rust_field(&field.name, &key);
            let optional = ty.starts_with("Option<");
            writeln!(fields, "pub {name}: {ty},").unwrap();
            write!(names, "{:?},", field.name).unwrap();
            let read = if optional {
                format!("optional_{reader}")
            } else {
                reader.to_owned()
            };
            writeln!(values, "{name}: fields.{read}({:?})?,", field.name).unwrap();
        }
        let mut methods = String::new();
        let mut event_names = BTreeSet::new();
        for e in &view.events {
            let (arg, payload) = event(&e.payload)
                .ok_or_else(|| format!("unsupported Windows view event {}", e.name))?;
            let method = snake_ident(&e.name);
            if !event_names.insert(method.clone()) {
                return Err(format!("{id} view {} repeats event {method}", view.name));
            }
            writeln!(
                methods,
                "pub fn {method}(&self{arg}) {{ self.0.emit({:?}, views::Payload::{payload}) }}",
                e.name
            )
            .unwrap();
        }
        writeln!(
            out,
            r#"pub mod {module} {{
    use exact_windows_views as views;
    use super::super::implementation::{class};
    /// The typed properties of `{name}`, decoded from the engine's payload.
    #[derive(Clone, Debug, PartialEq)]
    pub struct Props {{
        {fields}
    }}
    /// Typed events of one mounted `{name}`. A retired mount drops them.
    #[derive(Clone)]
    pub struct Events(views::Events);
    impl Events {{
        {methods}
    }}
    /// What `windows/lib.rs` implements for `{name}`. The host owns the
    /// parent frame; the provider creates one child of it and destroys that
    /// child when dropped.
    pub trait Implementation: Sized {{
        fn new(parent: views::Parent, events: Events) -> Result<Self, String>;
        fn hwnd(&self) -> views::Hwnd;
        fn update(&mut self, props: Props);
        fn resize(&mut self, _width: i32, _height: i32) {{}}
        fn notify(&mut self, _code: u32, _control: views::Hwnd) {{}}
    }}
    impl views::View for {class} {{
        fn hwnd(&self) -> views::Hwnd {{ Implementation::hwnd(self) }}
        fn apply(&mut self, props: &views::Props) -> Result<(), String> {{
            let fields = views::Fields::new(props, &[{names}])?;
            let props = Props {{ {values} }};
            self.update(props);
            Ok(())
        }}
        fn resize(&mut self, width: i32, height: i32) {{ Implementation::resize(self, width, height) }}
        fn notify(&mut self, code: u32, control: views::Hwnd) {{ Implementation::notify(self, code, control) }}
    }}
    pub(super) fn open(parent: views::Parent, events: views::Events) -> Result<Box<dyn views::View>, String> {{
        Ok(Box::new(<{class} as Implementation>::new(parent, Events(events))?))
    }}
}}"#,
            name = view.name
        )
        .unwrap();
    }
    writeln!(
        out,
        "pub const VIEWS: &[(&str, exact_windows_views::Factory)] = &[{registry}];"
    )
    .unwrap();
    Ok(out)
}
