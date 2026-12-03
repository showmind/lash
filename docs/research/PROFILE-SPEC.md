# PROFILE-SPEC · 会话级 Profile 规格草案（v1）

> 作者：profile-chief-synthesizer（首席语言设计师 / 研讨主持人，session-profile-council）
> 日期：2026-12-01
> 状态：**草案 v1**，待评审（下一轮产出 PROFILE-SPEC-v2.md，本文件保留）
>
> 输入：
> - 上游裁决：[FINAL-REPORT-v3.md](FINAL-REPORT-v3.md)——§3.5（默认无状态 + `--session` 显式句柄）、C-A2（确定性可重放）、C-A4（plan/apply 共享校验路径）、C-A6（显式会话模型）、C-X1（能力鉴权，两阶段 deny 优先）、C-X5（秘密治理）、C-X6（provenance）、C-X7（审批疲劳/管理策略）、C-P2（Path 双表示）、C-P4（UTF-8/LF、PATH 分隔符）、C-P6（工具矩阵契约）、C-P7（冷启动预算）、C-D5（格式总线）、C-D7（双通道）、C-S2/C-S7/C-S8/C-S10、§5.1 第 11/14/24 条、§5.2 第 5 条、§7 验收
> - 三份研究报告：[10-profile-状态模型.md](10-profile-状态模型.md)（t1，状态模型）、[11-profile-agent视角.md](11-profile-agent视角.md)（t2，agent 工效学）、[12-profile-安全.md](12-profile-安全.md)（t3，安全与供应链）
> - 实测基线：R3 §2.4 `niu -c` 别名数 0、rc 不加载（t3 报告引用为「非交互 = 干净」的正面证据）
>
> **标注约定**：【裁决】= 本文的最终裁定，列出代价；【事实】= 可追溯到一手文档或实测；【判断】= 设计推理。
> **硬约束**：Windows / macOS / Linux 语义一致。本文所有裁决在此约束下成立。
> **自包含声明**：本文可独立阅读；引用 v3 条目时给出其语义摘要，不要求读者先读 v3。

---

## 0. 文档定位与阅读指引

### 0.1 这份文档是什么

v3 已经裁定「agent 调用默认无状态、状态显式声明」（§3.5），并承认其代价：「agent 必须把状态写进命令（`--cwd`）或显式 session，增加少量 token 与认知成本」。t2 把这笔「状态税」量化了：每次调用约 89 tok 的样板，在 100 次调用的多轮循环里因历史重发累计约 45 万 tok 输入（有前缀缓存仍约 5.4 万等效）。

**profile 的目的只有一个：把这笔税从「每调用支付」改成「每会话支付一次」，且不把 v3 刚消灭的隐藏状态从后门放回来。**

本文回答八个问题：① profile 与 `--session` 的关系；② 语法；③ 分层/优先级/合并；④ 作用域与生命周期；⑤ 与能力鉴权/秘密/可重放的交互；⑥ MVP / v2 / 不做；⑦ 与 v3 的整合方式；⑧ 跨平台注意事项。此外，§3 对三份研究报告之间的**全部分歧逐条裁决**，不含糊。

### 0.2 一句话定义

> **profile 是一份纯数据、按内容哈希信任、显式按名引用、效果在 `--explain` 中完全可见的会话环境声明；它不是 rc、不是代码、不是策略、不是 session。**

### 0.3 三条不可妥协的不变量

| # | 不变量 | 违反后果 |
|---|---|---|
| **I1** | **profile 是数据，不是代码；只显式引用，绝不隐式加载。** 任何自动发现、环境变量指针、脚本片段都违反 I1 | 退化成 `BASH_ENV` 式 rc，t3 实测的确定性优势归零，C-A2 失效 |
| **I2** | **profile 的 `cwd` / `env` / `defaults` 三段存在 flag 等价展开：把 `--explain` 输出的有效值作为显式 flag 重传，执行结果逐字节相同。** profile 只是「具名的 flag 集合 + 继承机制」，不是新的语义来源 | profile 成为与 flag 平行的第二套语义，可重放与心智模型同时崩塌 |
| **I3** | **每个有效值可溯源到 `{layer, path, line, sha256}`；被遮蔽者可见；不存在关闭来源追踪的开关。**（对照 v3 对 `check --no-check` 的处置：契约不能被契约自身关闭） | 「静默覆盖」成为 L2「静默错误零容忍」的漏网之鱼 |

---

## 1. 结论速览

| # | 结论 | 性质 |
|---|---|---|
| 1 | **profile = 静态意图，session = 动态事实，flag = 本次意图。** 优先级 `cli flag > session drift > profile > (profile 的 extends 祖先)`。session 不在合并链中，它在 EffectiveConfig 之上叠加 drift；session 创建时可绑定 profile，绑定后 `--explain` 标 `source: "session:<id>"` | 【裁决】§2 |
| 2 | **MVP 没有任何隐式层。** 没有 system/user/project 自动加载层；user 目录与项目目录只是「按名查找」的两个搜索位置。无 `--profile`、无 session 绑定 ⇒ 有效配置 == 内置默认，与 t3 实测一致 | 【裁决】§2.5、§4.3 |
| 3 | **语法：TOML，`schema = 1` 首行必备；无表达式、无插值、无变量引用。** MVP 字段只有 6 个：`schema / summary / extends / cwd / [env] / [defaults.<cmd>]`（`[tools.<name>]` 作为第 7 个，见 §10） | 【裁决】§4 |
| 4 | **PATH 修改（整体替换 / 前置 / 后置）永不做。** 项目工具需求用 `[tools.<name>]` 版本断言（MVP）与显式路径 + 显式调用（v2）承载 | 【裁决】§3 D1 |
| 5 | **profile schema 不含任何能力字段（`allow` / `deny` / `ask` / 审批模式）。** 能力单调收窄原则 P-1 作为 v2 任何能力相关扩展的前置：`EffectiveCaps = BaseCaps ∩ ProfileRestrictions` | 【裁决】§3 D4 |
| 6 | **信任：解析 → 信任 → 生效三阶段分离；锚定规范化 IR 的 sha256，覆盖 `extends` 传递闭包，三端同哈希；用户配置目录内的 profile 按位置信任，项目目录内的 profile 必须哈希信任，未信任在非交互路径 fail-closed `E_PROFILE_UNTRUSTED` + 将生效摘要** | 【裁决】§7 |
| 7 | **秘密只引用不包含：env 值只能是字面字符串或整值 `secret://` 句柄；解析期秘密模式扫描；值只在 exec 边界注入子进程，不进 `$env` 命名空间、`--explain`、trace、快照、审计** | 【裁决】§9 |
| 8 | **`--explain` / `--trace` 契约扩展：`profile{name, hash, source, chain, trust}` + `effective.env_diff{set, unset}` + `overrides[]` + `shadowed[]` + `secrets_redacted[]` + 遗留 rc 指针报告；重放四元组 `(argv, cwd, env_diff, profile_hash)`** | 【裁决】§11 |
| 9 | **`describe` 的参数新增 `profile_overridable: bool`，默认 `false`；安全闸门参数固定 `false`；profile 试图覆盖 ⇒ `E_PROFILE_PARAM_LOCKED`** | 【裁决】§10 |
| 10 | **整合方式：独立文档（本文）+ v4 增量：§3.5 加一段「profile 与 session」、§5.1 新增第 27 条「profile 最小版」、修订第 11/14 条、§5.3 新增 9 条不做、§7 新增 6 条验收（25–30）** | 【裁决】§13 |

---

## 2. 定位裁决：profile、`--session`、flag 三者关系

### 2.1 三个概念

