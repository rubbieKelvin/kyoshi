//! Editor-owned session state shared by every panel.
//!
//! Holds the runtime engine objects from [`kyoshi_core`] plus UI-only data such as
//! the current selection, dropped-asset metadata, and decoded preview textures.
//! Panels read or mutate this struct through small helpers; they should never
//! reach across each other.

use std::collections::{HashMap, HashSet};

use egui::TextureHandle;
use glam::Vec2;
use kyoshi_core::animation::{AnimationStateMachineError, StateId};
use kyoshi_core::prelude::{
    AnimationStateMachine, Node, NodeIndex, NodePhysicsParams, PhysicsSim, RenderState, Rig,
    Transform2,
};

use crate::ui::tabs::TabKind;

/// Default name for the bootstrap animation state created at startup.
pub const DEFAULT_STATE_ID: &str = "idle";

/// Maximum number of log entries kept in the in-memory ring buffer; older
/// entries are dropped from the front when this cap is exceeded.
pub const LOG_BUFFER_CAPACITY: usize = 200;

/// Severity levels recognised by the log panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogLevel {
    /// Informational message; surfaced in the log panel as plain text.
    Info,
    /// Warning; rendered in a softer accent color.
    Warn,
    /// Error; rendered in red and bumps the bottom-panel error counter.
    Error,
}

impl LogLevel {
    /// Short uppercase tag for the log row prefix (`INFO`, `WARN`, `ERR`).
    pub fn short_label(self) -> &'static str {
        return match self {
            LogLevel::Info => "INFO",
            LogLevel::Warn => "WARN",
            LogLevel::Error => "ERR ",
        };
    }
}

/// One entry kept in the log ring buffer.
#[derive(Debug, Clone)]
pub struct LogEntry {
    /// Severity bucket used by the log panel for color and counters.
    pub level: LogLevel,
    /// User-visible message body (single line preferred but multi-line OK).
    pub message: String,
}

/// Tabs available inside the central viewport panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewportTab {
    /// Live preview of the rig (currently the placeholder canvas).
    Preview,
}

impl TabKind for ViewportTab {
    fn label(self) -> &'static str {
        return match self {
            ViewportTab::Preview => "Preview",
        };
    }
}

/// Tabs available inside the bottom panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BottomTab {
    /// Animation state-machine editor.
    Animation,
    /// List of imported PNG assets.
    Assets,
    /// Editor-level log entries.
    Log,
}

impl BottomTab {
    /// Iteration order used by the bottom-panel tab strip.
    pub fn all() -> [BottomTab; 3] {
        return [BottomTab::Animation, BottomTab::Assets, BottomTab::Log];
    }

    /// Parse a tab identifier from a short string (case-insensitive). Used by
    /// tests to avoid hard-coding enum variant ordering.
    pub fn parse(input: &str) -> Option<BottomTab> {
        return match input.trim().to_ascii_lowercase().as_str() {
            "animation" => Some(BottomTab::Animation),
            "assets" => Some(BottomTab::Assets),
            "log" => Some(BottomTab::Log),
            _ => None,
        };
    }
}

impl TabKind for BottomTab {
    fn label(self) -> &'static str {
        return match self {
            BottomTab::Animation => "Animation",
            BottomTab::Assets => "Assets",
            BottomTab::Log => "Log",
        };
    }
}

/// Metadata kept around for every PNG dropped onto the editor.
///
/// The texture handle is filled when egui successfully uploaded the bitmap; if
/// decoding or uploading failed we still keep the metadata so the user can see
/// what they dropped (and so the wasm path, where bytes-only drops happen, has
/// a deterministic record).
#[derive(Clone)]
pub struct DroppedAsset {
    /// User-visible label (file name or path basename).
    pub label: String,
    /// Width in pixels of the decoded image (`0` if decoding failed).
    pub width: u32,
    /// Height in pixels of the decoded image (`0` if decoding failed).
    pub height: u32,
    /// Optional egui texture, present when the PNG decoded and uploaded successfully.
    pub texture: Option<TextureHandle>,
    /// Decoded reason or summary of the load attempt for diagnostics in the UI.
    pub status: String,
}

