//! Tests for the `BottomTab` enum used by the bottom panel's tab strip.
//!
//! Covers the static iteration order returned by `all()`, the human-visible
//! `label()` (via `TabKind`), and the `parse()` helper used by tests and any
//! future config-restore pathway.

use kyoshi_ui::editor_session::BottomTab;
use kyoshi_ui::ui::tabs::TabKind;

#[test]
fn all_returns_animation_assets_log_in_order() {
    let tabs = BottomTab::all();
    assert_eq!(tabs.len(), 3);
    assert_eq!(tabs[0], BottomTab::Animation);
    assert_eq!(tabs[1], BottomTab::Assets);
    assert_eq!(tabs[2], BottomTab::Log);
}

#[test]
fn label_matches_tab_variant() {
    assert_eq!(BottomTab::Animation.label(), "Animation");
    assert_eq!(BottomTab::Assets.label(), "Assets");
    assert_eq!(BottomTab::Log.label(), "Log");
}

#[test]
fn parse_accepts_known_lowercase_names() {
    assert_eq!(BottomTab::parse("animation"), Some(BottomTab::Animation));
    assert_eq!(BottomTab::parse("assets"), Some(BottomTab::Assets));
    assert_eq!(BottomTab::parse("log"), Some(BottomTab::Log));
}

#[test]
fn parse_is_case_and_whitespace_tolerant() {
    assert_eq!(BottomTab::parse("  ANIMATION "), Some(BottomTab::Animation));
    assert_eq!(BottomTab::parse("Assets"), Some(BottomTab::Assets));
    assert_eq!(BottomTab::parse("LOG"), Some(BottomTab::Log));
}

#[test]
fn parse_returns_none_for_unknown_input() {
    assert_eq!(BottomTab::parse("history"), None);
    assert_eq!(BottomTab::parse(""), None);
}
