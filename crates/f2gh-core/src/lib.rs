//! 供 Tauri 主进程与特权 Helper 共享的纯逻辑：配置、取 IP、探测、规划、hosts 块处理。
//! 本 crate 不访问特权路径，也不执行外部程序。

pub mod config;
pub mod error;
pub mod hosts;
pub mod planner;
pub mod prober;
pub mod resolver;
pub mod types;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
