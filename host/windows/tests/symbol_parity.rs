//! Parity between Windows host admission and the compiler's Windows target
//! admission. Mutated bytecode bypasses source checking on purpose.
use display::paint::symbols;
use exact_core_plan::vocab::{NodeType, PropId, StyleId};
use exact_plan::{BindingKind, Code, Opcode, Plan};
use exact_windows::Program;

include!("../../../cli/tests/symbol_parity/cases.rs");

fn compile(lines: &str) -> Plan {
    contract::compile(&app(lines)).unwrap_or_else(|e| panic!("{lines}: {e:?}"))
}

fn image_index(p: &Plan) -> usize {
    p.nodes
        .iter()
        .position(|n| n.node_type == NodeType::Image as u8)
        .unwrap()
}

fn admitted(p: &Plan) -> Result<(), String> {
    exact_windows::symbols::admit(p, &p.nodes.get(image_index(p)).unwrap())
}

fn target(host: &str, p: &Plan) -> Result<(), String> {
    let (links, admission) = contract::target_links(host, p);
    links
        .admit_on(admission, p, |_, _| {})
        .and_then(|a| a.require_supported())
}

fn assert_admitted(p: &Plan, label: &str) {
    admitted(p).unwrap_or_else(|e| panic!("{label}: {e}"));
    assert!(exact_windows::symbols::turns_only_symbols(p), "{label}");
    assert!(
        contract::target_links("windows", p).0.image_turns,
        "{label}"
    );
    target("windows", p).unwrap_or_else(|e| panic!("{label}: target: {e}"));
    Program::admit(p.clone(), "/").unwrap_or_else(|e| panic!("{label}: host: {e}"));
}

fn assert_refused(p: &Plan, label: &str) {
    assert!(!exact_windows::symbols::turns_only_symbols(p), "{label}");
    assert!(
        !contract::target_links("windows", p).0.image_turns,
        "{label}"
    );
    assert!(
        Program::admit(p.clone(), "/").is_err(),
        "host admitted {label}"
    );
}

fn binding(p: &Plan, kind: BindingKind, id: u16) -> usize {
    let n = p.nodes.get(image_index(p)).unwrap();
    let codes: Vec<Code> = n
        .bindings
        .iter()
        .map(|b| p.binding(b))
        .filter(|b| b.kind == kind && b.id == id)
        .map(|b| b.expr)
        .collect();
    assert!(!codes.is_empty());
    p.bindings
        .iter()
        .enumerate()
        .find(|(_, b)| b.kind == kind && b.id == id && b.expr == codes[0])
        .unwrap()
        .0
}

fn source_binding(p: &Plan) -> usize {
    binding(p, BindingKind::Prop, PropId::ImageSource as u16)
}

fn decoded(p: &Plan, c: Code) -> Vec<exact_plan::bytecode::Instruction> {
    exact_plan::bytecode::instructions(&p.code_at(c))
        .collect::<Result<Vec<_>, _>>()
        .unwrap()
}

fn replace(p: &mut Plan, b: usize, body: &[u8]) {
    let offset = p.code_len() as u32;
    p.code_mut().extend_from_slice(body);
    p.bindings.to_mut()[b].expr = Code {
        offset,
        len: body.len() as u32,
    };
}

fn literal(p: &mut Plan, value: &str) -> Vec<u8> {
    let id = p.strings.len() as u32;
    p.strings.push(value);
    let mut body = vec![Opcode::Str as u8];
    body.extend(id.to_le_bytes());
    body.push(Opcode::Return as u8);
    body
}

fn with_source(p: &Plan, value: &str) -> Plan {
    let mut p = p.clone();
    let b = source_binding(&p);
    let body = literal(&mut p, value);
    replace(&mut p, b, &body);
    p
}

fn base() -> Plan {
    compile(LITERALS[0])
}