| 概念 | 回答的问题 | 变化频率 | 谁写 | 可变性 |
|---|---|---|---|---|
| **profile** | 「我**希望**环境是什么」 | 低；随项目/任务版本化 | 人或 agent 一次性写好 | 只读输入；文件改了下一次调用生效 |
| **session**（v3 §5.1-24） | 「环境**现在**是什么」 | 高；每条命令都可能改 | 运行时 | 可变状态，可见/可查/可销毁 |
| **cli flag** | 「**这次**我要什么」 | 每次调用 | 调用者 | 本次调用内最高 |

### 2.2 三种建模方案与取舍

| 方案 | 形态 | 无 session 可用 | 与 §3.5 对齐 | 分层/继承 | 可重放 | 结论 |
|---|---|---|---|---|---|---|
| A 模板/实例 | `session create --from-profile p` 灌值后脱钩 | ✗ | 弱：诱导开 session | 需在 create 时做 | 快照后丢失 profile 版本 | **否决** |
| B 独立层 | `effective = merge(..., profile, cli)` 调用期纯函数 | ✓ | 强 | 自然 | ✓（hash 进 explain） | **采纳** |
| C flag 宏 | `--profile p` ≡ 展开为一串 flag | ✓ | 强 | ✗ | ✓ | **吸收其透明性**（成为 I2 不变量），不采纳为实现 |

【裁决】**采纳 B，并以 C 的「透明展开」作为可测不变量 I2。** 代价：每次调用读文件 + 合并（需缓存，§12）；`tools` 段没有 flag 等价物，故 I2 明确只覆盖 `cwd/env/defaults` 三段，`tools` 是前置断言而非等价对象。

### 2.3 有 session 时的叠加规则

```
EffectiveConfig = resolve(built-in 默认, extends 链, profile, cli flag)   ← 纯函数，每次调用重算
    │
    ├─ 无 --session ──────────────────────────────► 直接使用
    │
    └─ 有 --session <id>
          │ session 不存在 → 以 EffectiveConfig 为基线创建；元数据记录 {profile_name, profile_hash}
          │ session 存在   → 叠加 session drift（会话内已改的 cwd / env）
          │                   优先级：cli > session drift > profile > extends 祖先
          └─ --explain 分别输出 profile_declared / session_drift / cli_override 三层
```

**七条规则：**

1. **session 不在合并链中。** 它是运行时状态，叠加在 EffectiveConfig 之上。这保证 profile 永远可以 `check`，session 永远可以 `inspect`，两者职责不混。
2. **drift 优先于 profile。** 会话内 agent 显式 `cd /x` 后，以 `cwd = /y` 的 profile 调用，实际 cwd = `/x`；否则 session 内 `cd` 会被静默「拉回」，违反 L2。`--explain` 同时列出 `profile_declared: /y` 与 `session_drift: /x`。
3. **cli flag 永远最高。** 它是本次调用的明确意图；v3 §3.5 正是用 `--cwd` 覆盖 session 的机制。
4. **session 可绑定 profile：`session create --name build1 --profile web-tests`。** 之后 `--session build1` 不带 `--profile` ⇒ 隐含该 profile，省掉 7 tok/调用；`--explain.profile.source = "session:build1"` 留痕。这是 t2 与 t3 的共同建议，采纳。
5. **绑定后冲突不静默：** `--session build1 --profile other`（other ≠ 绑定的 profile）⇒ `E_PROFILE_CONFLICT`，fix：「销毁并重建 session 绑定 other」或「去掉 --profile」。**不做**「显式 flag 优先」的静默裁决——两个显式意图冲突就是错误。`session rebind` 推 v2。
6. **session 元数据记录创建时的 `profile_hash`。** 绑定不冻结内容：每次调用仍按当前文件重新解析并校验信任（§7），所以 profile 文件改动后下次调用报 `E_PROFILE_STALE_ALLOW`，而不是「session 里还是旧的」。
7. **profile 不能修改 session。** profile 是只读输入；`session` 的 cwd/env/变量由显式命令改。

### 2.4 与 C-A6 的关系

C-A6：默认每次调用新进程；状态用可见、可查询、可销毁的句柄承载。profile **不是**状态：它是每次调用重新读取的只读输入（与 `--cwd` 同类）。因此 profile 不改变「每次调用新进程」默认，不构成持久 REPL。交互 REPL 与 `niu -c` 式非交互调用使用**同一套** profile 规则——两者的差异只剩「REPL 多了 session 层」，而不是「加载的文件不同」。这是对 t3 实测「`-c` 0 别名 vs `-ic` 33 别名」的结构性修复。

### 2.5 【裁决】MVP 没有隐式层（否决 t1 的五层自动加载模型）

t1 提出 L0 built-in / L1 system / L2 user / L3 project / L4 profile / L5 cli 六层，并建议 user 层默认加载（可 `--no-profile` 关闭）、project 层向上查找到 git 根。t2 与 t3 均反对任何自动加载。

**裁决：MVP 只有「显式引用」一种加载方式。**

| t1 的层 | MVP 处置 | 理由 |
|---|---|---|
| L0 built-in | 保留（它就是「无 profile」的默认） | 与 t3 实测一致：无 `--profile` ⇒ `--explain.effective == built-in` |
| L1 system（管理员文件） | **不做** | 管理策略是 C-X7 的独立通道（capability policy），不应借 profile 之名存在；一个自动加载的管理员文件 = 管理员级 rc |
| L2 user（默认加载） | **否决自动加载**；`<config-dir>/profiles/` 仅作为按名查找位置 | 「默认加载 user 层」与 C-A2「默认无隐藏 rc」直接冲突；t3 T1/T5 威胁路径对 user 文件同样成立（prompt 注入写 `~/.config`）；t2 的 token 论证说明引用成本已足够低（7 tok/调用，session 绑定后 0） |
| L3 project（向上发现） | **否决自动发现**；`<workspace>/.shell/profiles/` 仅作为按名查找位置 | direnv 式「目录触发」把非交互路径打开（t3 T1）；t3 的 A1 场景本身就要求「仓库里有 profile 文件」不等于「它生效」 |
| L4 profile | 保留，即 `--profile <name>` 或 session 绑定 | — |
| L5 cli | 保留 | — |

**代价**：人类用户失去了「写一次 user 配置处处生效」的便利。**补偿**：session 绑定（规则 4）；harness 在任务提示里直接给 profile 名（t2 §2.4「从不发现 = 0 token」）；v2 可评估「交互 REPL 的默认 profile」——注意那是 REPL 层的显式设置，不进 agent 路径。

---

## 3. 三份报告分歧的显式裁决（D1–D12）

> 三份报告在以下 12 点上不一致。每条给出各方立场、裁决与代价。后续章节按裁决展开。

