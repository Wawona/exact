//! Bounded symbol caches, bounded raster work, visible failures and
//! admission against the actual bytecode.
use display::paint::{paint, symbols, symbols::Failure};
use exact_core_plan::vocab::{NodeType, PropId, StyleId};
use exact_plan::{BindingKind, Code, Opcode, Plan};
use exact_windows::{Display, Frame, Input::*, Program};
use std::time::Instant;

const RED: u32 = 0xff00_00ff;

fn show(frame: Frame, _: (u32, u32)) -> Result<Frame, String> {
    Ok(frame)
}

fn app(lines: &str) -> String {
    format!(
        "component App:\n  state chosen = \"\"\n  state angle = 0\n  view:\n    column align-items=\"flex-start\" background-color=\"#ffffff\" width=\"100%\" height=\"100%\":\n{}",
        lines
            .lines()
            .map(|l| format!("      {l}\n"))
            .collect::<String>()
    )
}

fn compile(lines: &str) -> Plan {
    contract::compile(&app(lines)).unwrap_or_else(|e| panic!("{lines}: {e:?}"))
}

fn ink(frame: &Frame) -> usize {
    frame
        .pixels
        .iter()
        .filter(|&&p| p != frame.pixels[0])
        .count()
}

fn icon(i: usize, points: usize) -> String {
    let mut d = String::from("M0 0");
    for n in 1..points {
        let y = if n % 2 == 0 { 0 } else { 24 };
        d.push_str(&format!("L{} {y}", (n * 7 + i) % 24 + 1));
    }
    d.push('Z');
    format!("icon|custom{i}|0 0 24 24|{d}|custom.svg")
}

fn bounded() {
    let s = symbols::stats();
    assert!(s.outlines <= symbols::OUTLINES, "{s:?}");
    assert!(s.pictures <= symbols::PICTURES, "{s:?}");
    assert!(s.outline_bytes <= symbols::OUTLINE_BYTES, "{s:?}");
    assert!(s.picture_bytes <= symbols::PICTURE_BYTES, "{s:?}");
    assert!(s.outline_work <= symbols::OUTLINE_WORK, "{s:?}");
    assert!(s.picture_work <= symbols::PICTURE_WORK, "{s:?}");
}

#[test]
fn logical_sizes_at_three_dpis_are_measured_through_the_display() {
    for pt in [12u32, 24, 48] {
        for dpi in [96u32, 144, 192] {
            symbols::reset();
            let plan = compile(&format!(
                "image \"symbol:pin\" width={pt} height={pt} color=\"#ff0000\" flex-shrink=0"
            ));
            let mut d = Display::boot(plan, (320 * dpi / 96, 240 * dpi / 96), dpi).unwrap();
            let start = Instant::now();
            d.dispatch(Expose, show).unwrap();
            let cold = start.elapsed();
            let first = symbols::stats();
            let painted = d.host.presented().unwrap();
            assert_eq!(painted.symbols.painted, 1);
            assert_eq!(painted.symbols.scaled, 0);
            assert!(painted.symbols.check().is_ok());
            let pixels = pt * dpi / 96;
            assert!(ink(&painted.frame) > 0);
            let frame_work = painted.symbols.work;

            symbols::reset();
            let start = Instant::now();
            let p = symbols::render("pin", pixels, pixels, 0., RED).unwrap();
            let raster = start.elapsed();
            let fresh = symbols::stats();
            let start = Instant::now();
            for _ in 0..100 {
                std::hint::black_box(symbols::render("pin", pixels, pixels, 0., RED).unwrap());
            }
            let warm = start.elapsed() / 100;
            assert_eq!((p.width, p.height), (pixels, pixels));
            symbols::reset();
            let a = symbols::render("pin", pixels, pixels, 0., RED).unwrap();
            let b = symbols::render("pin", pixels, pixels, 0., RED).unwrap();
            assert!(std::rc::Rc::ptr_eq(&a, &b));
            println!(
                "MEASURE pt={pt} dpi={dpi} px={pixels} first_frame_us={} raster_us={} warm_ns={} raster_work={} first_frame_work={} picture_bytes={} outline_bytes={} cached_work={}",
                cold.as_micros(),
                raster.as_micros(),
                warm.as_nanos(),
                fresh.picture_work,
                frame_work,
                fresh.picture_bytes,
                fresh.outline_bytes,
                first.picture_work + first.outline_work,
            );
            bounded();
        }
    }
}

