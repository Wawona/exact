//! Portable `symbol:` images on the general Windows display.
//!
//! The shared CPU painter draws them from the symbol table's Windows (Fluent)
//! shapes through `exact_vector::symbol`, the template lowering the GTK
//! host's glyph records use. These tests read the painted pixels: ink,
//! bounds, orientation, tint, scale and fit, and that keyed rows keep their
//! identity and cached outlines while their symbols change.
use display::paint::symbols;
use exact_plan::Value;
use exact_windows::{Answer, Calls, Display, Frame, Input::*, Sources};
use std::sync::mpsc::{channel, Receiver, Sender};

// Scene colours are 0xRRGGBBAA; the presented frame holds 0xAARRGGBB.
const RED: u32 = 0xff00_00ff;
const BLUE: u32 = 0x0000_ffff;
const GREEN: u32 = 0x00aa_00ff;
const GREY: u32 = 0x5555_55ff;
const ACCENT: u32 = 0xaa00_aaff;

fn shown(rgba: u32) -> u32 {
    rgba.rotate_right(8)
}

const SOURCE: &str = r##"type Item = { id: string, name: string, pinned: bool }
component App:
  state generation = 0
  state chosen = ""
  resource items = rows(generation) as shape Item[] else empty()
  action reload:
    generation = generation + 1
  action choose(id: string):
    chosen = id
  view:
    column align-items="flex-start" background-color="light-dark(#ffffff,#000000)" width="100%" height="100%":
      text `Chosen ${chosen}` testId="chosen"
      button press=reload testId="reload":
        text "Reload"
      row gap=4 align-items="flex-start":
        image "symbol:forward-chevron" width=24 height=24 color="#ff0000" flex-shrink=0 testId="right"
        image "symbol:forward-chevron" width=24 height=24 color="#ff0000" rotate="-90deg" flex-shrink=0 testId="up"
        image "symbol:forward-chevron" width=24 height=24 color="#ff0000" rotate="90deg" flex-shrink=0 testId="down"
        image "symbol:play-fill" width=12 height=12 color="#0000ff" flex-shrink=0 testId="small"
        image "symbol:play-fill" width=48 height=48 color="#0000ff" flex-shrink=0 testId="large"
        image "symbol:play-fill" width=48 height=24 color="#0000ff" flex-shrink=0 testId="wide"
        image "symbol:circle" width=24 height=24 color="-exact-label" flex-shrink=0 testId="role"
        row accent-color="#aa00aa":
          image "symbol:circle" width=24 height=24 color="AccentColor" flex-shrink=0 testId="accent"
      for item in items key=item.id:
        button appearance="none" press=choose(item.id) aria-selected=(chosen == item.id) aria-label=item.name testId=`pick-${item.id}` padding="4px 8px":
          row align-items="center" gap=8:
            image (item.pinned ? "symbol:pin-slash" : "symbol:pin") width=24 height=24 color=(chosen == item.id ? "#00aa00" : "#555555") flex-shrink=0 testId=`pin-${item.id}`
            text item.name
"##;

struct Rows(Sender<Answer>);
impl Calls for Rows {
    fn call(&mut self, name: &str, _: &[Value], answer: Answer) {
        assert_eq!(name, "rows");
        self.0.send(answer).unwrap();
    }
}
impl Sources for Rows {
    const NAMES: &'static [&'static str] = &["rows"];
}

fn rows(items: &[(&str, &str, bool)]) -> Value {
    Value::list(
        items
            .iter()
            .map(|(id, name, pinned)| {
                Value::record(vec![Value::str(id), Value::str(name), Value::Bool(*pinned)])
            })
            .collect(),
    )
}

fn show(frame: Frame, _: (u32, u32)) -> Result<Frame, String> {
    Ok(frame)
}

struct Window {
    display: Display<Rows>,
    answers: Receiver<Answer>,
}