| # | 分歧 | t1（状态模型） | t2（agent 工效） | t3（安全） | **裁决** | 代价 |
|---|---|---|---|---|---|---|
| **D1** | profile 能否改 PATH | ✓ `path.pre`/`path.post` 列表，禁整段替换 | ✓ `path_prepend` 列表，`--explain` 按序列出 | ✗ MUST NOT（PROF-17），用 `tools.<name> = path` + 显式调用 | **永不做 PATH 修改。** 见 §3.1 | direnv 式便利丧失；项目工具目录靠 v2 `tools.<name>.path` |
| **D2** | 项目级自动发现 / user 层默认加载 | project 向上发现 + user 默认加载 | 否决自动加载；只做项目级 + 显式名 | 否决自动发现（PROF-01） | **全部否决**，见 §2.5 | 人类便利下降 |
| **D3** | 层级模型 | 六层自动叠加 | 单层 | managed > cli > user > project（Claude Code 式） | **MVP 无隐式层**；纵向复用只用 `extends` 链；managed 策略走 C-X7 自己的通道 | `--explain` 的 `shadowed` 只来自 extends 链与 cli 覆盖 |
| **D4** | profile 中的能力字段 | `capabilities` 是「请求」不是「授予」 | 不得预置 `with-cap` 类能力 | P-1 单调收窄：项目级 schema 无 `allow`，可加 `deny/ask` | **MVP schema 无任何能力字段**；P-1 作为 v2 扩展前置，`allow` 任何层级永不做，`deny/ask` 推 v2 | 「仓库声明 push --force 要 ask」这类策略暂不能放 profile，走管理策略 |
| **D5** | profile 与 session 的绑定 | 不绑定；session 只记录 `profile_refs` | 可绑定；冲突 ⇒ error | 建议绑定到 session 创建并写入元数据 | **绑定到 session 创建**；冲突 ⇒ `E_PROFILE_CONFLICT`；每次调用仍重新校验信任 | 多一条冲突错误 |
| **D6** | 用户级 profile 是否需哈希信任 | 首次内容确认 | 推 v2 | 不需哈希确认，但仍需扫描 | **按信任根区分：用户配置目录内按位置信任；项目目录内必须哈希信任。** 两类都必须通过 `profile check` | 「位置信任」依赖 C-X1 对 `~/.config` 写入的策略 |
| **D7** | 组合原语：`extends` vs `include` | `extends` 推 v2（开放问题 5）；`imports` 进 | `extends` + `chain` + R-P3 环检测 | `include` 闭包哈希；远程 include 禁止 | **MVP 只有 `extends`（单亲线性链）**；本地 `include` 并入 `extends`；远程 include 永不做（v2 若开放须 `<url>#<integrity-hash>`）；`imports` 不做 | 多重继承不可用 |
| **D8** | env 语义：遮蔽 vs setdefault | 标量遮蔽（profile 覆盖低层） | 未区分 | PROF-18 setdefault；覆盖需 `override=true` + managed/cli | **覆盖（override）+ 强制可见**：profile 显式声明 > 父进程隐式继承；`--explain.overrides_env[]` 列出全部被覆盖的继承变量；项目目录 profile 禁用凭证类变量名（PROF-22） | 项目 profile 可改用户 `HTTPS_PROXY`——靠信任时的 diff 摘要 + 黑名单 + explain 可见控制 |
| **D9** | 哈希锚定对象 | 文件 sha256 | 脱敏规范形式（key 排序、去注释） | 规范化 IR sha256，覆盖闭包，路径归一，三端同哈希 | **规范化 IR 的 sha256，覆盖 extends 闭包，路径按 C-P2 logical 归一、LF、去注释、key 排序**（t3 方案；t2 的「脱敏」在只有句柄的世界里是空操作，因为文件里本来就没有秘密值） | 规范化算法本身成为契约（§7.3） |
| **D10** | 语言变量（`let` 常量）初值 | ✓ 进（不可变常量） | 未涉及 | 未涉及 | **不做。** profile 向脚本注入词法名字违反 C-S7「词法作用域 + 显式 import」；需要跨脚本常量用 env 或模块 | 无 |
| **D11** | `tools.<name>` 的语义 | `version = "^14"` 版本断言 | 未涉及 | `= path` 显式可执行文件路径 | **MVP：版本断言**（`version` + 可选 `required`）；v2：加 `path` + 显式 `tools.X` 调用语法。两者合并为 `[tools.<name>]` 表 | v1 不能在 profile 里指定项目工具路径 |
| **D12** | 禁止字段的错误码 | `E_PROFILE_UNKNOWN_KEY` 通用 | 按规则分码（R-P1~10） | 分码：`E_PROFILE_ALLOW_FIELD / MODE_ESCAPE / ALIAS / PATH` | **统一为 `E_PROFILE_UNKNOWN_KEY`，`fix[]` 携带该键的专项替代写法；审计事件 `profile_rejected{reason, key}` 单独记录**（C-A1：`fix` 才是可行动部分；一个键一个码是没有消费者的分类学） | 安全信号靠审计事件而非错误码承载 |

### 3.1 D1 展开：为什么 PATH 修改永不做

三条独立理由，任一条足够：

1. **C-A2 可重放被击穿。** 「同一 profile hash + 同一脚本 ⇒ 同结果」是 I2 的前提。PATH 前置目录后，实际执行的是**目录内容**，而 hash 只覆盖 profile 文件；目录里换了 `git`，hash 不变、结果变。版本断言（§10）只能覆盖被声明的工具。
2. **C-X1 名字 vs 二进制。** 鉴权规则匹配的是名字（`proc.exec git`）；PATH 劫持后「名为 git 的恶意程序」命中规则（t3 T2）。Windows 放大：`;` 分隔、大小写不敏感、`PATHEXT` 让 `git.cmd` 与 `git.exe` 竞争、相对 PATH 条目随 `--cwd` 变化。
3. **一个符号一个含义（C-S8）。** `path.pre` 与 `[tools.X]` 都表达「用哪个工具」，两者并存就是熵。

**替代路径**：MVP `[tools.<name>] version = "..."` 断言工具存在与版本；v2 `[tools.<name>] path = p"./tools/g"` + 显式 `tools.g` 调用——可审计、不改全局解析、鉴权按真实路径（C-P2 规则 5）。

### 3.2 D4 展开：为什么 MVP 没有能力字段

profile 是「会话环境预设」，策略是「谁可以做什么」。把 `deny/ask` 放进 profile 会让「环境」与「策略」混在一个文件、一套信任、一个 hash 里：换一个 profile 就换一套审批策略，这是 C-X7 审批疲劳治理要避免的。项目级策略的正当载体是管理策略/用户策略文件（C-X7），不是会话 profile。v2 若开放，P-1 是前置，且 `deny/ask` 仍不进 MVP 的 `[env]`/`[defaults]` 信任模型——它需要独立的审计与 explain 段。

---

## 4. 语法与 schema

### 4.1 【裁决】物理格式：TOML

三份报告一致（t2 允许 TOML/NUON，t3 只要求「无执行语义 + 可规范化哈希」）。TOML 的理由：训练语料极多（Cargo.toml / pyproject）、无引号地狱、解析器成熟、三端一致、与 C-D5 已把 TOML 列入 `from`/`to` 总线（同一格式总线可复用）。KDL 与自定义 DSL 因语料少、LLM 易混版本而否决。

**表达力边界（硬）：** 无表达式、无变量引用、无字符串插值、无条件、无平台分支。跨平台差异在 MVP 用**不同名的 profile** 解决（`jdk-win` / `jdk-mac`），v2 再评估 `[env] platform = { windows = "…", macos = "…" }` 显式字段。

### 4.2 完整示例（MVP 全字段）

```toml
# <workspace>/.shell/profiles/web-tests.toml
schema  = 1
summary = "packages/web 单测环境：production 配置、json 输出、limit 50"
extends = "base-node"                       # 可选：单亲，线性链

cwd = p"workspace:/packages/web"            # 绝对 typed path 或 workspace:/ 逻辑路径

[env]                                       # 值只能是字面字符串或整值 secret:// 句柄
NODE_ENV  = "production"
CI        = "1"
LOG_LEVEL = "warn"
GH_TOKEN  = "secret://ci/gh-token"          # 句柄，运行时在 exec 边界解析

[defaults.get]                              # 只能引用 describe 中 profile_overridable: true 的参数
limit = 50

[tools.rg]                                  # 断言，不是安装器
version  = "^14"
required = true
```

```toml
# <config-dir>/profiles/base-node.toml
schema  = 1
summary = "Node 项目通用：PATH 外部工具版本断言"
[tools.node]
version = ">=20"
```

**不合法示例（`profile check` 必拒）：**

```toml
schema = 1
[env]
PATH = "/c/tools/bin:$PATH"      # ✗ E_PROFILE_UNKNOWN_KEY? 不——PATH 是合法 env 名，但值含 "$PATH" 插值 ⇒ E_PROFILE_INTERPOLATION；且 PATH 类变量在 MVP 禁止 set（见 §8）
compat = true                    # ✗ E_PROFILE_UNKNOWN_KEY，fix: 解析期开关不进 profile（C-S2）
[capabilities]                   # ✗ E_PROFILE_UNKNOWN_KEY，fix: 策略走 C-X7 策略文件
allow = ["fs.write **"]
[defaults.rm]                    # ✗ 存在但 profile_overridable: false ⇒ E_PROFILE_PARAM_LOCKED
dry_run = false
```