/// One root struct shared between the three panels.
pub struct EditorSession {
    /// Hierarchy of rig nodes; mutated through [`Rig::node_mut`] from the inspector.
    pub rig: Rig,
    /// Spring simulator parallel to [`Self::rig`]; impulses come from the inspector.
    pub physics: PhysicsSim,
    /// Named animation states; the inspector edits poses inside the active state.
    pub animation: AnimationStateMachine,
    /// Engine-side render state; holds an optional `GpuSnapshot` once the host
    /// has handed us a `wgpu` device/queue.
    pub render_state: RenderState,
    /// Currently selected node in the hierarchy panel, if any.
    pub selected_node: Option<NodeIndex>,
    /// State id whose pose is being edited in the inspector right now.
    pub active_edit_state: StateId,
    /// PNGs dropped onto the editor (most recent last) plus any decoded textures.
    pub dropped_assets: Vec<DroppedAsset>,
    /// Set of node ids whose tree-row is currently expanded in the hierarchy panel.
    pub expanded_nodes: HashSet<NodeIndex>,
    /// Currently active tab inside the central viewport panel.
    pub viewport_active_tab: ViewportTab,
    /// Currently active tab inside the bottom panel (Animation / Assets / Log).
    pub bottom_active_tab: BottomTab,
    /// Ring buffer of editor log entries (errors, warnings, info).
    pub log_entries: Vec<LogEntry>,
}

impl EditorSession {
    /// Builds the bootstrap session: a tiny demo rig with one root, one child, and
    /// a single animation state matching the bind pose.
    pub fn new() -> Self {
        let rig = build_demo_rig();
        let physics = PhysicsSim::new_for_rig(&rig);
        let animation = build_initial_animation(&rig);

        return Self {
            rig,
            physics,
            animation,
            render_state: RenderState::new(),
            selected_node: None,
            active_edit_state: DEFAULT_STATE_ID.to_string(),
            dropped_assets: Vec::new(),
            expanded_nodes: HashSet::new(),
            viewport_active_tab: ViewportTab::Preview,
            bottom_active_tab: BottomTab::Animation,
            log_entries: Vec::new(),
        };
    }

    /// Most recent error message (if any), derived from the log buffer.
    ///
    /// Kept for compatibility with the previous `last_error: Option<String>`
    /// field so panels that only need to know "did something go wrong recently"
    /// don't have to scan the entire log.
    pub fn last_error(&self) -> Option<&str> {
        return self
            .log_entries
            .iter()
            .rev()
            .find(|entry| entry.level == LogLevel::Error)
            .map(|entry| entry.message.as_str());
    }

    /// Number of `Error`-level entries currently held in the log buffer; used
    /// by the bottom-panel tab strip to render the small "N errors" counter.
    pub fn error_count(&self) -> usize {
        return self
            .log_entries
            .iter()
            .filter(|entry| entry.level == LogLevel::Error)
            .count();
    }

    /// Pushes a new log entry, evicting the oldest entry once the cap is reached.
    pub fn push_log(&mut self, level: LogLevel, message: impl Into<String>) {
        self.log_entries.push(LogEntry {
            level,
            message: message.into(),
        });
        if self.log_entries.len() > LOG_BUFFER_CAPACITY {
            let overflow_count = self.log_entries.len() - LOG_BUFFER_CAPACITY;
            self.log_entries.drain(0..overflow_count);
        }
    }

    /// Clears every entry from the log buffer (wired to the log panel's clear button).
    pub fn clear_log(&mut self) {
        self.log_entries.clear();
    }

    /// Returns whether the given node has its disclosure toggled open in the
    /// hierarchy panel. Defaults to `true` for nodes never seen before so the
    /// first-frame view shows the entire rig.
    pub fn is_node_expanded(&self, node: NodeIndex) -> bool {
        if self.expanded_nodes.is_empty() {
            return true;
        }
        return self.expanded_nodes.contains(&node);
    }

    /// Toggles the expansion state of `node`, lazily seeding the expanded-set
    /// with every node id the first time the user clicks a disclosure (so the
    /// "default open" behavior of [`Self::is_node_expanded`] keeps working for
    /// untouched siblings).
    pub fn toggle_node_expanded(&mut self, node: NodeIndex) {
        if self.expanded_nodes.is_empty() {
            for (node_array_index, _) in self.rig.nodes().iter().enumerate() {
                self.expanded_nodes
                    .insert(NodeIndex(node_array_index as u32));
            }
        }
        if !self.expanded_nodes.remove(&node) {
            self.expanded_nodes.insert(node);
        }
    }

    /// Replaces the current selection (`None` clears it).
    pub fn select(&mut self, node: Option<NodeIndex>) {
        self.selected_node = node;
    }

    /// Returns a reference to the selected node, if any.
    pub fn selected_node(&self) -> Option<&Node> {
        let node_handle = self.selected_node?;
        return self.rig.nodes().get(node_handle.index());
    }

