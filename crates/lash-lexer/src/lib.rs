//! lash 词法分析。
//!
//! 设计约束：一套引用规则走遍语言；插值只在显式插值串内；
//! 禁止「某个名字是否已定义」改变词法（见 PHILOSOPHY.md 原则 2）。

#![forbid(unsafe_code)]

/// 占位：词法单元类型待语法规格冻结后定义。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token;
