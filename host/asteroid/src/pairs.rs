//! Original functional paired-app cases. A real Rust engine drives each
//! Contract; native QML toolkit parity remains a separate runtime gate.
use super::*;

const CASES: [(&str, &str); 11] = [
    (
        "hello",
        include_str!("../qt/pairs/contracts/hello.contract"),
    ),
    (
        "settings",
        include_str!("../qt/pairs/contracts/settings.contract"),
    ),
    (
        "alarm",
        include_str!("../qt/pairs/contracts/alarm.contract"),
    ),
    (
        "timer",
        include_str!("../qt/pairs/contracts/timer.contract"),
    ),
    (
        "music",
        include_str!("../qt/pairs/contracts/music.contract"),
    ),
    (
        "stopwatch",
        include_str!("../qt/pairs/contracts/stopwatch.contract"),
    ),
    (
        "weather",
        include_str!("../qt/pairs/contracts/weather.contract"),
    ),
    (
        "calculator",
        include_str!("../qt/pairs/contracts/calculator.contract"),
    ),
    (
        "calendar",
        include_str!("../qt/pairs/contracts/calendar.contract"),
    ),
    (
        "flashlight",
        include_str!("../qt/pairs/contracts/flashlight.contract"),
    ),
    (
        "weatherfetch",
        include_str!("../qt/pairs/contracts/weatherfetch.contract"),
    ),
];

