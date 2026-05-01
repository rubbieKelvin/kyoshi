//! Screen-level panels mounted by [`crate::KyoshiApp`].
//!
//! Each panel exposes a `show(&mut Ui, &mut EditorSession)` entry point. They
//! never reach across each other; cross-panel state lives on
//! [`crate::editor_session::EditorSession`].

pub mod assets;
pub mod bottom;
pub mod hierarchy;
pub mod inspector;
pub mod log;
pub mod state_machine;
pub mod top_bar;
pub mod viewport;