/// A painted image: its box in frame pixels and the pixels inside it.
struct Shot {
    w: i32,
    h: i32,
    pixels: Vec<u32>,
    /// The ground behind the symbol: the box's top left pixel, which no tested symbol inks.
    ground: u32,
}

impl Shot {
    fn inked(&self) -> Vec<(i32, i32)> {
        (0..self.h)
            .flat_map(|y| (0..self.w).map(move |x| (x, y)))
            .filter(|&(x, y)| self.pixels[(y * self.w + x) as usize] != self.ground)
            .collect()
    }

    fn count(&self, rgba: u32) -> usize {
        self.pixels.iter().filter(|&&p| p == shown(rgba)).count()
    }

    /// The inked bounding box: left, top, right, bottom (exclusive).
    fn bounds(&self) -> (i32, i32, i32, i32) {
        let ink = self.inked();
        let x = ink.iter().map(|p| p.0);
        let y = ink.iter().map(|p| p.1);
        (
            x.clone().min().unwrap(),
            y.clone().min().unwrap(),
            x.max().unwrap() + 1,
            y.max().unwrap() + 1,
        )
    }

    fn mask(&self) -> Vec<bool> {
        self.pixels.iter().map(|&p| p != self.ground).collect()
    }

    /// Where a chevron's apex points: the ink across the middle row (or
    /// column) of its bounds sits off centre towards the apex.
    fn apex(&self) -> &'static str {
        let ink = self.inked();
        let (l, t, r, b) = self.bounds();
        let (cx, cy) = ((l + r - 1) as f32 / 2., (t + b - 1) as f32 / 2.);
        let mean = |v: Vec<i32>| v.iter().sum::<i32>() as f32 / v.len().max(1) as f32;
        let row = mean(
            ink.iter()
                .filter(|p| (p.1 as f32 - cy).abs() < 1.)
                .map(|p| p.0)
                .collect(),
        );
        let col = mean(
            ink.iter()
                .filter(|p| (p.0 as f32 - cx).abs() < 1.)
                .map(|p| p.1)
                .collect(),
        );
        let (dx, dy) = (row - cx, col - cy);
        match (dx.abs() > dy.abs(), dx > 0., dy > 0.) {
            (true, true, _) => "right",
            (true, false, _) => "left",
            (false, _, true) => "down",
            (false, _, false) => "up",
        }
    }
}

impl Window {
    fn open(source: &str) -> Result<Self, String> {
        let (tx, answers) = channel();
        let plan = contract::compile(source).map_err(|e| format!("{e:?}"))?;
        let display = Display::with_calls(plan, Rows(tx), (480, 640), 96, || {})?;
        Ok(Self { display, answers })
    }

    fn answer(&mut self, items: &[(&str, &str, bool)]) {
        let answer = self.answers.try_recv().expect("no pending rows call");
        answer.give(Ok(rows(items)));
        self.display.dispatch(Tick, show).unwrap();
    }

    fn node(&self, test_id: &str) -> u32 {
        self.display.host.find(test_id).expect(test_id)
    }

    /// The node's box in frame pixels (96 dpi: one pixel per layout unit).
    fn rect(&self, node: u32) -> (i32, i32, i32, i32) {
        let scene = self.display.host.snapshot();
        let item = scene.item(node).unwrap().node;
        let (mut x, mut y) = (item.x, item.y);
        let mut at = node;
        while let Some(parent) = scene.parent(at) {
            let p = scene.item(parent).unwrap().node;
            (x, y) = (x + p.x, y + p.y);
            at = parent;
        }
        let r = display::Rect::snap(x, y, item.width, item.height);
        (r.x, r.y, r.w, r.h)
    }

    fn frame(&mut self) -> Frame {
        self.display.dispatch(Expose, show).unwrap();
        self.display.host.presented().unwrap().frame.clone()
    }

