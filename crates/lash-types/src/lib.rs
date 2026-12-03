//! lash 类型系统。
//!
//! 极小 seed 类型集（v3 裁决）：
//! `string | int | bool | path | record | list<T> | T | error`
//!
//! 拒绝：GADT、依赖类型、跨函数类型推断（见 PHILOSOPHY.md §5）。

#![forbid(unsafe_code)]

/// seed 类型集的占位表示。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ty {
    String,
    Int,
    Bool,
    Path,
    Record,
    List(Box<Ty>),
    Union(Box<Ty>, Box<Ty>),
    Error,
}