### 4.3 文件位置、名字与查找顺序

| 位置 | Windows | macOS | Linux | 信任方式 |
|---|---|---|---|---|
| **用户目录** `<config-dir>/profiles/<name>.toml` | `%APPDATA%\<shell>\profiles\` | `~/Library/Application Support/<shell>/profiles/` | `~/.config/<shell>/profiles/` | 按位置信任（§7.1） |
| **项目目录** `<workspace-root>/.shell/profiles/<name>.toml` | 同左（目录名随语言定名，本文用 `.shell/` 占位） | 同左 | 同左 | **哈希信任**（§7.1） |
| **信任存储** `<data-dir>/profile-trust.toml` | `%LOCALAPPDATA%\<shell>\` | `~/Library/Application Support/<shell>/` | `~/.local/share/<shell>/` | — |

目录约定沿用 Nushell 三平台 config dir（t1 已核实）。`<shell>` 是产品名占位符。

**名字规则：** `^[a-z][a-z0-9-]{0,63}$`。只允许小写、数字、连字符——**消灭 Windows 大小写不敏感带来的名字歧义**，也禁止 `/`、`.`，使「名字 vs 路径」不存在二义。

**引用：** `--profile <name>`，**MVP 只接受名字，不接受路径**（路径形式推 v2，届时用独立的 `--profile-file` 而不是让 `--profile` 有两种含义）。`extends = "<name>"` 同样只接受名字。

**查找顺序（固定）：** 用户目录 → workspace 根的项目目录。**两处同名 ⇒ `E_PROFILE_NAME_AMBIGUOUS`**，fix：重命名其一。不做「前者遮蔽后者」——名字遮蔽是隐藏覆盖。

**`workspace:` 根：** 与 C-X1 策略路径 `workspace:/` 使用同一个根（v3 验收 5b 已定义）。

### 4.4 字段总表

| 字段 | 类型 | MVP | 合并类型 | 说明 |
|---|---|---|---|---|
| `schema` | int | ✓ 必备首键 | — | 当前只接受 `1`；缺失或不支持 ⇒ `E_PROFILE_SCHEMA` |
| `summary` | string | ✓ 可选 | 子覆盖父 | 作者写的一行人话，`profile list` 原样返回 |
| `extends` | string | ✓ 可选 | — | 单亲；名字查找同 §4.3；链上线性、无环 |
| `cwd` | typed path | ✓ 可选 | 子覆盖父 | 绝对路径或 `workspace:/…` |
| `[env]` | table<string> | ✓ 可选 | **逐 key 标量覆盖**（子覆盖父；父的其余 key 保留） | 值 ∈ {字面字符串, 整值 `secret://`} |
| `[defaults.<cmd>]` | table<string> | ✓ 可选 | 逐 `<cmd>.<flag>` 标量覆盖 | 只能引用 `profile_overridable: true` 的参数 |
| `[tools.<name>]` | table | ✓ 可选 | 逐 `<name>` 标量覆盖（整表替换） | `version`（semver 约束，可选）、`required`（bool，默认 true） |
| 其它任何键 | — | ✗ | — | `E_PROFILE_UNKNOWN_KEY` |

---

## 5. 合并与优先级

### 5.1 合并对象：extends 链

```
built-in 默认
   ▲ 覆盖
extends 根（链最底层）
   ▲ 覆盖
extends 中间层 …
   ▲ 覆盖
--profile 指向的 profile（叶子）
   ▲ 覆盖（本次调用）
cli flag / with-env / --cwd
```

**MVP 只需一种合并语义：标量覆盖（子覆盖父），作用在三类 key 上——`cwd`、`env.<KEY>`、`defaults.<cmd>.<flag>`、`tools.<name>`（整表）。** 没有列表、没有深合并：t1 的「有序列表拼接」因 PATH/imports 不做而消失；「记录浅合并」因每个 key 都写成点路径标量而退化为逐 key 覆盖。`[tools.<name>]` 是整表替换（version 与 required 必须来自同一层，避免「半层来自 A 半层来自 B」）。

**同层重复 key：** TOML 本身不允许同表重复 key（解析期报错），无需另设 `E_PROFILE_DUP_KEY`。

### 5.2 被覆盖者必须可见（I3）

`--explain --format json` 输出两张表：`effective`（每个值带 `source{layer, path, line, sha256}`）与 `shadowed`（全部被覆盖的条目，带 `overridden_by`）。`shadowed` 只在 `--explain` 中显示，不进常规输出（token 经济）。

**升级为 `check` warning 的情形**（安全相关永不该悄悄改）：
- `cwd` 被 extends 祖先声明、又被叶子覆盖：`W_PROFILE_SHADOW cwd`（agent 以为在 A 实际在 B）。
- `env` 中被覆盖的 key 属于「行为开关类」名字（`NODE_ENV`、`CI`、`DEBUG`、`LANG`/`LC_*`）：`W_PROFILE_SHADOW env.<KEY>`。
- `defaults` 被覆盖：`W_PROFILE_SHADOW defaults.<cmd>.<flag>`，因为 agent 通过 `describe` 看到的是 schema 默认值，而实际生效的是第三者。

`--strict` 升 error。**不存在关闭来源追踪的开关**（I3）。

### 5.3 flag 等价不变量（I2）的可测形式

对任意 profile 与任意脚本：`--explain` 输出的 `effective.cwd`、`effective.env_diff.set`、`effective.defaults` 作为 `--cwd` / `--env` / 显式参数重传（不带 `--profile`），执行结果三端逐字节相同。`tools` 段不参与等价——它只决定「是否允许运行」。

---

## 6. 作用域：什么进 profile，什么不进

| 作用域 | 进？ | 理由 / 对照 |
|---|---|---|
| **env** | ✓ 核心用例 | direnv / Nushell / Bash 都有；值只能是字面或 `secret://` |
| **cwd** | ✓ | §3.5 的 `--cwd` 的 profile 化，t2 量化中最贵的一项（20 tok/调用） |
| **命令默认参数 `[defaults.<cmd>]`** | ✓ 仅内置命令 | 只能引用 `describe <cmd>` 中已存在且 `profile_overridable: true` 的 flag；**外部程序的默认参数不做**（那是 wrapper，PROF-16） |
| **工具断言 `[tools.<name>]`** | ✓ | C-P6 工具矩阵契约的声明式表达；断言不是安装器 |
| **别名 / 函数 / wrapper / 命令名映射** | ✗ 永不做 | C-S8（别名不进文法）、C-S2、SEC-04；t3 T5；`describe` 输出必须与无 profile 时逐字节一致 |
| **PATH 任何形式修改** | ✗ 永不做 | D1 |
| **任意脚本 / `source` / 启动钩子** | ✗ 永不做 | I1；direnv FAQ 自证脚本式导不出别名/函数，并没有真正更多表达力 |
| **解析期开关（`compat` / `syntax` / `dialect` / strict 模式）** | ✗ 永不做 | C-S2 直接推论：若 profile 能设 `compat = true`，同一段文本的含义取决于 `--profile` |
| **能力 allow / deny / ask / 审批模式** | ✗ MVP 不做；allow 永不做 | D4 |
| **语言变量初值（`let` 常量）** | ✗ 永不做 | D10；违反 C-S7 |
| **`imports`** | ✗ 不做 | profile 向脚本注入词法名字 = 脚本含义依赖 profile；模块由脚本显式 import |
| **秘密值** | ✗ 只进引用 | §9 |
| **时间/随机（`--at` / `--seed`）** | v2 | 强化可重放，但增加 MVP 面；先用 flag |
| **输出渲染偏好（颜色、banner）** | ✗ | C-D7：非 TTY 强制 machine，profile 不能把 agent 调用变成 human 输出；`--format` 固定 `profile_overridable: false` |