    fn shot(&mut self, test_id: &str) -> Shot {
        let frame = self.frame();
        let (x, y, w, h) = self.rect(self.node(test_id));
        assert!(w > 0 && h > 0, "{test_id} has no box");
        let pixels: Vec<u32> = (y..y + h)
            .flat_map(|py| (x..x + w).map(move |px| (px, py)))
            .map(|(px, py)| frame.pixel(px, py).unwrap())
            .collect();
        let ground = pixels[0];
        Shot {
            w,
            h,
            pixels,
            ground,
        }
    }

    fn click(&mut self, node: u32) {
        let (x, y, w, h) = self.rect(node);
        let (x, y) = (x + w / 2, y + h / 2);
        let targets = self.display.targets();
        let (down, up) = (targets.capture(Down(x, y)), targets.capture(Up(x, y)));
        self.display.deliver(down, show).unwrap();
        self.display.deliver(up, show).unwrap();
    }
}

#[test]
fn seeded_symbols_paint_ink_inside_their_box_in_their_colour() {
    let mut w = Window::open(SOURCE).unwrap();
    let right = w.shot("right");
    assert_eq!((right.w, right.h), (24, 24));
    // Fully covered pixels carry exactly the authored colour; partial ones blend over white.
    assert!(right.count(RED) >= 12, "red {}", right.count(RED));
    assert_eq!(right.ground, 0xffff_ffff);
    assert!(right.pixels.iter().all(|&p| {
        let [a, r, g, b] = p.to_be_bytes();
        a == 255 && r == 255 && g == b
    }));
    // The table's chevron spans x 9..15, y 6..18 (two units wide, round caps).
    let (l, t, r, b) = right.bounds();
    assert!(
        l >= 7 && r <= 17 && t >= 4 && b <= 20,
        "bounds {l} {t} {r} {b}"
    );
    assert!(r - l < b - t, "a forward chevron is taller than wide");
    let filled = w.shot("large");
    assert!(
        filled.count(BLUE) > 300,
        "filled play {}",
        filled.count(BLUE)
    );
}

#[test]
fn seeded_quarter_turns_point_the_chevron_as_css_rotates() {
    let mut w = Window::open(SOURCE).unwrap();
    let (right, up, down) = (w.shot("right"), w.shot("up"), w.shot("down"));
    assert_eq!(right.apex(), "right");
    assert_eq!(up.apex(), "up");
    assert_eq!(down.apex(), "down");
    // A quarter turn about the centre of a square box moves each pixel exactly.
    let n = 24;
    for y in 0..n {
        for x in 0..n {
            let px = |s: &Shot, x: i32, y: i32| s.pixels[(y * n + x) as usize];
            // rotate(90deg) clockwise: (x, y) -> (n-1-y, x).
            assert_eq!(px(&right, x, y), px(&down, n - 1 - y, x), "at {x},{y}");
            assert_eq!(px(&right, x, y), px(&up, y, n - 1 - x), "at {x},{y}");
        }
    }
}

#[test]
fn seeded_scale_and_aspect_fit_follow_the_box() {
    let mut w = Window::open(SOURCE).unwrap();
    let (small, large, wide) = (w.shot("small"), w.shot("large"), w.shot("wide"));
    let span = |s: &Shot| {
        let (l, t, r, b) = s.bounds();
        (r - l, b - t)
    };
    let (sw, sh) = span(&small);
    let (lw, lh) = span(&large);
    assert!(
        (lw as f32 / sw as f32 - 4.).abs() < 0.8,
        "{sw}x{sh} -> {lw}x{lh}"
    );
    assert!(
        (lh as f32 / sh as f32 - 4.).abs() < 0.8,
        "{sw}x{sh} -> {lw}x{lh}"
    );
    // A 48x24 box fits the square symbol at 24, centred: no ink in the outer 12 columns.
    let (l, _, r, _) = wide.bounds();
    assert!(l >= 12 && r <= 36, "wide ink {l}..{r}");
    let (_, wh) = span(&wide);
    assert!((wh - lh / 2).abs() <= 1, "wide {wh} large {lh}");
}

