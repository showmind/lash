# 开发指南

> lash 目前处于**设计阶段**，但开发骨架已就位。本文件说明如何参与。

## 当前阶段

规格已完成三轮独立评审，实现尚未开始。**最有价值的贡献是挑战设计**，其次才是写代码。

## 仓库结构

```
lash/
├── README.md              项目概览
├── PHILOSOPHY.md          设计哲学与原则总纲（先读这个）
├── docs/
│   ├── research/          18 份研讨文档（设计依据，可追溯）
│   └── adr/               架构决策记录（新增决策走这里）
└── crates/                Rust 实现（骨架）
    ├── lash-lexer/        词法
    ├── lash-parser/       语法 → AST
    ├── lash-types/        类型系统（seed 类型集）
    ├── lash-check/        静态检查（两阶段 check）
    ├── lash-runtime/      求值器 + 结构化值管道
    ├── lash-pal/          平台抽象层（路径/进程/信号/文件系统）
    ├── lash-cap/          能力式权限
    └── lash-cli/          命令行入口
```

## 阅读顺序（新贡献者）

1. [PHILOSOPHY.md](PHILOSOPHY.md) — 哲学、三条铁律、九大裁决
2. [docs/research/FINAL-REPORT-v3.md](docs/research/FINAL-REPORT-v3.md) — §2 共识特性、§5 MVP 清单
3. [docs/research/RESOURCE-CONFIG-SPEC.md](docs/research/RESOURCE-CONFIG-SPEC.md) — 资源预算与 Job
4. 按兴趣选读专题研究报告

## 设计约束（不可协商）

任何 PR 都必须守住：

- **L1/L2/L3** 三条铁律（见 PHILOSOPHY.md §1）
- **跨平台一致** — Windows/macOS/Linux 语义相同，不得平台特判
- **不做清单** — PHILOSOPHY.md §5 列出的 15 项，不做
- **厚度判据** — 新增语言特性须过三关：不击穿铁律、`check` p95 < 100ms、生成成功率不降

违反以上任一条的设计提案，先在 issue 里论证，不要直接提 PR。

## 提新决策

用 ADR（`docs/adr/NNNN-<slug>.md`）：

```markdown
# NNNN. <决策标题>

## 背景
<问题是什么，为什么现在要决策>

## 选项
A ... / B ... / C ...

## 裁决
<选哪个，为什么>

## 代价
<这个选择的代价是什么>

## 对齐检查
- L1/L2/L3：<如何守住>
- 跨平台：<三端如何一致>
- 不做清单：<是否触碰>
```

格式参考 `docs/research/` 里各 SPEC 的裁决章节。

## 提交规范

Conventional Commits：

```
feat(lexer): 支持 duration 字面量
fix(pal): Windows 路径归一化丢失 UNC 前缀
docs(adr): 新增 0002 资源预算退出码决策
```

## 构建（骨架就位后）

```bash
cargo build
cargo test
cargo run -- --help
```

## 当前最需要的贡献

| 优先级 | 内容 |
|---|---|
| 高 | 挑战设计：找出规格里自相矛盾的裁决（前几轮评审各抓出 2–3 个 Blocker） |
| 高 | 语法草案：把 v3 的 46 条共识落成具体语法规格（命令/管道/字面量/错误语法） |
| 中 | 生成友好性验证：用真实 LLM 做「给任务 → 生成脚本 → check 通过率」实验 |
| 中 | 性能原型：验证 `check` p95 < 100ms、冷启动 p50 < 20ms 是否可达 |
| 低 | 具体模块实现（规格未冻结前容易返工） |

## 许可证

Apache-2.0。提交 PR 即表示同意以此许可分发。