---

## 7. 生命周期与信任

### 7.1 信任根：位置决定信任方式（D6）

| 来源 | 信任方式 | 理由 |
|---|---|---|
| 用户配置目录 `<config-dir>/profiles/` | **按位置信任**：该目录是用户的信任根；谁能写它由 C-X1 `fs.write` 策略管（通常是 `ask`）。仍强制通过 `profile check` | 等同 `~/.config` 其它文件；要求用户对自己写的文件再哈希确认一次是 t3 警告的审批疲劳 |
| 项目目录 `<workspace>/.shell/profiles/` | **哈希信任**：`profile trust <name>` 记录 `(canonical_path, sha256, trust: user, at)`；文件内容变 ⇒ 闭包 hash 变 ⇒ `E_PROFILE_STALE_ALLOW`，该层**零条目生效** | 仓库自带的、会被 agent 解释的输入 = 供应链输入（t3 T1，`.vscode/tasks.json` / `.idea` CVE 级先例） |
| extends 链跨根 | **每个文件独立判定**：链上所有项目目录文件都必须哈希信任；用户目录文件按位置信任 | 根信任不向下继承（PROF-06） |

**symlink：** 项目目录 profile 若是 symlink 且目标在 workspace 外 ⇒ 视为不可信，即使路径在已信任目录内；`profile trust` 对此拒绝并给 fix。

### 7.2 三阶段分离与状态机

```
profile 文本 ──parse──▶ 声明式 IR（纯函数、零副作用、schema 校验、秘密扫描）
                           │
                           ├─ 校验失败 ──▶ 结构化错误（C-A1），不加载，退出码 2，审计 profile_rejected
                           │
                           └─ 通过 ──▶ 计算 H = sha256(canonical IR ∪ extends 闭包)
                                          │
                          ┌────────────────┼─────────────────┐
                          ▼                ▼                   ▼
                   用户目录文件        项目目录 + 信任存储       项目目录 + 未信任
                   （按位置信任）      命中 H ⇒ 生效            ⇒ fail-closed
                                                           E_PROFILE_UNTRUSTED + data.summary
```

**状态：** `draft`（文件刚写）→ `unallowed`（项目目录、未信任）→ `trusted@H`（`profile trust`）→ `active`（本次调用内生效；无持久「切换」）→ 文件变 ⇒ `stale`（回到 unallowed）。调用结束后无持久状态，下次调用重新判定。

**fail-closed 细节：** agent 路径（非交互、无 TTY）未信任 ⇒ 不加载、退出码 2、`data.summary` 给出「将生效的摘要」（env **键名**、cwd、defaults、tools）供上层 agent / harness 决定是否请求人类确认。**校验器自身崩溃 = 不加载 profile**（对照 Claude Code hooks 默认失败放行的反面教材）。

**`profile trust` 本身不弹窗。** 在非交互路径它就是一条显式命令；它写信任存储 = 对 `<data-dir>` 的 `fs.write`，由 C-X1 现有策略裁决（通常 `ask`）。不另造一套确认机制。信任前打印摘要（尤其 env 键名、cwd、tools）。

### 7.3 哈希规范化（D9，成为契约）

`H = sha256(canonical_IR)`，规范化规则：
- IR 序列化为 canonical JSON（key 按字节序排序、无空白、UTF-8、LF）。
- 路径：typed path 按 C-P2 规则转为 logical 形式（`/c/x`、`C:\x`、`C:/x` → 同一值；已解 `..`；按平台大小写规则归一）。
- 注释、空白、键顺序、换行风格（CRLF/LF）**不参与**。
- `extends` 闭包：每个文件的 canonical IR 并入根哈希（`H_root = sha256(H_leaf ∪ H_parent ∪ … ∪ 边)`），顺序按链。

**验收：** 同一 profile 的六份等价副本（CRLF/LF × 三种路径写法）在三端 `profile hash` 输出完全相同（t3 A5）。

### 7.4 操作

| 操作 | 命令 | 语义 | 幂等 |
|---|---|---|---|
| 创建 | `profile new <name> --scope user\|project` | 写入含 `schema = 1` 的骨架 | ✓ |
| 校验 | `profile check <name>` | 纯静态（§11 全部规则）；零副作用 | ✓ |
| 哈希 | `profile hash <name>` | 输出 `H`（闭包） | ✓ |
| 信任 | `profile trust <name>` | 打印摘要 → 写信任存储 | ✓ |
| 撤销 | `profile revoke <name>` | 删除信任条目 | ✓ |
| 列表 | `profile list --format json` | `name / hash / extends / summary / keys / trust`，**不返回值** | ✓ |
| 查看 | `profile show <name>` | 全文（按需，≈ 70–150 tok） | ✓ |
| 使用 | `--profile <name>` / `session create --profile` | 本次调用的一层 | — |

`profile list --format json` 最小 schema：

```json
{
  "schema": "shell.profile.list.v1",
  "profiles": [
    {"name": "web-tests", "hash": "sha256:9f3a…c2", "extends": "base-node",
     "summary": "packages/web 单测环境…", "keys": ["cwd", "env", "defaults", "tools"],
     "trust": "user@sha256:9f3a…c2"}
  ],
  "active": null
}
```

**发现成本原则（t2）：** 不调用 = 0 token。harness 的 system prompt 只写一句「可用 profile 用 `profile list --format json` 查询」，**绝不内联清单**——清单会变，内联会破坏 system prompt 的前缀缓存。

---

## 8. 与 C-X1 能力鉴权的交互

**MVP：零交互。** profile schema 没有能力字段（D4）。profile 设的 cwd / env 仍然受 OS 沙箱与能力系统约束——**信任 profile ≠ 执行边界**（VS Code 文档承认「Workspace Trust 不能防恶意扩展」，同理）。

**`secret://` 句柄的解析是一次能力使用：** 解析时走 C-X5 具名能力；未授予 ⇒ 动作边界 `E_SECRET_CAP_DENIED`，fix：「授予具名能力 `ci/gh-token` 或移除该 env 条目」。

**P-1 能力单调收窄原则**（v2 任何能力相关扩展的前置）：`EffectiveCaps = BaseCaps ∩ ProfileRestrictions`；任何层级不得新增/扩大 allow、不得删除 deny/ask、不得切换到更宽松的审批模式；项目级 schema 永不提供 `allow`；管理策略 deny 先于一切 profile 字段求值（SEC-08）。

**PATH 劫持的间接放宽路径已被 D1 关闭**；别名/wrapper 路径已被 §6 关闭。因此 C-X1 的「包装器/exec 感知」不因 profile 新增负担。

---

## 9. 秘密处理（对齐 C-X5 / t6）

1. **只引用不包含。** env 值只能是字面字符串，或**整值** `secret://[a-z0-9._/-]+` 句柄（不允许嵌入字符串中，如 `"Bearer secret://x"` ⇒ `E_PROFILE_SECRET_HANDLE_EMBEDDED`）。
2. **解析期扫描是闸门。** 每个字符串值做秘密模式匹配（复用 C-A5 对 idempotency key 的同一套模式库：高熵串、`sk-`/`ghp_`/`AKIA` 前缀、`=` 后长 base64）⇒ `E_PROFILE_SECRET_LITERAL`，fix：「改用 secret:// 句柄」。
3. **凭证类变量名黑名单（项目目录 profile）。** `*_API_KEY`、`*_TOKEN`、`AWS_*`、`ANTHROPIC_*`、`NPM_TOKEN`、`HTTPS_PROXY`、`SSH_AUTH_SOCK` 等 ⇒ `E_PROFILE_CREDENTIAL_REF`，即使值是句柄——「项目配置把用户凭证送到项目指定的地方」是已发生的攻击类别（Claude Code MCP 先例）。用户目录 profile 不受限，但展开值进 `--explain` 时走同一 redact-before-log 管道。
4. **注入位置：exec 边界。** 句柄在**生成子进程 env 时**解析并注入；**不进入**语言的 `$env` 命名空间（脚本读 `$env.GH_TOKEN` 为 unset——脚本不该搬运秘密）、`--explain`（只显示句柄）、trace、会话快照、replay log、审计 `raw_text`。审计只记「使用了 secret `ci/gh-token`」（SEC-23）。
5. **快照 / replay 以句柄形式序列化**，重放时重新解析；秘密轮换不影响 profile hash（hash 对句柄计算，句柄就是内容）。

