//! lash 语法分析与 AST。
//!
//! 设计约束：解析与求值严格分离（L1）；语法正交、低歧义（面向 LLM 生成）。

#![forbid(unsafe_code)]

pub use lash_lexer::Token;

/// 占位：AST 待语法规格冻结后定义。
#[derive(Debug, Clone)]
pub struct Ast;
