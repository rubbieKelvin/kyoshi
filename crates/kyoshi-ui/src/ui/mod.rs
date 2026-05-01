//! Reusable UI primitives shared by every panel.
//!
//! These are intentionally small and stateless: they take an `&mut Ui` plus the
//! pieces they need to render and they return the response data the caller
//! cares about (clicked, toggled, etc.). Higher-level layout decisions stay in
//! the panel modules.

pub mod icons;
pub mod property_row;
pub mod section;
pub mod tabs;
pub mod tree_row;

pub use icons::Icon;
pub use property_row::property_row;
pub use section::section_header;
pub use tabs::tab_strip;
pub use tree_row::{tree_row, TreeRowResponse};