#[test]
fn large_symbols_share_bounded_rasters_and_reach_the_frame() {
    symbols::reset();
    let a = symbols::render("circle", 512, 512, 0., RED).unwrap();
    let b = symbols::render("circle", 1024, 1024, 0., RED).unwrap();
    let c = symbols::render("circle", 8192, 8192, 0., RED).unwrap();
    assert_eq!((a.width, a.height), (128, 128));
    assert!(std::rc::Rc::ptr_eq(&a, &b) && std::rc::Rc::ptr_eq(&a, &c));
    let wide = symbols::render("circle", 1024, 512, 0., RED).unwrap();
    assert_eq!((wide.width, wide.height), (128, 64));

    let d = Display::boot(
        compile("image \"symbol:circle\" width=400 height=400 color=\"#ff0000\" flex-shrink=0"),
        (480, 480),
        96,
    );
    let mut d = d.unwrap();
    d.dispatch(Expose, show).unwrap();
    let painted = d.host.presented().unwrap();
    assert_eq!((painted.symbols.painted, painted.symbols.scaled), (1, 1));
    let edge = painted.frame.pixel(200, 200 - 200 + 40).unwrap();
    assert_ne!(
        edge,
        painted.frame.pixel(0, 0).unwrap(),
        "scaled circle lost its ring"
    );
    let small = symbols::render("circle", 128, 128, 0., 0x0000_ffff).unwrap();
    assert!(small.pixels.iter().any(|&p| p & 255 != 0));
    bounded();
}

#[test]
fn adversarial_outlines_and_sizes_have_bounded_work() {
    symbols::reset();
    let complex = icon(0, 4000);
    let o = symbols::outline(&complex).unwrap();
    for (w, h) in [(24, 24), (128, 128), (1024, 1024), (8192, 1), (1, 8192)] {
        symbols::reset();
        let start = Instant::now();
        let result = symbols::render(&complex, w, h, 37., RED);
        let s = symbols::stats();
        assert!(s.work <= 2_100_000, "{w}x{h}: {s:?}");
        match result {
            Ok(p) => {
                assert!(p.width <= 128 && p.height <= 128);
                println!(
                    "ADVERSARIAL {w}x{h} rendered={}x{} work={} us={}",
                    p.width,
                    p.height,
                    s.work,
                    start.elapsed().as_micros()
                );
            }
            Err(e) => {
                assert_eq!(e, Failure::WorkLimit);
                println!("ADVERSARIAL {w}x{h} failure={e:?} work={}", s.work);
            }
        }
        bounded();
    }
    let mut used = 0;
    let e = o.raster(128, 128, 0., 10, &mut used).unwrap_err();
    assert!(e.limit);
    assert!(used <= 10);
    let e = o.raster(0, 4, 0., u64::MAX, &mut used).unwrap_err();
    assert!(!e.limit);

    symbols::reset();
    assert_eq!(
        symbols::render("no-such-symbol", 16, 16, 0., RED).unwrap_err(),
        Failure::UnknownSymbol
    );
    for (w, h) in [(8193, 16), (16, 8193), (u32::MAX, u32::MAX)] {
        assert_eq!(
            symbols::render("pin", w, h, 0., RED).unwrap_err(),
            Failure::SizeLimit
        );
    }
    assert_eq!(
        symbols::render("pin", 0, 16, 0., RED).unwrap_err(),
        Failure::EmptyBox
    );
    for angle in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert_eq!(
            symbols::render("pin", 16, 16, angle, RED).unwrap_err(),
            Failure::InvalidRotation
        );
    }
    let huge = "x".repeat(symbols::MAX_SOURCE_BYTES + 1);
    assert_eq!(
        symbols::render(&huge, 16, 16, 0., RED).unwrap_err(),
        Failure::SizeLimit
    );
    let bad = "icon|bad|0 0 24 24|not a path|bad.svg";
    assert_eq!(
        symbols::render(bad, 16, 16, 0., RED).unwrap_err(),
        Failure::InvalidOutline
    );
    let too_many = icon(0, 17000);
    assert_eq!(
        symbols::render(&too_many, 16, 16, 0., RED).unwrap_err(),
        Failure::SizeLimit
    );
    let user = "icon|user|0 0 24 24|evenodd:M2 2H10V22H2Z;M12 2H22V22H12Z|user.svg";
    let user_second = "icon|user|0 0 24 24|M2 2H10V22H2Z;M12 2H22V22H12Z|user.svg";
    for name in [user, user_second] {
        let p = symbols::render(name, 24, 24, 0., RED).unwrap();
        assert_eq!(p.pixels[6 * 24 + 6], RED);
        assert_eq!(p.pixels[6 * 24 + 16], RED);
        assert_eq!(p.pixels[12 * 24 + 11] & 255, 0);
    }
    bounded();
}

