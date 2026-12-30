// Shared inputs for the Windows CLI and host symbol parity tests.
fn app(lines: &str) -> String {
    let body: String = lines.lines().map(|l| format!("      {l}\n")).collect();
    format!(
        "component App:\n  state chosen = \"\"\n  state angle = 45\n  view:\n    column:\n{body}"
    )
}

const LITERALS: &[&str] = &[
    "image \"symbol:forward-chevron\" width=24 height=24 rotate=\"90deg\"",
    "image \"symbol:pin\" width=24 height=24 rotate=-45",
    "image \"symbol:pin\" width=24 height=24 rotate=0",
    "image \"symbol:pin\" width=24 height=24 rotate=\"z 45deg\"",
    "image \"symbol:icon|user|0 0 24 24|M2 2H22V22H2Z|user.svg\" width=24 height=24 rotate=360",
];

const CHOICES: &[&str] = &[
    "image (chosen == \"\" ? \"symbol:pin\" : \"symbol:forward-chevron\") width=24 height=24 rotate=45",
    "image (chosen == \"other\" ? \"symbol:circle\" : \"symbol:pin-slash\") width=24 height=24 rotate=\"-90deg\"",
];

// Each rejected source, with the diagnostic the real CLI must report.
const TURN: &str = "windows host does not admit";
const PICTURES: &[(&str, &str)] = &[
    (
        "image \"assets/icon.png\" width=24 height=24 rotate=45",
        TURN,
    ),
    (
        "image (chosen == \"\" ? \"symbol:pin\" : \"assets/icon.png\") width=24 height=24 rotate=45",
        TURN,
    ),
];
const UNKNOWN: &[(&str, &str)] = &[
    (
        "image \"symbol:no-such-symbol-at-all\" width=24 height=24 rotate=45",
        "lower-attr-value",
    ),
    (
        "image \"symbol:Pin\" width=24 height=24 rotate=45",
        "lower-attr-value",
    ),
    (
        "image \"symbol:pin \" width=24 height=24 rotate=45",
        "lower-attr-value",
    ),
    (
        "image \"symbol:sf/no-such-symbol\" width=24 height=24 rotate=45",
        TURN,
    ),
    (
        "image (chosen == \"\" ? \"symbol:pin\" : \"symbol:sf/no-such-symbol\") width=24 height=24 rotate=45",
        TURN,
    ),
];
const DYNAMIC: &[(&str, &str)] = &[
    ("image chosen width=24 height=24 rotate=45", TURN),
    (
        "image (chosen == \"\" ? \"symbol:pin\" : chosen) width=24 height=24 rotate=45",
        TURN,
    ),
    ("image \"symbol:pin\" width=24 height=24 rotate=angle", TURN),
    (
        "image \"symbol:pin\" width=24 height=24 rotate=(chosen == \"\" ? \"45deg\" : \"90deg\")",
        TURN,
    ),
];
const AXES: &[(&str, &str)] = &[
    (
        "image \"symbol:pin\" width=24 height=24 rotate=\"x 45deg\"",
        TURN,
    ),
    (
        "image \"symbol:pin\" width=24 height=24 rotate=\"y 45deg\"",
        TURN,
    ),
    (
        "image \"symbol:pin\" width=24 height=24 rotate=\"NaN\"",
        "lower-attr-value",
    ),
];
const NON_IMAGES: &[(&str, &str)] = &[
    ("view width=24 height=24 rotate=45", TURN),
    ("text \"hello\" rotate=45", TURN),
    (
        "image \"symbol:pin\" width=24 height=24 rotate=45\nview width=24 height=24 rotate=45",
        TURN,
    ),
];
const MALFORMED: &[(&str, &str)] = &[
    (
        "image \"symbol:icon|user|0 0 24 24|not a path|user.svg\" width=24 height=24 rotate=45",
        TURN,
    ),
    (
        "image \"symbol:icon||0 0 24 24|evenodd:|user.svg\" width=24 height=24 rotate=45",
        "",
    ),
];

fn icon_source(len: usize) -> String {
    // A valid custom icon token whose total length after "symbol:" is len.
    let prefix = "icon|user|0 0 24 24|M0 0";
    let suffix = "Z|user.svg";
    format!(
        "{prefix}{}{suffix}",
        " ".repeat(len - prefix.len() - suffix.len())
    )
}