---

## 10. 命令默认参数与工具断言

### 10.1 三层默认值与 `profile_overridable`

| 层 | 例子 | 来源 | 何时确定 |
|---|---|---|---|
| T1 schema 默认 | `--limit` 默认 100 | 命令签名（C-D4） | 发布时冻结 |
| T2 profile 默认 | `[defaults.get] limit = 50` | profile 文件 | 会话引用时 |
| T3 显式参数 | `--limit 100` | 调用者 | 本次调用 |

优先级 **T3 > T2 > T1**。T2 只能覆盖 `describe <cmd> --format json` 中 `profile_overridable: true` 的参数：

```json
"params": [
  {"name": "--limit",  "type": "int",  "default": 100, "profile_overridable": true},
  {"name": "--dry-run","type": "flag", "default": "auto(L3+)", "profile_overridable": false}
]
```

**规则：**
- 默认 `false`（命令作者显式声明才开放）；MVP 基线数据命令的 `--limit` / `--budget` 声明为 `true`。
- 固定 `false`：安全闸门类（`--dry-run`、`--commit`、`--trusted`）、可重入性类（`--assume-idempotent`）、`--format`（C-D7）、`--at`/`--seed`、所有 `repeatable` 参数（避免合并语义）。
- profile 试图覆盖 `false` 参数 ⇒ `E_PROFILE_PARAM_LOCKED`，fix：「`--dry-run` 不可由 profile 设置」。否则 profile 就是绕过 C-A4 的后门。
- 引用不存在的 flag ⇒ `E_PROFILE_UNKNOWN_FLAG`，fix 按编辑距离给候选（C-S10）。

**可见性：** 输出 envelope 带 `profile_applied.defaults: ["get.limit"]`，让 agent 知道「limit 是 profile 定的」；`--explain.overrides[]` 列出 T3 覆盖 T2 的每一项（`winner: "cli"`）。

### 10.2 工具断言（D11）

`[tools.<name>]`：`version`（semver 约束）、`required`（bool，默认 `true`）。激活时用 C-P6 `command.exists()` + 版本探测（默认 `--version`，取首个 semver；v2 允许 `version_args` 覆盖）。不满足 ⇒ 结构化拒绝 `E_PROFILE_TOOL_UNMET` + `fix[]`（`install` 提示 / `relax constraint`），**不自动安装**（安装有副作用，不属于配置层）。

断言对 **内置基线工具**（发布方矩阵）与**外部工具**（探测）同样适用；内置工具不满足 ⇒ 这是构建期错误，报 `E_TOOL_MATRIX_DRIFT`（C-P6 已有语义）。

---

## 11. 可重放与 `--explain` / `--trace` 契约

### 11.1 `--explain --format json`（profile 生效时）

```json
{
  "schema": "shell.explain.v1",
  "profile": {
    "name": "web-tests",
    "hash": "sha256:9f3a…c2",
    "source": "file:.shell/profiles/web-tests.toml",
    "chain": ["base-node@sha256:71b0…", "web-tests@sha256:9f3a…"],
    "trust": "user"
  },
  "effective": {
    "argv": ["get", "items", "--limit", "50"],
    "cwd": "workspace:/packages/web",
    "env_diff": {
      "set":   {"NODE_ENV": "production", "CI": "1", "LOG_LEVEL": "warn", "GH_TOKEN": "secret://ci/gh/token"},
      "unset": []
    },
    "defaults": {"get": {"limit": 50}},
    "tools":   {"node": ">=20", "rg": "^14"}
  },
  "sources": [
    {"key": "cwd",              "value": "workspace:/packages/web", "source": {"layer": "profile", "path": ".shell/profiles/web-tests.toml", "line": 6, "sha256": "9f3a…"}},
    {"key": "env.NODE_ENV",     "value": "production",             "source": {"layer": "profile", "path": ".shell/profiles/web-tests.toml", "line": 9, "sha256": "9f3a…"}},
    {"key": "tools.node",       "value": ">=20",                   "source": {"layer": "extends",  "path": "<config-dir>/profiles/base-node.toml", "line": 4, "sha256": "71b0…"}}
  ],
  "shadowed": [],
  "overrides": [
    {"param": "get.limit", "profile_value": "50", "cli_value": null, "winner": "none"},
    {"env": "CI", "inherited_value": "false", "profile_value": "1", "winner": "profile"}
  ],
  "session": null,
  "secrets_redacted": ["env:GH_TOKEN"],
  "legacy_rc_pointers": {"BASH_ENV": null, "ENV": null}
}
```

**硬要求：**
1. `env_diff` 而不是全量 env（省 token、不泄漏宿主信息）；MVP 无 PATH 操作故只有 `set/unset`，无 `prepend`。
2. `overrides` **无条件**列出：(a) T3 覆盖 T2 的参数；(b) profile 覆盖**父进程继承 env** 的每一个 key（D8）——`inherited_value` 若属凭证类名字则显示 `"<redacted>"`。
3. `shadowed` 列出 extends 链上被覆盖的全部条目。
4. `source` 指向会话时为 `"session:build1"`，`session` 段输出 `profile_declared / session_drift / cli_override` 三列（§2.3 规则 2）。
5. `legacy_rc_pointers`：报告是否检测到 `BASH_ENV` / `ENV`（不消除，但必须可见，对齐 C-A2 无隐藏状态；PROF-07）。
6. **`--trace` 是 `--explain` 的运行时版，格式相同、必须一致**（C-A4：plan/apply 共享校验路径）。trace 追加进 C-X6 审计链。

### 11.2 重放

四元组 `(argv, cwd, env_diff, profile_hash)` 足以重放；profile 内容不进 replay log（hash 即版本）。`--replay <log>` 时重新解析 profile：`H` 相同 ⇒ 结果一致；不同 ⇒ `E_PROFILE_HASH_MISMATCH`，fix：「按原 hash 继续（需原文件）/ 用新 profile 重建 / 显式 `--accept-profile-drift`（审计标记）」。replay log 格式本身是 v3 §5.2-5（v2），但 profile_hash 字段从现在起预留。

### 11.3 「profile 已生效」必须在输出中可见（t2 L-A）

非 TTY 机器输出的 envelope 默认带 `"profile": "web-tests@9f3a"`（≈ 6 tok）。这是「agent 以为在裸环境却带 profile」场景的唯一信号；harness 层可折叠。交互 REPL 渲染 `[web-tests]` 提示符前缀（不进 agent 路径）。**不提供关闭该字段的开关**（I3）。

### 11.4 审计（C-X6）

每条命令的审计记录新增 `profile: {name, source, path, sha256, trust}`；会话级事件 `profile_loaded {summary: 脱敏键名、cwd、defaults、tools}` 与 `profile_rejected {reason, key?}`（后者是高信号安全事件：项目 profile 试图写 `allow` / `alias` / `PATH`）。

---

## 12. `profile check` 规则表（零副作用）

错误结构遵循 C-A1 `{code, message, fix[], span, data}`；退出码 2。t2 的「R-P1~R-P5 是 MVP 前置」采纳为：下表 E 级规则全部是 MVP 前置。