#[test]
fn churn_evicts_by_bytes_and_work_and_keeps_live_pictures() {
    symbols::reset();
    let held = symbols::render("circle", 128, 128, 0., RED).unwrap();
    let pixels = held.pixels.clone();
    let mut max_picture_bytes = 0;
    let mut max_picture_work = 0;
    for i in 0..240u32 {
        symbols::render("circle", 128, 128, 0., (i << 8) | 255).unwrap();
        let s = symbols::stats();
        max_picture_bytes = max_picture_bytes.max(s.picture_bytes);
        max_picture_work = max_picture_work.max(s.picture_work);
        bounded();
    }
    let s = symbols::stats();
    assert!(s.pictures < 240, "{s:?}");
    assert!(s.evictions > 0, "{s:?}");
    assert_eq!(held.pixels, pixels);

    symbols::reset();
    for i in 0..180 {
        let name = icon(i, 1200);
        // Resolution alone fills the outline cache; use a one pixel render.
        let _ = symbols::render(&name, 1, 1, 0., RED);
        bounded();
    }
    let o = symbols::stats();
    assert!(o.evictions > 0, "{o:?}");
    assert!(o.outlines < 180);
    for i in 0..200 {
        symbols::render(&format!("unknown-{i}"), 8, 8, 0., RED).unwrap_err();
    }
    bounded();
    println!(
        "CHURN max_picture_bytes={max_picture_bytes} max_picture_work={max_picture_work} picture_entries={} picture_evictions={} outline_entries={} outline_bytes={} outline_work={} outline_evictions={}",
        s.pictures,
        s.evictions,
        o.outlines,
        o.outline_bytes,
        o.outline_work,
        o.evictions
    );
}

#[test]
fn painter_reports_success_unknown_size_and_frame_work_failures() {
    symbols::reset();
    let mut d = Display::boot(
        compile("image \"symbol:pin\" width=24 height=24 color=\"#ff0000\" flex-shrink=0 testId=\"icon\""),
        (160, 120),
        96,
    )
    .unwrap();
    d.dispatch(Expose, show).unwrap();
    let node = d.host.find("icon").unwrap();
    let ok = d.host.stage();
    assert_eq!(ok.symbols.painted, 1);
    assert_eq!(ok.symbols.failed, 0);
    assert!(ok.symbols.check().is_ok());

    let mut companion = d.host.companion().clone();
    companion.nodes.get_mut(&node).unwrap().image_source = Some("symbol:no-such-symbol".into());
    let unknown = paint(&display::paint::View {
        companion: &companion,
        ..d.host.view()
    });
    assert_eq!(unknown.symbols.painted, 0);
    assert_eq!(unknown.symbols.failed, 1);
    assert_eq!(
        unknown.symbols.failure,
        Some((node, Failure::UnknownSymbol))
    );
    assert!(unknown
        .symbols
        .check()
        .unwrap_err()
        .contains("unknown portable symbol"));

    companion.nodes.get_mut(&node).unwrap().image_source = Some("symbol:pin".into());
    companion.nodes.get_mut(&node).unwrap().image_rotation = Some(f32::NAN);
    let invalid = paint(&display::paint::View {
        companion: &companion,
        ..d.host.view()
    });
    assert_eq!(
        invalid.symbols.failure,
        Some((node, Failure::InvalidRotation))
    );

    let mut oversized = Display::boot(
        compile("image \"symbol:pin\" width=9000 height=24 color=\"#ff0000\" flex-shrink=0 testId=\"icon\""),
        (160, 120),
        96,
    )
    .unwrap();
    let mut shown = false;
    let e = oversized
        .dispatch(Expose, |f, _| {
            shown = true;
            Ok(f)
        })
        .unwrap_err();
    assert!(!shown, "a failed symbol frame was presented");
    assert!(e.contains("symbol exceeds the size limit"), "{e}");
    assert!(oversized.host.presented().is_none());
    assert_eq!(
        oversized.host.stage().symbols.failure.map(|f| f.1),
        Some(Failure::SizeLimit)
    );

    // Many distinct complex symbols exhaust one frame's shared budget.
    symbols::reset();
    let lines: String = (0..24)
        .map(|i| {
            format!(
                "image \"symbol:{}\" width=128 height=128 color=\"#ff0000\" flex-shrink=0\n",
                icon(i, 600)
            )
        })
        .collect();
    let lines =
        format!("image \"symbol:pin\" width=24 height=24 color=\"#ff0000\" flex-shrink=0\n{lines}");
    let mut many = Display::boot(compile(&lines), (160, 3000), 96).unwrap();
    symbols::reset();
    let frame = many.host.stage();
    // Count the work actually performed, independently of the frame's report.
    let actual = symbols::stats().work;
    assert!(
        actual <= symbols::FRAME_WORK,
        "frame performed {actual} work units"
    );
    println!(
        "FRAME work={} painted={} scaled={} failed={} failure={:?}",
        frame.symbols.work,
        frame.symbols.painted,
        frame.symbols.scaled,
        frame.symbols.failed,
        frame.symbols.failure
    );
    assert!(frame.symbols.work <= symbols::FRAME_WORK);
    assert!(frame.symbols.painted > 0);
    assert_eq!(frame.symbols.failure.map(|f| f.1), Some(Failure::WorkLimit));
    assert!(many.dispatch(Expose, show).is_err());
    bounded();
}

