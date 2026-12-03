//! lash 能力式权限。
//!
//! 设计约束（原则 6）：路径/网络/进程/秘密四类能力，默认拒绝，
//! 两阶段 deny 优先；鉴权作用于 canonical logical Path，`native()` 在其后。

#![forbid(unsafe_code)]

/// 四类能力。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Capability {
    Path,
    Network,
    Process,
    Secret,
}
