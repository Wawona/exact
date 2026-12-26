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

type PairSession = WatchSession<WatchBandCalls<()>>;
fn boot(source: &str, region: WatchRegion) -> Result<PairSession, String> {
    let plan = contract::compile(source).map_err(|e| format!("compile: {e:?}"))?;
    WatchSession::boot_banded(plan, "/", (), (), region, (40, 32))
}
fn target(session: &PairSession, id: &str) -> NativeActionRow {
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
fn fixture_acknowledge(session: &mut PairSession) {
    let model = session.stage_native_list().unwrap();
    assert!(
        model
            .items
            .iter()
            .all(|row| !matches!(row, NativeListItem::Unsupported { .. }))
    );
    session.acknowledge_native_list(model.scene).unwrap();
}
fn dispatch(session: &mut PairSession, id: &str, request: NativeActionRequest) {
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
fn press(session: &mut PairSession, id: &str) {
    dispatch(session, id, NativeActionRequest::Press);
}
fn calculator_edit(session: &mut PairSession, id: &str) {
    if session.host().find(id).is_none() {
        press(session, "edit");
    }
    press(session, id);
}
fn text(session: &PairSession, id: &str, expected: &str) {
    assert_eq!(session.host().text(id).as_deref(), Some(expected), "{id}");
}
fn check(case: &str, s: &mut PairSession) {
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
            text(s, "elapsed", "00"); text(s, "elapsed-fraction", "0");
            press(s, "start");
            press(s, "stop");
            press(s, "reset");
            text(s, "elapsed", "00"); text(s, "elapsed-fraction", "0");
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
            calculator_edit(s, "clear");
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
                name == "calculator"
                    || (name == "stopwatch" && s.native_list().items.iter().any(|row| matches!(row, NativeListItem::Action(action) if action.label == "Start")))
                    || s.native_list()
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
    assert!(
        next.items
            .iter()
            .any(|item| matches!(item,NativeListItem::Action(row) if row.label=="Pause"))
    );
    s.acknowledge_native_list(next.scene).unwrap();
}
#[test]
fn timer_and_stopwatch_run_on_lent_clock_and_disarm_when_paused() {
    use std::{cell::Cell, rc::Rc};
    for (case, label, start_v, tick_v, stop) in [
        ("timer", "remaining", "60s", "59s", "pause"),
        ("stopwatch", "elapsed-fraction", "0", "1", "stop"),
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
fn stopwatch_uses_actual_monotonic_delta_and_disarms_when_paused() {
    use std::{cell::Cell, rc::Rc};
    let mut s = boot(CASES[5].1, regions()[0].1.clone()).unwrap();
    let time = Rc::new(Cell::new(1000.));
    let read = time.clone();
    s.lend_clock(Box::new(move || read.get())).unwrap();
    press(&mut s,"start");
    assert!(s.host().find("reset").is_none());
    let due = s.deadline().unwrap();
    time.set(due + 350.);
    s.wake(time.get()).unwrap();
    s.frame_safe().unwrap();
    text(&s,"elapsed","00"); text(&s,"elapsed-fraction","4");
    press(&mut s,"stop");
    assert!(s.host().find("reset").is_some());
    assert_eq!(s.deadline(),None);
    time.set(time.get()+1000.);
    text(&s,"elapsed","00"); text(&s,"elapsed-fraction","4");
    press(&mut s,"start");
    let resumed = s.deadline().unwrap();
    time.set(resumed + 50.);
    s.wake(time.get()).unwrap();
    s.frame_safe().unwrap();
    text(&s,"elapsed","00"); text(&s,"elapsed-fraction","6");
    press(&mut s,"stop");
    press(&mut s,"reset");
    text(&s,"elapsed","00"); text(&s,"elapsed-fraction","0");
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
                        name == "calculator"
                            || (name == "stopwatch" && s.native_list().items.iter().any(|row| matches!(row, NativeListItem::Action(action) if action.label == "Start")))
                            || s.native_list()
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

fn grid_press(session: &mut PairSession, id: &str) {
    let (model, _) = session.stage_native_grid().unwrap();
    session.acknowledge_native_list(model.scene).unwrap();
    let row = target(session, id);
    assert_eq!(
        session
            .native_action(row.target, NativeActionRequest::Press)
            .unwrap(),
        NativeActionResult::Applied,
        "{id}"
    );
    let (model, _) = session.stage_native_grid().unwrap();
    session.acknowledge_native_list(model.scene).unwrap();
    session.frame_safe().unwrap();
}
fn grid_calculator_edit(session: &mut PairSession, id: &str) {
    if session.host().find(id).is_none() {
        grid_press(session, "edit");
    }
    grid_press(session, id);
}

fn calculator_regions() -> Vec<(&'static str, WatchRegion)> {
    let mut all = regions().to_vec();
    for (name, size, shape) in [
        ("sdk-square-320", "320x320", "square"),
        ("sdk-round-400", "400x400", "round"),
        ("sdk-flat-20", "320x300", "flat-tire:20"),
        ("sdk-flat-30", "360x330", "flat-tire:30"),
        ("sdk-rectangle", "320x360", "rectangle"),
        ("synthetic-rounded-rectangle", "320x360", "rounded:32"),
    ] {
        all.push((name, WatchRegion::unobstructed(WatchViewport::parse(size, shape).unwrap())));
    }
    all
}

#[test]
fn native_grid_retains_shared_key_geometry_and_validates_cells() {
    for (shape, region) in calculator_regions() {
        let mut s = boot(CASES[7].1, region).unwrap();
        let (model, rects) = s
            .stage_native_grid()
            .unwrap_or_else(|e| panic!("{shape}: {e}"));
        let wide = s.host().find("decimal").is_some();
        if shape == "square" {
            assert!(wide);
            assert_eq!(
                rects[0],
                Rect {
                    x: 0,
                    y: 0,
                    w: 240,
                    h: 60
                }
            );
            // Compare measured stock reference coordinates recorded in 007.
            for (index, x, y) in [(1, 22, 83), (13, 120, 174), (15, 218, 174)] {
                let r = rects[index];
                assert!(
                    (r.x + r.w / 2 - x).abs() <= 1 && (r.y + r.h / 2 - y).abs() <= 1,
                    "{index}: {r:?}"
                );
            }
        }
        if shape == "round" {
            assert!(wide);
        }
        assert_eq!(model.items.len(), if wide { 19 } else { 17 });
        assert_eq!(rects.len(), model.items.len());
        assert!(rects.iter().skip(1).all(|r| r.w >= 40 && r.h >= 32));
        // Five columns in an ample safe viewport; a compact four-column
        // keypad otherwise. Last row intentionally has two unused corners.
        let columns = if wide { 5 } else { 4 };
        for row in rects[1..].chunks_exact(columns) {
            assert!(
                row.windows(2)
                    .all(|pair| pair[0].y == pair[1].y && pair[0].x + pair[0].w <= pair[1].x)
            );
        }
        assert!(
            rects[1..]
                .chunks_exact(columns)
                .map(|row| row[0].y)
                .collect::<Vec<_>>()
                .windows(2)
                .all(|ys| ys[0] < ys[1])
        );
        let target = target(&s, "digit-2");
        assert_eq!(
            s.native_action(target.target, NativeActionRequest::Press)
                .unwrap(),
            NativeActionResult::RejectedStale
        );
        s.acknowledge_native_list(model.scene).unwrap();
        grid_press(&mut s, "digit-8");
        grid_press(&mut s, "divide");
        grid_press(&mut s, "digit-2");
        grid_press(&mut s, "equals");
        text(&s, "value", "4");
        grid_press(&mut s, "multiply");
        grid_press(&mut s, "digit-3");
        grid_press(&mut s, "equals");
        text(&s, "value", "12");
        grid_press(&mut s, "subtract");
        grid_press(&mut s, "digit-9");
        grid_press(&mut s, "equals");
        text(&s, "value", "3");
        grid_press(&mut s, "divide");
        grid_press(&mut s, "digit-0");
        grid_press(&mut s, "equals");
        text(&s, "value", "Error");
        if !wide {
            grid_press(&mut s, "edit");
            let (edit_model, edit_rects) = s.stage_native_grid().unwrap();
            assert_eq!(edit_model.items.len(), 5);
            assert!(edit_rects[1..].iter().all(|r| r.w >= 80 && r.h >= 64));
            s.acknowledge_native_list(edit_model.scene).unwrap();
            grid_press(&mut s, "done");
        }
        grid_calculator_edit(&mut s, "clear");
        text(&s, "value", "0");
        grid_press(&mut s, "digit-7");
        grid_calculator_edit(&mut s, "decimal");
        grid_press(&mut s, "digit-5");
        text(&s, "value", "7.5");
        grid_calculator_edit(&mut s, "backspace");
        grid_press(&mut s, "digit-2");
        grid_press(&mut s, "sign");
        text(&s, "value", "-7.2");
        grid_press(&mut s, "add");
        grid_press(&mut s, "digit-2");
        grid_press(&mut s, "equals");
        text(&s, "value", "-5.2");
    }
    let mut not_grid = boot(CASES[2].1, regions()[1].1.clone()).unwrap();
    assert!(not_grid.stage_native_grid().is_err());
    assert!(
        not_grid.stage_native_list().is_ok(),
        "refusal must not leave a pending frame"
    );
}

#[test]
fn native_stopwatch_center_and_pause_only_reset_fit_each_watch_region() {
    for (profile,region) in calculator_regions() {
        let (width,height)=region.viewport().size();
        let mut s=boot(CASES[5].1,region).unwrap_or_else(|e|panic!("{profile}: {e}"));
        let (model,rects,_,runs)=s.stage_native_grid_scene().unwrap_or_else(|e|panic!("{profile}: {e}"));
        assert_eq!(model.items.len(),1);
        let NativeListItem::Action(action)=&model.items[0] else {panic!("center readout is not one action")};
        let pieces=&runs[&action.target.node];
        assert_eq!(pieces.iter().map(|r|r.text.as_str()).collect::<Vec<_>>(),vec!["00","s","0"]);
        assert!(pieces[0].font_size.unwrap()>pieces[2].font_size.unwrap());
        assert!(pieces[2].font_size.unwrap()>pieces[1].font_size.unwrap());
        assert_eq!(pieces[2].ink,Some(0xccccf3ff));
        assert!(pieces.iter().all(|r|r.rect.intersect(rects[0])==r.rect));
        assert!((rects[0].x+rects[0].w/2-width as i32/2).abs()<=1);
        assert!((rects[0].y+rects[0].h/2-height as i32/2).abs()<=16);
        s.acknowledge_native_list(model.scene).unwrap();
        grid_press(&mut s,"start");
        assert!(s.host().find("reset").is_none());
        grid_press(&mut s,"stop");
        assert!(s.host().find("reset").is_some());
        let (paused,rects)=s.stage_native_grid().unwrap();
        assert_eq!(paused.items.len(),2);
        assert!(rects[0].y+rects[0].h<=rects[1].y);
        assert!(rects[1].w>=40 && rects[1].h>=32);
        s.acknowledge_native_list(paused.scene).unwrap();
        grid_press(&mut s,"reset");
        assert!(s.host().find("reset").is_none());
        text(&s,"elapsed","00"); text(&s,"elapsed-fraction","0");
    }
}

#[test]
fn calculator_profile_reflow_preserves_editable_number() {
    let square = regions()[1].1.clone();
    let round = regions()[0].1.clone();
    let mut s = boot(CASES[7].1, square.clone()).unwrap();
    grid_press(&mut s, "digit-7");
    grid_calculator_edit(&mut s, "decimal");
    grid_press(&mut s, "digit-5");
    s.resize_safe(round, (40, 32)).unwrap();
    assert!(s.host().find("decimal").is_some());
    text(&s, "value", "7.5");
    // Same logical dimensions, different physical silhouette. The layout
    // source must invalidate even if the resource argument list is identical.
    let (model, rects, backgrounds) = s.stage_native_grid_with_paint().unwrap();
    assert!(rects[0].w < 240 && rects[0].y > 0);
    assert_eq!(model.items.len(), 19);
    assert!(backgrounds.iter().any(|(r, color)| r.x == 0 && r.y == 0
        && r.w == 240 && r.h == rects[0].y + rects[0].h && *color == 0x122917ff));
    s.acknowledge_native_list(model.scene).unwrap();
    grid_calculator_edit(&mut s, "backspace");
    grid_press(&mut s, "digit-2");
    s.resize_safe(square, (40, 32)).unwrap();
    assert!(s.host().find("decimal").is_some());
    text(&s, "value", "7.2");
    let (model, _) = s.stage_native_grid().unwrap();
    s.acknowledge_native_list(model.scene).unwrap();
}

#[test]
fn stopwatch_laps_are_shared_elapsed_splits_and_native_page_state(){
    use std::{cell::Cell,rc::Rc};
    let mut s=boot(CASES[5].1,regions()[1].1.clone()).unwrap();
    let clock=Rc::new(Cell::new(1000.));
    let read=clock.clone();
    s.lend_clock(Box::new(move||read.get())).unwrap();
    grid_press(&mut s,"start");
    let swipe_target=s.native_swipe_targets().unwrap()[0].clone();
    let (scene,_)=s.stage_native_grid().unwrap();
    s.acknowledge_native_list(scene.scene).unwrap();
    let left=[NativeSwipePoint{x:185.,y:120.,ms:0.},NativeSwipePoint{x:120.,y:120.,ms:60.},NativeSwipePoint{x:45.,y:120.,ms:130.}];
    assert_eq!(s.native_swipe(scene.scene,swipe_target.node,swipe_target.generation,&left).unwrap(),NativeActionResult::Applied);
    assert_eq!(s.native_page_indicators().unwrap()[0].index,1);
    for time in [1650.,1950.] {
        clock.set(time);
        s.wake(time).unwrap();
        let first=s.stage_native_scroll_scene().unwrap();
        s.acknowledge_native_list(first.model.scene).unwrap();
        // Timer may have queued one newer revision while the prior frame was held.
        let shown=s.stage_native_scroll_scene().unwrap();
        s.acknowledge_native_list(shown.model.scene).unwrap();
        let record=shown.model.items.iter().find_map(|item|match item {NativeListItem::Action(row) if row.label=="Record lap"=>Some(row),_=>None}).unwrap();
        assert_eq!(s.native_action(record.target,NativeActionRequest::Press).unwrap(),NativeActionResult::Applied);
    }
    let shown=s.stage_native_scroll_scene().unwrap();
    s.acknowledge_native_list(shown.model.scene).unwrap();
    text(&s,"lap-count","L3");
    let labels=shown.model.items.iter().filter_map(|item|match item{NativeListItem::Text{label,..}=>Some(label.as_str()),_=>None}).collect::<Vec<_>>();
    assert!(labels.contains(&"00.6s")&&labels.contains(&"00.3s")&&labels.contains(&"-00.3"),"{labels:?}");
    let swipe_target=s.native_swipe_targets().unwrap()[0].clone();
    let right=[NativeSwipePoint{x:45.,y:120.,ms:0.},NativeSwipePoint{x:120.,y:120.,ms:60.},NativeSwipePoint{x:185.,y:120.,ms:130.}];
    assert_eq!(s.native_swipe(shown.model.scene,swipe_target.node,swipe_target.generation,&right).unwrap(),NativeActionResult::Applied);
    assert_eq!(s.native_page_indicators().unwrap()[0].index,0);
    grid_press(&mut s,"stop"); grid_press(&mut s,"reset");
    let swipe_target=s.native_swipe_targets().unwrap()[0].clone();
    let (scene,_)=s.stage_native_grid().unwrap();
    s.acknowledge_native_list(scene.scene).unwrap();
    assert_eq!(s.native_swipe(scene.scene,swipe_target.node,swipe_target.generation,&left).unwrap(),NativeActionResult::Applied);
    let cleared=s.stage_native_scroll_scene().unwrap();
    s.acknowledge_native_list(cleared.model.scene).unwrap();
    text(&s,"lap-count","L1");
    let action=target(&s,"record-lap");
    assert!(!action.enabled);
}

#[test]
fn native_reference_contracts_compile_from_path_with_declared_page_metadata() {
    let here=std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("qt/pairs");
    for (name, _) in CASES {
        let path=here.join("contracts").join(format!("{name}.contract"));
        contract::compile_path(&path).unwrap_or_else(|e|panic!("{path:?}: {e:?}"));
    }
    for name in ["swipe-reference.contract","scroll-reference.contract"]{
        let path=here.join("native").join(name);
        contract::compile_path(&path).unwrap_or_else(|e|panic!("{path:?}: {e:?}"));
    }
}
