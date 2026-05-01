//! Tests for the selection-breadcrumb formatter used by the top bar.
//!
//! `breadcrumb_from_selection` walks parent links upward from a selected
//! node and joins names with " / ". The default demo rig built by
//! `EditorSession::new` has a `body` root with a `hair` child, which is
//! enough to cover the root, child, and missing-selection cases.

use kyoshi_core::prelude::NodeIndex;
use kyoshi_ui::editor_session::EditorSession;
use kyoshi_ui::panels::top_bar::breadcrumb_from_selection;

#[test]
fn breadcrumb_for_no_selection_is_untitled() {
    let session = EditorSession::new();
    let formatted = breadcrumb_from_selection(&session.rig, None);
    assert_eq!(formatted, "Untitled");
}

#[test]
fn breadcrumb_for_root_is_just_the_root_name() {
    let session = EditorSession::new();
    let root_index = NodeIndex(0);
    let formatted = breadcrumb_from_selection(&session.rig, Some(root_index));
    assert_eq!(formatted, "body");
}

#[test]
fn breadcrumb_for_child_includes_parent_chain() {
    let session = EditorSession::new();
    let child_index = NodeIndex(1);
    let formatted = breadcrumb_from_selection(&session.rig, Some(child_index));
    assert_eq!(formatted, "body / hair");
}

#[test]
fn breadcrumb_for_out_of_range_index_falls_back_to_untitled() {
    let session = EditorSession::new();
    let bogus_index = NodeIndex(99);
    let formatted = breadcrumb_from_selection(&session.rig, Some(bogus_index));
    assert_eq!(formatted, "Untitled");
}