| 规则 | 级别 | 错误码 | fix 示例 |
|---|---|---|---|
| `schema` 缺失或 ≠ 1 | E | `E_PROFILE_SCHEMA` | 「首行写 `schema = 1`」 |
| 未知键（含 `compat`/`capabilities`/`path`/`alias`/`imports`/`vars`…） | E | `E_PROFILE_UNKNOWN_KEY` | 针对性：「PATH 不进 profile，用 `[tools.<name>]`」/「策略走 C-X7 策略文件」 |
| 字符串值含 `$NAME`、`${…}`、`{{…}}` 等插值 | E | `E_PROFILE_INTERPOLATION` | 「profile 无插值；PATH 类用 `[tools.X]`」 |
| 值非法：typed path 语法（C-P2） | E | `E_PROFILE_PATH_INVALID` | — |
| `cwd` 既非绝对亦非 `workspace:/` | E | `E_PROFILE_PATH_INVALID` | 「写绝对路径或 `workspace:/…`」 |
| `env` 键名非法或大小写冲突（`Path` 与 `PATH`） | E | `E_PROFILE_ENV_KEY` | 「env 键唯一（大小写不敏感比较）」 |
| `env` 中出现 `PATH`/`Path`、`PATHEXT`、`SHELL`、`BASH_ENV`、`ENV`、`NIUBASHRC` 类键 | E | `E_PROFILE_ENV_RESERVED` | 「PATH 由工具断言承载；rc 指针类变量永不进 profile」 |
| 整值含 `secret://` 但嵌入字符串 | E | `E_PROFILE_SECRET_HANDLE_EMBEDDED` | 「句柄必须整值」 |
| 秘密模式扫描命中 | E | `E_PROFILE_SECRET_LITERAL` | 「改用 secret:// 句柄」 |
| 项目目录 profile 引用凭证类变量名 | E | `E_PROFILE_CREDENTIAL_REF` | 「凭证由用户目录 profile 或能力系统提供」 |
| `extends` 名字不存在 | E | `E_PROFILE_NOT_FOUND` | 编辑距离 ≤ 2 候选 |
| `extends` 成环 | E | `E_PROFILE_EXTENDS_CYCLE` | 列出环路径 |
| 两处同名（用户目录 / 项目目录） | E | `E_PROFILE_NAME_AMBIGUOUS` | 「重命名其一」 |
| `defaults.<cmd>` 不是内置命令 | E | `E_PROFILE_UNKNOWN_CMD` | 「外部程序默认参数不做（wrapper）」 |
| `defaults.<cmd>.<flag>` 不存在 | E | `E_PROFILE_UNKNOWN_FLAG` | 编辑距离候选 |
| 参数 `profile_overridable: false` | E | `E_PROFILE_PARAM_LOCKED` | 「`--dry-run` 不可由 profile 设置」 |
| `tools.<name>.version` 非 semver 约束 | E | `E_PROFILE_SEMVER` | — |
| `cwd` 被 extends 祖先声明又被叶子覆盖 | W（`--strict` E） | `W_PROFILE_SHADOW` | 「删除祖先的 cwd 或叶子的 cwd」 |
| `defaults` 被覆盖 | W | `W_PROFILE_SHADOW` | 同上 |
| 行为开关类 env 被覆盖 | W | `W_PROFILE_SHADOW` | 同上 |
| **运行时**：项目目录 profile 未信任 / hash 变 | E | `E_PROFILE_UNTRUSTED` / `E_PROFILE_STALE_ALLOW` | 「`profile trust <name>`」+ `data.summary` |
| **运行时**：`--profile` 与 session 绑定冲突 | E | `E_PROFILE_CONFLICT` | 「销毁重建 session 或去掉 --profile」 |
| **运行时**：工具断言不满足 | E | `E_PROFILE_TOOL_UNMET` | 「install / relax constraint」 |
| **运行时**：replay hash 不符 | E | `E_PROFILE_HASH_MISMATCH` | 三选一（§11.2） |
| `check <script> --profile X`：profile 设 cwd 且脚本含顶层 `cd` | W | `W_CD_UNDER_PROFILE` | 「当前 cwd 由 profile 设为 …；`..` 将相对它解析。如需根请用绝对路径」 |

**性能（C-P7 预算内）：** 单次调用解析 + 合并 + 哈希校验 5 层以内 p95 ≤ 5 ms（三端各 100 次）；缓存 key = 链上各文件 `(path, mtime, size)`，命中后仍校验 sha256（mtime 只用于跳过读取，不用于信任）。

---

## 13. MVP / v2 / 不做

### 13.1 MVP（profile 最小版）

| # | 项 |
|---|---|
| 1 | TOML 文件，`schema = 1`；字段：`summary / extends / cwd / [env] / [defaults.<cmd>] / [tools.<name>]` |
| 2 | `--profile <name>` 唯一入口（只接受名字）；查找顺序 用户目录 → workspace 项目目录；同名 ⇒ 错误 |
| 3 | `extends` 单亲线性链；闭包哈希 |
| 4 | 三阶段分离：parse → trust → apply；项目目录哈希信任，用户目录位置信任；fail-closed `E_PROFILE_UNTRUSTED` + 摘要 |
| 5 | `profile new / check / hash / trust / revoke / list / show` |
| 6 | `--explain` / `--trace` 契约扩展（§11.1）；envelope `"profile": "name@hash8"` |
| 7 | `describe` 参数 `profile_overridable`；安全闸门固定 `false` |
| 8 | 秘密：`secret://` 句柄 + 解析期扫描 + 凭证名黑名单 + exec 边界注入 |
| 9 | `session create --profile` 绑定；冲突错误；drift > profile 三层可解释 |
| 10 | `profile check` 规则表全部 E 级 + 3 条 W |
| 11 | 审计：`profile{…}` 字段 + `profile_loaded/rejected` 事件 |
| 12 | 三端同哈希；`profile hash` 命令 |

### 13.2 v2

| 项 | 说明 |
|---|---|
| `[tools.<name>] path` + 显式 `tools.X` 调用语法 | 项目工具目录的正当载体（替代 PATH 前置） |
| `--profile-file <path>` | 显式路径引用（与 `--profile` 名字引用分开，一个符号一个含义） |
| 多个 `--profile`（后者覆盖前者） | MVP 用 `extends` 替代 |
| `session rebind --profile` | MVP 销毁重建 |
| 能力 `deny/ask` 进 profile | **前置 P-1**；独立 explain 段与审计 |
| `[env]` 平台分支表 / `env-inherit:NAME` | 附带 R-P1 解析规则（只能引用基线 env ∪ 先声明 key） |
| `--at` / `--seed` 的 profile 化 | 强化可重放 |
| repeatable 参数的 profile 合并语义 | `overrides.merge[]` |
| 信任过期 / `profile trust --prune` / 公钥签名信任 | t3 PROF-08/10 |
| 远程 `include` | 必须带 `<url>#<integrity-hash>`，存 CAS；默认关 |
| 交互 REPL 的默认 profile | REPL 层显式设置，不进 agent 路径 |
| replay log 中 profile_hash 字段落盘 | 与 v3 §5.2-5 同期 |

### 13.3 不做（永不做）

| 不做项 | 理由 |
|---|---|
| **任何自动发现 / 自动加载**（目录触发、user/system 层默认加载） | I1；BASH_ENV / direnv / zsh 按调用类型分层的反面教材 |
| **通过继承环境变量选择 profile**（`SHELL_PROFILE=…`） | 亲手造出 `BASH_ENV`（PROF-07） |
| **PATH 任何形式修改** | D1 |
| **别名 / 函数 / wrapper / 命令名映射 / 外部程序默认参数** | C-S2/C-S8/SEC-04；t3 T5 |
| **能力 `allow`（任何层级）与审批模式切换** | P-1；profile 不是审批器 |
| **解析期开关** | C-S2 |
| **脚本片段 / `source` / 启动钩子 / `imports`** | I1、C-S7 |
| **语言变量初值** | D10 |
| **用本语言写配置（Nushell 路线）/ 远程无哈希 include** | 配置是数据 |
| **关闭来源追踪或 envelope profile 标记的开关** | I3；对照 v3 删除 `check --no-check` |
| **自动安装缺失工具** | 安装有副作用，不属于配置层 |