fn image_index(plan: &Plan) -> usize {
    plan.nodes
        .iter()
        .position(|n| n.node_type == NodeType::Image as u8)
        .unwrap()
}

fn source(plan: &Plan) -> Code {
    let n = plan.nodes.get(image_index(plan)).unwrap();
    n.bindings
        .iter()
        .map(|id| plan.binding(id))
        .find(|b| b.kind == BindingKind::Prop && b.id == PropId::ImageSource as u16)
        .unwrap()
        .expr
}

fn admission(plan: &Plan) -> Result<(), String> {
    exact_windows::symbols::admit(plan, &plan.nodes.get(image_index(plan)).unwrap())
}

fn decoded(plan: &Plan, code: Code) -> Vec<exact_plan::bytecode::Instruction> {
    exact_plan::bytecode::instructions(&plan.code_at(code))
        .collect::<Result<Vec<_>, _>>()
        .unwrap()
}

#[test]
fn conditional_admission_checks_both_actual_jump_destinations() {
    let plan = compile(
        "image (chosen == \"\" ? \"symbol:pin\" : \"symbol:pin-slash\") width=24 height=24",
    );
    let code = source(&plan);
    let ops = decoded(&plan, code);
    admission(&plan).unwrap();
    let n = ops.len();
    let branch = n - 5;
    let jump = n - 3;
    assert_eq!(ops[branch].op, Opcode::JumpIfFalse);
    assert_eq!(ops[jump].op, Opcode::Jump);
    let mut checked = 0;
    for at in [branch, jump] {
        let expected = if at == branch {
            ops[n - 2].pc
        } else {
            ops[n - 1].pc
        };
        let mut targets: Vec<u32> = ops.iter().map(|o| o.pc as u32).collect();
        targets.extend([ops[at].pc as u32 + 1, code.len, u32::MAX]);
        for target in targets {
            let mut changed = plan.clone();
            let at_byte = code.offset as usize + ops[at].pc + 1;
            changed.code_mut()[at_byte..at_byte + 4].copy_from_slice(&target.to_le_bytes());
            if target as usize == expected {
                admission(&changed).unwrap();
            } else {
                assert!(
                    admission(&changed).is_err(),
                    "admitted jump {at} -> {target}"
                );
                assert!(Program::admit(changed.clone(), "/").is_err());
                checked += 1;
            }
        }
    }
    assert!(checked > 10);
    // The general validator permits a forward jump over a literal to Return;
    // it therefore cannot stand in for the symbol-specific destination proof.
    let mut changed = plan.clone();
    let at_byte = code.offset as usize + ops[branch].pc + 1;
    changed.code_mut()[at_byte..at_byte + 4].copy_from_slice(&(ops[n - 1].pc as u32).to_le_bytes());
    changed.check_code(code).unwrap();
    assert!(admission(&changed).is_err());

    // A conditional instruction in the prefix is another control-flow path.
    let mut changed = plan.clone();
    let at_byte = code.offset as usize;
    changed.code_mut()[at_byte] = Opcode::Return as u8;
    assert!(admission(&changed).is_err());
}

