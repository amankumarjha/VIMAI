pub mod agents;
pub mod app;
pub mod flowgraph;
pub mod config;
pub mod flow_canvas;
pub mod hooks;
pub mod input;
pub mod layout;
pub mod mcp_config;
pub mod pid;
pub mod plugins;
pub mod sandbox;
pub mod session;
pub mod shared;
pub mod state;
pub mod swap_file;
pub mod trust;
pub mod ui;
pub mod watcher;

pub use app::{
    VimaiApp, ICONS_PANE_ID, NAV_PANE_ID, PRIMARY_PANE_ID, SECONDARY_PANE_ID,
};
pub use config::{Config, ConfigManager};
pub use layout::{LayoutNode, SplitDirection};
pub use plugins::{SidebarCommand, SidebarHost, SidebarPlugin};
pub use watcher::FileWatcher;

