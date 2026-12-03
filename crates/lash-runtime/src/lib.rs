//! lash 求值器与结构化值管道。
//!
//! 设计约束：管道传值不传字节；副作用由 effect 签名声明；
//! 超时等预算越界以 `Err` 返回，不进管道（见 RESOURCE-CONFIG-SPEC）。

#![forbid(unsafe_code)]

/// 占位：运行时值待语法规格冻结后定义。
#[derive(Debug, Clone)]
pub enum Value {
    String(String),
    Int(i64),
    Bool(bool),
    Null,
}