    /// Mutably borrows the selected node so the inspector can edit `bind_rest`/`physics`.
    pub fn selected_node_mut(&mut self) -> Option<&mut Node> {
        let node_handle = self.selected_node?;
        return self.rig.node_mut(node_handle);
    }

    /// Snapshot of every state id, sorted alphabetically for stable UI ordering.
    pub fn state_ids_sorted(&self) -> Vec<StateId> {
        let mut state_ids: Vec<StateId> = self.animation.states.keys().cloned().collect();
        state_ids.sort();
        return state_ids;
    }

    /// Adds a brand-new state seeded from the current bind poses.
    pub fn add_state(&mut self, new_state_id: StateId) -> Result<(), String> {
        if new_state_id.trim().is_empty() {
            return Err("state name cannot be empty".to_string());
        }
        if self.animation.states.contains_key(&new_state_id) {
            return Err(format!("state '{new_state_id}' already exists"));
        }

        let bind_pose: Vec<Transform2> = self
            .rig
            .nodes()
            .iter()
            .map(|node| node.bind_rest)
            .collect();
        self.animation
            .states
            .insert(new_state_id.clone(), bind_pose);
        self.active_edit_state = new_state_id;
        return Ok(());
    }

    /// Removes a state. The currently active runtime state cannot be removed,
    /// and the editor refuses to delete the last remaining state.
    pub fn remove_state(&mut self, target_state_id: &str) -> Result<(), String> {
        if self.animation.states.len() <= 1 {
            return Err("cannot remove the last remaining state".to_string());
        }
        if self.animation.current_state() == target_state_id {
            return Err(format!(
                "cannot remove '{target_state_id}' while it is the active state",
            ));
        }
        if self.animation.states.remove(target_state_id).is_none() {
            return Err(format!("state '{target_state_id}' was not found"));
        }
        if self.active_edit_state == target_state_id {
            self.active_edit_state = self.animation.current_state().clone();
        }
        return Ok(());
    }

    /// Mutably borrows the pose for `state_id`, allocating from the bind pose if
    /// the entry has the wrong length (defensive against external desync).
    pub fn pose_mut(
        &mut self,
        state_id: &str,
    ) -> Result<&mut Vec<Transform2>, AnimationStateMachineError> {
        let node_count = self.rig.node_count();
        let pose_entry = self
            .animation
            .states
            .get_mut(state_id)
            .ok_or_else(|| AnimationStateMachineError::UnknownState(state_id.to_string()))?;
        if pose_entry.len() != node_count {
            return Err(AnimationStateMachineError::WrongPoseLength {
                state: state_id.to_string(),
                expected: node_count,
                actual: pose_entry.len(),
            });
        }
        return Ok(pose_entry);
    }

    /// Applies a quick translation impulse to the selected node's spring (for the "Test bounce" button).
    pub fn test_bounce_selected(&mut self, impulse: Vec2) {
        let Some(node_handle) = self.selected_node else {
            return;
        };
        self.physics.impulse_translation(node_handle, impulse);
    }
}

impl Default for EditorSession {
    fn default() -> Self {
        return Self::new();
    }
}

/// Builds a tiny illustrative two-node rig: a body root and a hair child with springs.
fn build_demo_rig() -> Rig {
    let body = Node {
        name: "body".to_string(),
        parent: None,
        bind_rest: Transform2::IDENTITY,
        physics: None,
    };
    let hair = Node {
        name: "hair".to_string(),
        parent: Some(NodeIndex(0)),
        bind_rest: Transform2::new(Vec2::new(0.0, 80.0), 0.0, Vec2::ONE),
        physics: Some(NodePhysicsParams {
            stiffness: 40.0,
            damping: 6.0,
        }),
    };
    return Rig::try_new(vec![body, hair]).expect("demo rig is well-formed");
}

/// Constructs the initial animation state machine seeded with the bind pose.
fn build_initial_animation(rig: &Rig) -> AnimationStateMachine {
    let bind_pose: Vec<Transform2> = rig.nodes().iter().map(|node| node.bind_rest).collect();
    let mut initial_states: HashMap<StateId, Vec<Transform2>> = HashMap::new();
    initial_states.insert(DEFAULT_STATE_ID.to_string(), bind_pose);

    return AnimationStateMachine::try_new(
        rig.node_count(),
        DEFAULT_STATE_ID.to_string(),
        initial_states,
    )
    .expect("seed animation state machine matches rig length");
}
