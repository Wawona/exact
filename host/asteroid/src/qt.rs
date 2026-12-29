//! Qt6/QML presenter boundary (not wired into the product binary yet).
//!
//! AsteroidOS ships a Qt6/QML Wayland shell. The first runnable path uses the
//! headless CPU presenter from `exact-linux`. The native QML row and lab
//! are isolated reference code, not a substitute for Contract-driven
//! native control projection.

/// Presenter integration status for tooling and docs.
pub const PRESENTER: &str = "planned";


// Semantic symbols resolve to actual AsteroidOS Ion theme names. The
// upstream asset inventory is pinned in the native verification harness.
// Missing roles are deliberate refusals, never substituted misleading icons.

/// Canonical cross-platform roles and actual stock Ion theme names.
pub const NATIVE_SYMBOLS: &[(&str,&str)] = &[
    ("activity","ios-analytics"),
    ("add","ios-add"),
    ("adjust","ios-options"),
    ("back","ios-arrow-back"),
    ("checkmark","ios-checkmark"),
    ("chevron-down","ios-arrow-dropdown"),
    ("chevron-up","ios-arrow-dropup"),
    ("chooser","ios-arrow-dropdown"),
    ("circle","ios-radio-button-off"),
    ("close","ios-close"),
    ("delete","ios-trash"),
    ("desktopcomputer","ios-desktop"),
    ("download","ios-download"),
    ("forward-chevron","ios-arrow-forward"),
    ("info","ios-information-circle"),
    ("laptopcomputer","ios-laptop"),
    ("layers","ios-albums"),
    ("link","ios-link"),
    ("list","ios-list"),
    ("lock","ios-lock"),
    ("more","ios-more"),
    ("open-app","ios-open"),
    ("package","ios-cube"),
    ("pencil","ios-create"),
    ("person","ios-person"),
    ("pin","ios-pin"),
    ("play-fill","ios-play"),
    ("pause-fill","ios-pause"),
    ("refresh","ios-refresh"),
    ("search","ios-search"),
    ("settings","ios-settings"),
    ("shippingbox","ios-cube"),
    ("stop-fill","ios-square"),
    ("tag","ios-pricetag"),
    ("tags-all","ios-pricetags"),
];

/// Resolve a canonical role, or refuse when the stock theme has no admitted
/// semantic equivalent. Authored aliases should be normalized upstream.
pub fn native_symbol(role:&str)->Option<&'static str>{
    NATIVE_SYMBOLS.iter().find(|(name,_)|*name==role).map(|(_,asset)|*asset)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn canonical_roles_are_unique_and_missing_semantics_fail_closed(){
        let mut names=std::collections::BTreeSet::new();
        for (role,asset) in NATIVE_SYMBOLS {
            assert!(names.insert(*role));
            assert!(asset.starts_with("ios-"));
            assert_eq!(native_symbol(role),Some(*asset));
        }
        assert_eq!(native_symbol("refresh"),Some("ios-refresh"));
        assert_eq!(native_symbol("settings"),Some("ios-settings"));
        assert_eq!(native_symbol("chevron-up"),Some("ios-arrow-dropup"));
        assert_eq!(native_symbol("chevron-down"),Some("ios-arrow-dropdown"));
        contract::compile("component App:\n  view:\n    row:\n      image \"symbol:chevron-up\"\n      image \"symbol:chevron-down\"\n").unwrap();
        // A plain pin doesn't mean unpin; a keypad isn't a hashtag.
        assert_eq!(native_symbol("pin-slash"),None);
        assert_eq!(native_symbol("hashtag"),None);
    }
}
