//! Synthetic Machines fixture. Same ids and labels as the GUI store.

#[derive(Clone)]
pub struct Machine {
    pub id: &'static str,
    pub name: &'static str,
    pub subtitle: &'static str,
    pub kind: &'static str,
    pub scope: &'static str,
    pub icon: i32,
    pub pinned: bool,
    pub tag: &'static str,
    pub notes: &'static str,
    pub host: &'static str,
    pub user: &'static str,
    pub port: &'static str,
    pub open_in: &'static str,
    pub decorations: &'static str,
    pub machine_type: &'static str,
}

#[derive(Clone, Copy)]
pub struct Tag {
    pub name: &'static str,
    pub color: u32,
}

pub const TAGS: [Tag; 3] = [
    Tag {
        name: "Work",
        color: 0x00FF7A00,
    },
    Tag {
        name: "Personal",
        color: 0x0059C734,
    },
    Tag {
        name: "Production",
        color: 0x00303BFF,
    },
];

pub fn machines() -> Vec<Machine> {
    vec![
        Machine {
            id: "fixture-native",
            name: "Lab shell",
            subtitle: "Native Shell",
            kind: "LOCAL",
            scope: "NATIVE",
            icon: 0,
            pinned: true,
            tag: "Work",
            notes: "Lab shell notes edited.",
            host: "",
            user: "",
            port: "22",
            open_in: "Window",
            decorations: "Default",
            machine_type: "Native Shell",
        },
        Machine {
            id: "fixture-ssh",
            name: "Build box",
            subtitle: "SSH · fixture.example.test",
            kind: "REMOTE",
            scope: "SSH",
            icon: 1,
            pinned: false,
            tag: "Production",
            notes: "Fixture SSH notes.",
            host: "fixture.example.test",
            user: "fixture",
            port: "2222",
            open_in: "Tab",
            decorations: "Server-side",
            machine_type: "SSH",
        },
        Machine {
            id: "fixture-vm-long",
            name: "Very long virtual machine name for wrap and clip checks",
            subtitle: "Virtual Machine",
            kind: "LOCAL",
            scope: "VM",
            icon: 2,
            pinned: false,
            tag: "Personal",
            notes: "Long fixture notes that should wrap in the notes field without covering Session controls.",
            host: "",
            user: "",
            port: "22",
            open_in: "Default",
            decorations: "Client-side",
            machine_type: "Virtual Machine",
        },
    ]
}

pub fn tag_color(name: &str) -> u32 {
    TAGS.iter()
        .find(|tag| tag.name == name)
        .map(|tag| tag.color)
        .unwrap_or(0)
}