#[test]
fn numeric_rotation_is_the_finite_actual_value_and_dynamic_cases_refuse() {
    for value in [0, 45, -90, 360] {
        let initial = compile("image \"symbol:pin\" width=24 height=24 rotate=45 testId=\"icon\"");
        let rows: Vec<usize> = initial
            .bindings
            .iter()
            .enumerate()
            .filter(|(_, b)| {
                b.kind == BindingKind::Style
                    && (b.id == StyleId::Rotate as u16 || b.id == StyleId::RotateAxis as u16)
            })
            .map(|(i, _)| i)
            .collect();
        let set = |v: f64| {
            let mut p = initial.clone();
            let mut body = vec![Opcode::Number as u8];
            body.extend(v.to_le_bytes());
            body.push(Opcode::Return as u8);
            let offset = p.code_len() as u32;
            p.code_mut().extend(&body);
            for &i in &rows {
                let old = p.bindings.iter().nth(i).unwrap().expr;
                if decoded(&p, old)
                    .first()
                    .is_some_and(|o| o.op == Opcode::Number)
                {
                    p.bindings.to_mut()[i].expr = Code {
                        offset,
                        len: body.len() as u32,
                    };
                }
            }
            p
        };
        if value == 0 {
            for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 1e100, -1e100] {
                let p = set(bad);
                assert!(admission(&p).is_err(), "admitted rotation {bad}");
                assert!(!exact_windows::symbols::turns_only_symbols(&p));
                assert!(Program::admit(p, "/").is_err());
            }
        }
        let p = set(value as f64);
        admission(&p).unwrap();
        assert!(exact_windows::symbols::turns_only_symbols(&p));
        let mut d = Display::boot(p, (80, 80), 96).unwrap();
        d.dispatch(Expose, show).unwrap();
        let node = d.host.find("icon").unwrap();
        let actual = d
            .host
            .companion()
            .nodes
            .get(&node)
            .unwrap()
            .image_rotation
            .unwrap_or(0.);
        assert_eq!(actual, value as f32);
    }
    for line in [
        "image chosen width=24 height=24",
        "image (chosen == \"\" ? \"symbol:pin\" : chosen) width=24 height=24",
        "image \"symbol:no-such-symbol-at-all\" width=24 height=24",
        "image (chosen == \"\" ? \"symbol:no-such-symbol-at-all\" : \"symbol:pin\") width=24 height=24",
        "image \"symbol:pin\" width=24 height=24 rotate=angle",
        "image \"symbol:pin\" width=24 height=24 rotate=\"x 45deg\"",
    ] {
        match contract::compile(&app(line)) {
            Ok(p) => {
                assert!(admission(&p).is_err(), "admitted {line}");
                assert!(Program::admit(p, "/").is_err(), "program admitted {line}");
            }
            Err(_) => println!("compiler refused: {line}"),
        }
    }
}

#[test]
fn byte_budget_and_work_budget_each_evict_independently() {
    symbols::reset();
    let square = "icon|square|0 0 24 24|M2 2H22V22H2Z|square.svg";
    for i in 0..100u32 {
        symbols::render(square, 128, 128, 0., (i << 8) | 255).unwrap();
        bounded();
    }
    let bytes = symbols::stats();
    println!("BYTE CHURN {bytes:?}");
    assert!(bytes.evictions > 0);
    assert!(bytes.picture_bytes > symbols::PICTURE_BYTES - 100_000);
    assert!(bytes.picture_work < symbols::PICTURE_WORK);

    symbols::reset();
    let complex = icon(1, 600);
    for i in 0..200u32 {
        let _ = symbols::render(&complex, 32, 24, i as f32, RED);
        bounded();
    }
    let work = symbols::stats();
    println!("WORK CHURN {work:?}");
    assert!(work.pictures < symbols::PICTURES);
    assert!(work.picture_bytes < symbols::PICTURE_BYTES);
    assert!(work.evictions > 0);
    assert!(work.picture_work > symbols::PICTURE_WORK / 2);
}

#[test]
fn every_portable_symbol_renders_and_recognized_aliases_are_preserved() {
    symbols::reset();
    let mut max = 0;
    for name in exact_schema::SYMBOL_ROLES {
        let before = symbols::stats().work;
        let p = symbols::render(name, 96, 96, 30., RED).unwrap_or_else(|e| panic!("{name}: {e:?}"));
        assert_eq!((p.width, p.height), (96, 96), "{name} lost detail");
        assert!(p.pixels.iter().any(|&px| px & 255 != 0), "{name} is blank");
        max = max.max(symbols::stats().work - before);
        bounded();
    }
    let alias = symbols::render("sf/chevron.backward", 24, 24, 0., RED).unwrap();
    let back = symbols::render("back", 24, 24, 0., RED).unwrap();
    assert_eq!(alias.pixels, back.pixels);
    let p =
        compile("image \"symbol:icon|user|0 0 24 24|M2 2H22V22H2Z|user.svg\" width=24 height=24");
    admission(&p).unwrap();
    println!(
        "TABLE symbols={} max_work_at_96={max}",
        exact_schema::SYMBOL_ROLES.len()
    );
}