#[test]
fn host_and_windows_target_admit_literals_and_two_literal_choices() {
    for line in LITERALS.iter().chain(CHOICES) {
        let p = compile(line);
        assert_admitted(&p, line);
        let decoded = Plan::decode(&p.encode()).unwrap();
        assert_admitted(&decoded, line);
        let mut d = exact_windows::Display::boot(p, (80, 80), 96).unwrap();
        d.dispatch(exact_windows::Input::Expose, |f, _| Ok(f))
            .unwrap();
        assert_eq!(d.host.presented().unwrap().symbols.painted, 1, "{line}");
    }
}

#[test]
fn host_refuses_pictures_guessed_unknown_and_computed_sources() {
    let p = base();
    for value in [
        "assets/icon.png",
        "symbol:Pin",
        "symbol:pin ",
        "symbol:forward-chevron-guess",
        "symbol:no-such-symbol-at-all",
        "symbol:sf/no-such-symbol",
        "symbol:",
    ] {
        let changed = with_source(&p, value);
        assert!(admitted(&changed).is_err(), "{value}");
        assert_refused(&changed, value);
        assert!(
            target("windows", &changed).is_err(),
            "target admitted {value}"
        );
    }
    for &(line, _) in PICTURES {
        // The CLI refuses turned pictures; a compiled picture is also refused by
        // the host that has no picture preview.
        let p = compile(line);
        assert_refused(&p, line);
    }
    for &(line, _) in DYNAMIC {
        match contract::compile(&app(line)) {
            Ok(p) => assert_refused(&p, line),
            Err(e) => panic!("{line}: compiler must produce this plan: {e:?}"),
        }
    }
}

#[test]
fn host_or_compiler_refuses_every_shared_negative_source_case() {
    for group in [UNKNOWN, AXES, MALFORMED] {
        for &(line, _) in group {
            match contract::compile(&app(line)) {
                Ok(p) => assert_refused(&p, line),
                Err(_) => (), // The compiler refused it before host admission.
            }
        }
    }
}

#[test]
fn host_refuses_invalid_bytecode_and_branch_targets() {
    let p = base();
    let b = source_binding(&p);
    let original = p
        .code_at(p.bindings.iter().nth(b).unwrap().expr)
        .as_slice()
        .to_vec();
    let mut out_of_range = vec![Opcode::Str as u8];
    out_of_range.extend((p.strings.len() as u32).to_le_bytes());
    out_of_range.push(Opcode::Return as u8);
    for body in [
        vec![],
        vec![255, Opcode::Return as u8],
        vec![Opcode::Str as u8, 0],
        original[..original.len() - 1].to_vec(),
        vec![Opcode::Return as u8],
        out_of_range,
    ] {
        let mut changed = p.clone();
        replace(&mut changed, b, &body);
        assert!(admitted(&changed).is_err(), "{body:?}");
        assert_refused(&changed, &format!("{body:?}"));
    }

    let choice = compile(CHOICES[0]);
    let code = choice
        .bindings
        .iter()
        .nth(source_binding(&choice))
        .unwrap()
        .expr;
    let ops = decoded(&choice, code);
    for op in ops
        .iter()
        .filter(|o| matches!(o.op, Opcode::Jump | Opcode::JumpIfFalse))
    {
        let mut targets: Vec<u32> = ops.iter().map(|o| o.pc as u32).collect();
        targets.extend([code.len, u32::MAX]);
        for t in targets {
            let mut changed = choice.clone();
            let at = code.offset as usize + op.pc + 1;
            changed.code_mut()[at..at + 4].copy_from_slice(&t.to_le_bytes());
            if t as u64 == op.args[0] {
                assert_admitted(&changed, "original branch");
            } else {
                assert!(admitted(&changed).is_err(), "{:?} -> {t}", op.op);
                assert_refused(&changed, &format!("{:?} -> {t}", op.op));
            }
        }
    }
}

