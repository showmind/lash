//! lash 平台抽象层（PAL）。
//!
//! 设计约束（原则 5）：路径双表示；信号降级为协作式 Cancellation；
//! 文件系统差异做能力查询显式暴露，不静默模拟；三端语义一致。

#![forbid(unsafe_code)]

/// 当前平台标识，供测试与诊断使用。
pub const PLATFORM: &str = if cfg!(windows) {
    "windows"
} else if cfg!(target_os = "macos") {
    "macos"
} else {
    "linux"
};
