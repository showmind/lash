//! lash 静态检查（两阶段 `check`）。
//!
//! 设计约束（L3）：每个诊断必须带稳定 `code`、`span` 与可执行的 `fix`。
//! 性能目标：短脚本 check p95 < 100ms。

#![forbid(unsafe_code)]

/// 一条诊断。`fix` 是可执行修复建议，不允许为空（L3）。
#[derive(Debug, Clone)]
pub struct Diagnostic {
    pub code: &'static str,
    pub message: String,
    pub span: Option<(usize, usize)>,
    pub fix: Vec<String>,
}