#[test]
fn host_refuses_invalid_axes_rotations_and_non_images() {
    let p = base();
    let rotate = binding(&p, BindingKind::Style, StyleId::Rotate as u16);
    for value in [
        "x 45deg",
        "y -45deg",
        "1 1 0 45deg",
        "0 0 0 45deg",
        "invalid",
        "NaN",
        "z Infinity",
    ] {
        let mut changed = p.clone();
        let body = literal(&mut changed, value);
        replace(&mut changed, rotate, &body);
        assert!(admitted(&changed).is_err(), "{value}");
        assert_refused(&changed, value);
        assert!(
            target("windows", &changed).is_err(),
            "target admitted {value}"
        );
    }

    for kind in [NodeType::View, NodeType::Text] {
        let mut changed = p.clone();
        changed.nodes.to_mut()[image_index(&p)].node_type = kind as u8;
        assert_refused(&changed, &format!("{kind:?}"));
        assert!(target("windows", &changed).is_err());
    }
    for &(line, _) in NON_IMAGES {
        assert_refused(&compile(line), line);
    }
}

#[test]
fn host_and_shared_painter_enforce_source_and_outline_bounds() {
    let p = base();
    let at_limit = icon_source(symbols::MAX_SOURCE_BYTES);
    assert_eq!(at_limit.len(), symbols::MAX_SOURCE_BYTES);
    assert_admitted(&with_source(&p, &format!("symbol:{at_limit}")), "at limit");

    let over = icon_source(symbols::MAX_SOURCE_BYTES + 1);
    for (value, expected) in [
        (over, symbols::Failure::SizeLimit),
        (
            "icon|user|0 0 24 24|not a path|user.svg".to_string(),
            symbols::Failure::InvalidOutline,
        ),
        (
            "no-such-symbol-at-all".to_string(),
            symbols::Failure::UnknownSymbol,
        ),
    ] {
        let changed = with_source(&p, &format!("symbol:{value}"));
        assert!(admitted(&changed).is_err());
        assert_refused(&changed, "malformed or oversized source");
        symbols::reset();
        assert_eq!(
            symbols::render(&value, 24, 24, 0., 0xff0000ff).err(),
            Some(expected)
        );
        let error = symbols::outline(&value).unwrap_err();
        assert!(admitted(&changed).unwrap_err().ends_with(&error), "{error}");
        if expected == symbols::Failure::SizeLimit {
            assert_eq!(error, "symbol source is too large");
        }
    }
}

#[test]
fn painter_keeps_shared_constants_and_existing_cache_policy() {
    assert_eq!(symbols::SET, exact_schema::SymbolSet::Fluent);
    assert_eq!(symbols::MAX_SOURCE_BYTES, 256 * 1024);
    assert_eq!(symbols::OUTLINE_BYTES, 2 * 1024 * 1024);
    assert_eq!(symbols::OUTLINES, 128);
    assert_eq!(symbols::PICTURES, 256);
    assert_eq!(symbols::PICTURE_BYTES, 4 * 1024 * 1024);
    assert_eq!(symbols::OUTLINE_WORK, 2_000_000);
    assert_eq!(symbols::PICTURE_WORK, 32_000_000);
    assert_eq!(symbols::FRAME_WORK, 16_000_000);

    symbols::reset();
    let first = symbols::render("pin", 24, 24, 90., 0xff0000ff).unwrap();
    let second = symbols::render("pin", 24, 24, 90., 0xff0000ff).unwrap();
    assert!(std::rc::Rc::ptr_eq(&first, &second));
    assert_eq!(symbols::stats().hits, 1);

    // The painter source itself re-exports the canonical definitions.
    let source = include_str!("../../linux/src/paint/symbols.rs");
    for export in [
        "pub use exact_vector::symbol::FLUENT_SET as SET;",
        "pub use exact_vector::symbol::MAX_SOURCE_BYTES;",
        "pub use exact_vector::symbol::OUTLINE_BYTES;",
        "exact_vector::symbol::fluent_outline(name)",
    ] {
        assert!(source.contains(export), "missing {export}");
    }
}