#[test]
fn seeded_role_colour_follows_light_dark_and_accent() {
    let mut w = Window::open(SOURCE).unwrap();
    let ink = |s: &Shot| {
        let mut counts = std::collections::HashMap::new();
        for &p in s.pixels.iter().filter(|&&p| p != s.ground) {
            *counts.entry(p).or_insert(0) += 1;
        }
        counts.into_iter().max_by_key(|(_, n)| *n).unwrap().0
    };
    let light = w.shot("role");
    // The accent role takes the scope's accent, not the text ink.
    let accent = w.shot("accent");
    assert!(accent.count(ACCENT) > 10, "accent {:x}", ink(&accent));
    w.display.host.set_dark(true);
    let dark = w.shot("role");
    assert_ne!(light.ground, dark.ground);
    assert_eq!(light.mask(), dark.mask(), "dark changed the outline");
    assert_ne!(ink(&light), ink(&dark), "role ink ignored the dark scheme");
    assert_ne!(ink(&dark), dark.ground, "dark ink vanished into the ground");
    // A literal colour stays itself in the dark scheme.
    assert!(w.shot("right").count(RED) >= 12);
}

#[test]
fn seeded_keyed_rows_switch_pin_and_selection_tint_without_reparsing() {
    symbols::reset();
    let mut w = Window::open(SOURCE).unwrap();
    w.display.dispatch(Expose, show).unwrap();
    w.answer(&[
        ("a", "Alpha", false),
        ("b", "Beta", true),
        ("c", "Gamma", false),
    ]);
    let (pick_a, pick_b) = (w.node("pick-a"), w.node("pick-b"));
    let (pin_a, pin_b) = (w.node("pin-a"), w.node("pin-b"));
    let (a, b) = (w.shot("pin-a"), w.shot("pin-b"));
    assert!(a.count(GREY) > 0 && b.count(GREY) > 0);
    assert_ne!(a.mask(), b.mask(), "pin and pin-slash paint alike");
    let pin = a.mask();
    let slash = b.mask();
    // The two outlines differ by more than a few edge pixels.
    let differ = pin.iter().zip(&slash).filter(|(p, s)| p != s).count();
    assert!(differ > 20, "only {differ} pixels differ");

    let first = symbols::stats();
    // Every distinct symbol was parsed once; repainting parses and samples nothing new.
    for _ in 0..5 {
        w.frame();
    }
    let again = symbols::stats();
    assert_eq!(again.parsed, first.parsed);
    assert_eq!(again.rasterized, first.rasterized);
    assert_eq!(again.refused, 0);

    // Selecting a row retints its symbol only.
    w.click(pick_a);
    assert_eq!(w.display.host.text("chosen").as_deref(), Some("Chosen a"));
    let a = w.shot("pin-a");
    assert!(a.count(GREEN) > 0 && a.count(GREY) == 0);
    assert_eq!(a.mask(), pin);
    assert!(w.shot("pin-b").count(GREY) > 0);

    // A press captured on this frame must not reach whatever row lands there next.
    let (x, y, rw, rh) = w.rect(pick_a);
    let targets = w.display.targets();
    let (stale_down, stale_up) = (
        targets.capture(Down(x + rw / 2, y + rh / 2)),
        targets.capture(Up(x + rw / 2, y + rh / 2)),
    );

    // Reorder and flip pins through the same resource: rows keep their nodes,
    // and each node's symbol follows its own row.
    w.click(w.node("reload"));
    w.answer(&[
        ("b", "Beta", false),
        ("a", "Alpha", true),
        ("c", "Gamma", false),
    ]);
    w.display.deliver(stale_down, show).unwrap();
    w.display.deliver(stale_up, show).unwrap();
    assert_eq!(w.display.host.text("chosen").as_deref(), Some("Chosen a"));
    assert_eq!((w.node("pick-a"), w.node("pick-b")), (pick_a, pick_b));
    assert_eq!((w.node("pin-a"), w.node("pin-b")), (pin_a, pin_b));
    let (a, b) = (w.shot("pin-a"), w.shot("pin-b"));
    assert_eq!(a.mask(), slash, "a did not switch to pin-slash");
    assert_eq!(b.mask(), pin, "b did not switch to pin");
    assert!(a.count(GREEN) > 0 && b.count(GREY) > 0);
    let after = symbols::stats();
    assert_eq!(
        after.parsed, first.parsed,
        "a row change parsed a symbol again"
    );
    assert_eq!(after.refused, 0);
}

