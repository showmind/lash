//! lash 命令行入口。
//!
//! 设计约束（原则 4）：非 TTY 默认机器可读输出；`--explain` 暴露
//! 有效 argv / cwd / env diff；`describe` 提供自描述。

#![forbid(unsafe_code)]

fn main() {
    let platform = lash_pal::PLATFORM;
    println!("lash {} (platform: {platform})", env!("CARGO_PKG_VERSION"));
    println!("设计阶段：语言规格见 PHILOSOPHY.md 与 docs/research/");
}