---

## 14. 与 v3 的整合方式

**【裁决】独立文档 + v4 增量，不把全文塞进 FINAL-REPORT-v4。** 理由：profile 是一个有完整语法/信任/契约的子系统（本文约 400 行），塞进 v4 会稀释 §5 的「26 条」结构；独立文档便于 v2 迭代而不动 v3 正文。v4 做以下最小增量：

| v4 位置 | 增量 |
|---|---|
| §2.3 C-A2 | 加一句：「profile 时以 `(argv, cwd, env_diff, profile_hash)` 四元组为重放单元；见 PROFILE-SPEC §11」 |
| §3.5 裁决 | 加一段「profile 与 session：profile = 静态意图，session = 动态事实，flag = 本次意图；`cli > session drift > profile`；session 可绑定 profile」 |
| §5.1 新增第 27 条 | **profile 最小版**（§13.1 的 12 项），理由：「把 §3.5 承认的状态税从每调用改为每会话，是 §3.5 裁决能长期维持的前提；全部依赖（TOML 总线 C-D5、`check`、`--explain`、C-X5、C-P6）均已在 MVP」 |
| §5.1 第 11 条修订 | `describe` 参数 schema 增加 `profile_overridable: bool` |
| §5.1 第 14 条修订 | `--explain`/`--trace` 增加 `profile / sources / shadowed / overrides / secrets_redacted / legacy_rc_pointers` 段；envelope 带 `profile` |
| §5.1 第 24 条修订 | `session create --profile <name>` 绑定；元数据记 `profile_hash` |
| §5.2 新增第 17 条 | profile v2 项（§13.2） |
| §5.3 不做清单 | 新增 §13.3 的 11 条 |
| §7 验收 | 新增 25–30（§16） |
| §10 交付索引 | 新增 PROFILE-SPEC.md 与 10/11/12 三份研究 |

---

## 15. 跨平台注意事项

| 项 | 规则 |
|---|---|
| **路径** | `cwd` 与一切路径字段用 typed path（C-P2），`--explain` 以 logical 形式输出；`workspace:/` 根与 C-X1 策略同根；**profile 内禁止平台原生分隔符拼接**（无插值已从语法上杜绝） |
| **哈希归一** | §7.3；`/c/x`、`C:\x`、`C:/x` 三写法同哈希；CRLF/LF 同哈希；Windows 大小写归一按平台规则（NTFS 不敏感）但 logical Path 已解 `..` 与 symlink 后再归一 |
| **env 键名** | Windows env 大小写不敏感 ⇒ profile 内禁止大小写冲突的键（`E_PROFILE_ENV_KEY`）；POSIX 大小写敏感 ⇒ 同一 profile 三端语义一致 |
| **PATH** | 不做，故 `;` vs `:` 分隔符问题（C-P4）在 profile 层不存在 |
| **工具探测** | `[tools.X]` 版本探测按 C-P6 发布方矩阵；Windows 上 `X.cmd`/`X.bat` 与 `X.exe` 的解析由运行时 `command.exists()` 统一（PATHEXT 不由 profile 暴露） |
| **目录** | §4.3 三平台目录表；用户目录位置信任依赖该目录的写权限模型（Windows `%APPDATA%` 用户级、POSIX `~/.config` 用户级） |
| **秘密注入** | exec 边界注入子进程 env：POSIX 用 `execve` envp，Windows 用环境块；均不经过 shell 字符串拼接 |
| **退出码** | 全部 profile 错误退出码 2（C-P8 用法/策略错误） |

---

## 16. 验收（新增 25–30，挂到 v3 §7）

| # | 验收项 | 对应 |
|---|---|---|
| 25 | **flag 等价**：任意 profile，`--explain` 的 `cwd / env_diff.set / defaults` 作为显式 flag 重传，同一脚本三端输出逐字节相同 | I2 |
| 26 | **默认无 profile**：无 `--profile`、无 session 绑定时，即使 workspace 存在 `.shell/profiles/*.toml`，`--explain.effective == built-in`，别名数 0，与 t3 实测一致 | I1、§2.5 |
| 27 | **信任 fail-closed**：未信任的项目目录 profile ⇒ 退出码 2、`E_PROFILE_UNTRUSTED`、脚本未执行、`data.summary` 含 env 键名/cwd/defaults；`profile trust` 后改一个字节 ⇒ `E_PROFILE_STALE_ALLOW`，零条目生效 | §7.2、t3 A1/A2 |
| 28 | **schema 红线**：项目 profile 分别写 `[capabilities] allow`、`alias`、`PATH` 前置、`compat = true`、`[defaults.rm] dry_run = false` ⇒ 五次 `check` 均退出码 2，`fix[]` 给替代写法；审计出现 `profile_rejected{key}` | D1/D4/D12、t3 A3 |
| 29 | **秘密零残留**：含字面 `ghp_sentinel_…` ⇒ `E_PROFILE_SECRET_LITERAL`；改为句柄后，哨兵在 stdout/stderr/trace/审计/快照 `grep` 0 命中；`$env.GH_TOKEN` 在脚本内为 unset；项目 profile 引用 `${ANTHROPIC_API_KEY}` ⇒ `E_PROFILE_CREDENTIAL_REF` | §9、t3 A4 |
| 30 | **三端同哈希 + session 叠加**：六份等价副本（CRLF/LF × 三路径写法）三端 `profile hash` 相同；session 内 `cd /x` 后以 `cwd = /y` 的 profile 调用 ⇒ 实际 cwd `/x`，`--explain` 同时列 `profile_declared:/y` 与 `session_drift:/x`；`--session A --profile B` ⇒ `E_PROFILE_CONFLICT` | §7.3、§2.3、t3 A5 |

另：合并 p95 ≤ 5 ms 计入 v3 验收 20 的冷启动预算。

---

## 17. 开放问题（本文不裁决）

1. **`profile_overridable` 的声明语法。** 本文只规定语义与默认 `false`；命令签名上如何标注（v3 §5.1-11 的签名设计未定）留给语言定名阶段。
2. **`.shell/` 目录名与 `<shell>` 产品名。** 占位。
3. **项目目录 profile 的 `--scope project` 创建是否应被 `check <script>` 的 workspace 信任模型额外门控**（与 v3 §3.4 分层叠加的交互），待 Windows 合格沙箱边界（开放问题 9）落地后评估。
4. **profile 的 token 收益实测。** t2 的 89 tok/调用是经验估算；MVP 后应用真实 tokenizer 对 N=20/50/100 复测（t2 附录公式）。
5. **`extends` 深度上限。** 无环即可，但 `--explain` 的 `sources` 随深度线性增长；是否限制 ≤ 3 层待 token 实测。

---

## 18. 一页总结

profile 是**静态意图**，session 是**动态事实**，flag 是**本次意图**：`cli > session drift > profile > extends 祖先`。profile 是**纯数据**（TOML，`schema = 1`，无插值），只含 `cwd / env / defaults / tools` 四类字段；别名、函数、脚本、PATH、能力字段、解析期开关、语言变量**永不做**。它**只显式按名引用**（`--profile <name>` 或 session 绑定），没有任何自动加载；项目目录的 profile 必须**按规范化 IR 的 sha256（覆盖 extends 闭包、三端同哈希）** 信任，未信任 fail-closed；用户目录的按位置信任。每个有效值可溯源，被覆盖者可见，无关闭开关；`--explain` 的 `cwd/env/defaults` 可作为 flag 逐字节重放。秘密只引用不包含，在 exec 边界注入。它作为 **v4 §5.1 第 27 条**进入 MVP，全部依赖已在 MVP 内。