#[test]
fn seeded_unknown_and_unprovable_sources_are_refused_before_a_window() {
    let image = |line: &str| {
        SOURCE.replace(
            "        image \"symbol:circle\" width=24 height=24 color=\"-exact-label\" flex-shrink=0 testId=\"role\"\n",
            &format!("        {line}\n"),
        )
    };
    let refused = |line: &str| {
        let source = image(line);
        assert_ne!(source, SOURCE);
        Window::open(&source)
            .err()
            .unwrap_or_else(|| panic!("admitted {line}"))
    };
    // An SF-only name compiles (Apple draws it) but has no portable outline.
    let e = refused(r#"image "symbol:sf/no-such-symbol" width=24 height=24"#);
    assert!(e.contains("cannot display symbol:sf/no-such-symbol"), "{e}");
    let e = refused(r#"image "photo.png" width=24 height=24"#);
    assert!(e.contains("cannot display Image"), "{e}");
    let e = refused(
        r#"image (chosen == "" ? "symbol:pin" : "symbol:sf/not-a-symbol") width=24 height=24"#,
    );
    assert!(e.contains("cannot display symbol:sf/not-a-symbol"), "{e}");
    let e = refused(r#"image (chosen == "" ? "symbol:pin" : chosen) width=24 height=24"#);
    assert!(e.contains("computed source"), "{e}");
    let e = refused(r#"image "symbol:pin" width=24 height=24 rotate="x 90deg""#);
    assert!(e.contains("planar rotation"), "{e}");
    // The admitted forms open.
    Window::open(&image(
        r#"image (chosen == "" ? "symbol:pin" : "symbol:pin-slash") width=24 height=24"#,
    ))
    .unwrap();
}

#[test]
fn symbol_geometry_is_finite_validated_and_caches_are_bounded() {
    symbols::reset();
    for name in [
        "forward-chevron",
        "pin",
        "pin-slash",
        "circle",
        "play-fill",
        "settings",
    ] {
        let outline = symbols::outline(name).unwrap();
        assert!(outline
            .paths
            .iter()
            .flat_map(|p| p.contours.iter().flatten())
            .all(|[x, y]| x.is_finite() && y.is_finite()));
    }
    assert!(symbols::outline("no-such-symbol").is_err());
    assert!(symbols::picture("no-such-symbol", 16, 16, 0., RED).is_none());
    assert!(symbols::picture("pin", 0, 16, 0., RED).is_none());
    assert!(symbols::picture("pin", 16, 16, f32::INFINITY, RED).is_none());
    assert_eq!(symbols::stats().refused, 1);
    // Same key: one sample, then hits. Turns that are the same angle share an entry.
    let one = symbols::picture("pin", 16, 16, 90., RED).unwrap();
    let two = symbols::picture("pin", 16, 16, -270., RED).unwrap();
    assert!(std::rc::Rc::ptr_eq(&one, &two));
    // Tint is part of the key.
    let green = symbols::picture("pin", 16, 16, 90., GREEN).unwrap();
    assert!(!std::rc::Rc::ptr_eq(&one, &green));
    for size in 1..=(symbols::PICTURES as u32 + 40) {
        symbols::picture("circle", size % 200 + 1, size / 200 + 1, 0., BLUE).unwrap();
    }
    for i in 0..symbols::OUTLINES + 40 {
        symbols::picture(&format!("missing-{i}"), 8, 8, 0., BLUE);
    }
    let s = symbols::stats();
    assert!(s.pictures <= symbols::PICTURES, "{s:?}");
    assert!(s.outlines <= symbols::OUTLINES, "{s:?}");
}
