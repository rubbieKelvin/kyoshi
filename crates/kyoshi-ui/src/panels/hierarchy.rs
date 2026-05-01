//! Left side bar: rig hierarchy as a Rerun-style tree.
//!
//! The tree is wrapped in a single collapsible `Rig` section. Each node is a
//! [`tree_row`](crate::ui::tree_row) with a disclosure triangle (when it has
//! children), a leading icon, the display name, and an optional muted hint
//! describing physics state or child count. Expansion state lives on
//! [`EditorSession::expanded_nodes`].

use egui::{ScrollArea, Ui};
use kyoshi_core::prelude::NodeIndex;

use crate::editor_session::EditorSession;
use crate::ui::icons::Icon;
use crate::ui::section::section_header;
use crate::ui::tree_row::tree_row;

/// Renders the hierarchy panel contents.
pub fn show(ui: &mut Ui, session: &mut EditorSession) {
    let children_by_parent = build_children_index(session);

    ScrollArea::vertical().show(ui, |scroll_ui| {
        section_header(scroll_ui, "Rig", true, |body_ui| {
            let root_indices: Vec<usize> = session
                .rig
                .nodes()
                .iter()
                .enumerate()
                .filter_map(|(node_array_index, node)| {
                    if node.parent.is_none() {
                        return Some(node_array_index);
                    } else {
                        return None;
                    }
                })
                .collect();

            if root_indices.is_empty() {
                body_ui.weak("(empty rig)");
                return;
            }

            for root_array_index in root_indices {
                draw_node_subtree(body_ui, session, &children_by_parent, root_array_index, 0);
            }
        });
    });
}

/// Recursively renders one node and its expanded children.
fn draw_node_subtree(
    ui: &mut Ui,
    session: &mut EditorSession,
    children_by_parent: &[Vec<usize>],
    node_array_index: usize,
    depth: usize,
) {
    let node_handle = NodeIndex(node_array_index as u32);
    let node = &session.rig.nodes()[node_array_index];
    let display_name = node.name.clone();
    let has_children = !children_by_parent[node_array_index].is_empty();
    let icon_for_node = if node.physics.is_some() {
        Icon::Spring
    } else if has_children {
        Icon::Group
    } else {
        Icon::Node
    };
    let hint_text = build_node_hint(node, &children_by_parent[node_array_index]);
    let is_open = session.is_node_expanded(node_handle);
    let is_selected = session.selected_node == Some(node_handle);

    let row_response = tree_row(
        ui,
        depth,
        has_children,
        is_open,
        icon_for_node,
        &display_name,
        hint_text.as_deref(),
        is_selected,
    );

    if row_response.label_clicked {
        session.select(Some(node_handle));
    }
    if row_response.disclosure_clicked && has_children {
        session.toggle_node_expanded(node_handle);
    }

    if !is_open {
        return;
    }

    let child_indices = children_by_parent[node_array_index].clone();
    for child_array_index in child_indices {
        draw_node_subtree(ui, session, children_by_parent, child_array_index, depth + 1);
    }
}

/// Builds the right-aligned hint shown next to a node row.
///
/// Priority:
/// 1. `phys` when the node has spring physics enabled.
/// 2. `N child[ren]` when the node has children but no physics.
/// 3. `None` for plain leaf nodes.
fn build_node_hint(
    node: &kyoshi_core::prelude::Node,
    children: &[usize],
) -> Option<String> {
    if node.physics.is_some() {
        return Some("phys".to_string());
    }
    if children.is_empty() {
        return None;
    }
    if children.len() == 1 {
        return Some("1 child".to_string());
    }
    return Some(format!("{} children", children.len()));
}

/// Pre-computes a `parent index -> [child indices]` table so traversal stays linear.
fn build_children_index(session: &EditorSession) -> Vec<Vec<usize>> {
    let node_count = session.rig.node_count();
    let mut children_by_parent: Vec<Vec<usize>> = vec![Vec::new(); node_count];
    for (node_array_index, node) in session.rig.nodes().iter().enumerate() {
        if let Some(parent_handle) = node.parent {
            children_by_parent[parent_handle.index()].push(node_array_index);
        }
    }
    return children_by_parent;
}