fn regions() -> [(&'static str, WatchRegion); 3] {
    [
        ("round", WatchRegion::unobstructed(WatchViewport::default())),
        (
            "square",
            WatchRegion::unobstructed(WatchViewport::parse("240x240", "square").unwrap()),
        ),
        (
            "flat-tire",
            WatchRegion::unobstructed(WatchViewport::parse("320x290", "flat-tire:30").unwrap()),
        ),
    ]
}

fn boot(source: &str, region: WatchRegion) -> Result<WatchSession, String> {
    let plan = contract::compile(source).map_err(|e| format!("compile: {e:?}"))?;
    WatchSession::boot_safe(plan, "/", (), (), region, (40, 32))
}
fn target(session: &WatchSession, id: &str) -> NativeActionRow {
    let node = session
        .host()
        .find(id)
        .unwrap_or_else(|| panic!("missing id {id}"));
    session
        .native_actions()
        .rows
        .into_iter()
        .find(|r| r.target.node == node)
        .unwrap_or_else(|| panic!("missing native action {id}"))
}
// Test the exact Rust-side native projection and acknowledgement boundary.
// This synthetic acknowledgement exercises guards, not a QML frame swap.
fn fixture_acknowledge(session: &mut WatchSession) {
    let model = session.stage_native_list().unwrap();
    assert!(model
        .items
        .iter()
        .all(|row| !matches!(row, NativeListItem::Unsupported { .. })));
    session.acknowledge_native_list(model.scene).unwrap();
}
fn dispatch(session: &mut WatchSession, id: &str, request: NativeActionRequest) {
    fixture_acknowledge(session);
    let row = target(session, id);
    assert_eq!(
        session.native_action(row.target, request).unwrap(),
        NativeActionResult::Applied,
        "{id}"
    );
    fixture_acknowledge(session);
    session.frame_safe().unwrap();
}
fn press(session: &mut WatchSession, id: &str) {
    dispatch(session, id, NativeActionRequest::Press);
}
fn text(session: &WatchSession, id: &str, expected: &str) {
    assert_eq!(session.host().text(id).as_deref(), Some(expected), "{id}");
}
fn check(case: &str, s: &mut WatchSession) {
    match case {
        "hello" => text(s, "greeting", "Hello, watch!"),
        "settings" => {
            assert_eq!(target(s, "display").kind, NativeActionKind::Navigation);
            press(s, "display");
            assert_eq!(s.host().url(), "/display");
            assert_eq!(
                target(s, "awake").kind,
                NativeActionKind::Toggle { checked: false }
            );
            dispatch(s, "awake", NativeActionRequest::SetToggle(true));
            assert_eq!(
                target(s, "awake").kind,
                NativeActionKind::Toggle { checked: true }
            );
            press(s, "back");
            assert_eq!(s.host().url(), "/");
            press(s, "display");
            assert_eq!(
                target(s, "awake").kind,
                NativeActionKind::Toggle { checked: true }
            );
        }
        "alarm" => {
            text(s, "status", "Alarm off");
            dispatch(s, "armed", NativeActionRequest::SetToggle(true));
            text(s, "status", "Alarm enabled");
            dispatch(s, "armed", NativeActionRequest::SetToggle(false));
            text(s, "status", "Alarm off");
        }
        "timer" => {
            text(s, "remaining", "60s");
            press(s, "start");
            press(s, "pause");
            press(s, "reset");
            text(s, "remaining", "60s");
        }
        "stopwatch" => {
            text(s, "elapsed", "0s");
            press(s, "start");
            press(s, "stop");
            press(s, "reset");
            text(s, "elapsed", "0s");
        }
        "music" => {
            text(s, "track", "Track 1");
            press(s, "toggle");
            assert_eq!(target(s, "toggle").label, "Pause");
            press(s, "next");
            text(s, "track", "Track 2");
            press(s, "toggle");
            assert_eq!(target(s, "toggle").label, "Play");
        }
        "weather" => {
            text(s, "city", "Harbor");
            press(s, "location");
            text(s, "city", "Hill");
            text(s, "forecast", "9°C • Clear");
        }
        "calculator" => {
            press(s, "digit-2");
            press(s, "add");
            press(s, "digit-3");
            press(s, "equals");
            text(s, "value", "5");
            press(s, "clear");
            text(s, "value", "0");
        }
        "calendar" => {
            text(s, "date", "Day 15");
            press(s, "next");
            text(s, "date", "Day 16");
            press(s, "previous");
            text(s, "date", "Day 15");
        }
        "flashlight" => {
            press(s, "toggle");
            text(s, "status", "Preview on");
            press(s, "toggle");
            text(s, "status", "Preview off");
        }
        "weatherfetch" => {
            press(s, "next");
            text(s, "day", "Day 2");
            press(s, "switch");
            text(s, "location", "Hill");
            text(s, "day", "Day 1");
        }
        _ => unreachable!(),
    }
}

#[test]
fn reference_pairs_compile_reflow_and_accept_native_semantic_actions() {
    for (name, source) in CASES {
        for (shape, region) in regions() {
            let mut s = boot(source, region).unwrap_or_else(|e| panic!("{name}/{shape}: {e}"));
            assert!(
                s.native_actions()
                    .rows
                    .iter()
                    .all(|row| !matches!(row.kind, NativeActionKind::Unsupported { .. })),
                "{name}/{shape}"
            );
            assert!(
                s.native_list()
                    .items
                    .iter()
                    .all(|row| !matches!(row, NativeListItem::Unsupported { .. })),
                "{name}/{shape}"
            );
            assert!(
                s.native_list()
                    .items
                    .iter()
                    .any(|row| matches!(row, NativeListItem::Text { .. })),
                "{name}/{shape}"
            );
            check(name, &mut s);
        }
    }
}

#[test]
fn native_list_acknowledgement_gates_input_and_keeps_actual_order() {
    let mut s = boot(CASES[4].1, regions()[0].1.clone()).unwrap();
    let pending = s.stage_native_list().unwrap();
    assert!(matches!(&pending.items[0],NativeListItem::Text{label,..} if label=="Track 1"));
    assert_eq!(pending.items.len(), 3);
    let row = target(&s, "toggle");
    assert_eq!(
        s.native_action(row.target, NativeActionRequest::Press)
            .unwrap(),
        NativeActionResult::RejectedStale
    );
    let mut stale = pending.scene;
    stale.revision = stale.revision.wrapping_add(1);
    assert!(s.acknowledge_native_list(stale).is_err());
    assert!(s.frame().is_err());
    s.acknowledge_native_list(pending.scene).unwrap();
    assert_eq!(
        s.native_action(row.target, NativeActionRequest::Press)
            .unwrap(),
        NativeActionResult::Applied
    );
    let next = s.stage_native_list().unwrap();
    assert!(next
        .items
        .iter()
        .any(|item| matches!(item,NativeListItem::Action(row) if row.label=="Pause")));
    s.acknowledge_native_list(next.scene).unwrap();
}
#[test]
fn timer_and_stopwatch_run_on_lent_clock_and_disarm_when_paused() {
    use std::{cell::Cell, rc::Rc};
    for (case, label, start_v, tick_v, stop) in [
        ("timer", "remaining", "60s", "59s", "pause"),
        ("stopwatch", "elapsed", "0s", "1s", "stop"),
    ] {
        let source = CASES.iter().find(|(name, _)| *name == case).unwrap().1;
        let mut s = boot(source, regions()[0].1.clone()).unwrap();
        let clock = Rc::new(Cell::new(1000.0));
        let read = clock.clone();
        s.lend_clock(Box::new(move || read.get())).unwrap();
        assert_eq!(s.deadline(), None);
        text(&s, label, start_v);
        press(&mut s, "start");
        let due = s.deadline().expect("armed native deadline");
        clock.set(due);
        s.wake(due).unwrap();
        s.frame_safe().unwrap();
        text(&s, label, tick_v);
        press(&mut s, stop);
        assert_eq!(s.deadline(), None);
        press(&mut s, "reset");
        text(&s, label, start_v);
    }
}
#[test]
#[ignore = "explicit genuine CPU capture, not native QML; supply EXACT_ASTEROID_PAIRS_OUTPUT"]
fn capture_pairs() {
    use std::{fs, io::Write, path::PathBuf};
    let out = PathBuf::from(std::env::var_os("EXACT_ASTEROID_PAIRS_OUTPUT").unwrap());
    fs::create_dir_all(&out).unwrap();
    for (name, source) in CASES {
        for (shape, region) in regions() {
            let mut s = boot(source, region).unwrap_or_else(|e| panic!("{name}/{shape}: {e}"));
            for state in ["initial", "after-actions"] {
                if state == "after-actions" {
                    assert!(
                        s.native_list()
                            .items
                            .iter()
                            .all(|row| !matches!(row, NativeListItem::Unsupported { .. })),
                        "{name}/{shape}"
                    );
                    assert!(
                        s.native_list()
                            .items
                            .iter()
                            .any(|row| matches!(row, NativeListItem::Text { .. })),
                        "{name}/{shape}"
                    );
                    check(name, &mut s);
                }
                let f = s.frame_safe().unwrap();
                let mut file =
                    fs::File::create(out.join(format!("{name}-{shape}-{state}.ppm"))).unwrap();
                writeln!(file, "P6\n{} {}\n255", f.width, f.height).unwrap();
                for y in 0..f.height as i32 {
                    for x in 0..f.width as i32 {
                        let p = f.pixel(x, y).unwrap();
                        file.write_all(&[(p >> 16) as u8, (p >> 8) as u8, p as u8])
                            .unwrap();
                    }
                }
            }
        }
    }
}

#[test]
fn native_grid_retains_shared_key_geometry_and_validates_cells() {
    for (shape, region) in regions() {
        let mut s = boot(CASES[7].1, region).unwrap();
        let (model, rects) = s
            .stage_native_grid()
            .unwrap_or_else(|e| panic!("{shape}: {e}"));
        assert_eq!(model.items.len(), 17);
        assert_eq!(rects.len(), 17);
        assert!(rects.iter().skip(1).all(|r| r.w >= 40 && r.h >= 32));
        // Four columns and four distinct rows, rather than a flattened list.
        for row in rects[1..].chunks_exact(4) {
            assert!(row
                .windows(2)
                .all(|pair| pair[0].y == pair[1].y && pair[0].x + pair[0].w <= pair[1].x));
        }
        assert!(rects[1..]
            .chunks_exact(4)
            .map(|row| row[0].y)
            .collect::<Vec<_>>()
            .windows(2)
            .all(|ys| ys[0] < ys[1]));
        let target = target(&s, "digit-2");
        assert_eq!(
            s.native_action(target.target, NativeActionRequest::Press)
                .unwrap(),
            NativeActionResult::RejectedStale
        );
        s.acknowledge_native_list(model.scene).unwrap();
        press(&mut s, "digit-8");
        press(&mut s, "divide");
        press(&mut s, "digit-2");
        press(&mut s, "equals");
        text(&s, "value", "4");
        press(&mut s, "multiply");
        press(&mut s, "digit-3");
        press(&mut s, "equals");
        text(&s, "value", "12");
        press(&mut s, "subtract");
        press(&mut s, "digit-9");
        press(&mut s, "equals");
        text(&s, "value", "3");
        press(&mut s, "divide");
        press(&mut s, "digit-0");
        press(&mut s, "equals");
        text(&s, "value", "Error");
        press(&mut s, "clear");
        text(&s, "value", "0");
    }
    let mut not_grid = boot(CASES[2].1, regions()[1].1.clone()).unwrap();
    assert!(not_grid.stage_native_grid().is_err());
    assert!(
        not_grid.stage_native_list().is_ok(),
        "refusal must not leave a pending frame"
    );
}
