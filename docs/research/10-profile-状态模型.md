# 10 · 会话级 Profile 的状态模型与分层合并

> 作者：profile-state-modeler（shell 配置/状态模型专家）
> 日期：2026-12-01
> 输入：[FINAL-REPORT-v3.md](FINAL-REPORT-v3.md)（§3.5、C-A2、C-A6、C-F3、C-S2、C-X1、C-X5、C-P6、§5.1-24）、[04-Agent工效学.md](04-Agent工效学.md)（§4、§8）、[03-Niubash-兼容路线.md](03-Niubash-兼容路线.md)（F4、F7、非交互 rc 实测）
> 外部核实：GNU Bash Reference Manual 5.3 §6.2、zsh 5.9 文档 §5.1、Nushell Book「Configuration」、direnv 官网（含 allow 演示与 FAQ）
>
> **标注约定**：【事实】= 可追溯到一手文档或本目录实测；【判断】= 本报告的设计推理；【裁决建议】= 建议纳入 v4 的裁决，列出代价。
> **本文只研究状态模型层**：profile 的语法细节、安全鉴权细节、与其它工具（mise/asdf）的集成由其它分报告负责；本文在第 4 节给出语法候选的比较只为回答「状态模型对语法的要求」，不替语法组做最终决定。

---

## 0. 结论速览（供 v4 综合直接取用）

| # | 结论 | 性质 |
|---|---|---|
| 1 | **profile 是「声明式的、纯数据的、可版本锁定的配置集」，不是 session 的实例，也不是 session 的运行时状态。** 二者是正交的两层：profile = 静态意图（"我要什么环境"），session = 动态状态（"上次执行到哪了"）。二者可独立使用，也可组合。 | 【裁决建议】 |
| 2 | **profile 的展开是「调用期纯函数」**：`effective = merge(built-in, system, user, project, profile, cli)`，输入是文件 + flag，输出是确定的 EffectiveConfig；无 session 时每次调用重算（成本 ≤ 几 ms，可缓存），有 session 时 profile 作为 session 的**初始化种子**，运行期 drift 由 session 自己承载并在 `--explain` 中单独显示。 | 【裁决建议】 |
| 3 | **分层合并的优先级不是「覆盖」而是「遮蔽 + 可见」**：高优先级层不删除低优先级层的条目，而是遮蔽；`--explain` 必须输出每个有效值的 `source`（哪一层、哪个文件、哪一行）与全部被遮蔽条目。这把 L2「静默错误零容忍」从「不静默报错」扩展到「不静默覆盖」。 | 【裁决建议】 |
| 4 | **profile 只能包含「数据」，不能包含「代码」**：env / 变量初值 / 命令默认参数 / cwd / PATH 前后缀 / 能力请求声明 / 工具版本约束 进；别名、函数、任意脚本、解析期影响（语法开关）不进。别名与函数通过「模块 + 显式 import」承载（C-S7），profile 只能声明 `imports: [...]`。 | 【裁决建议】 |
| 5 | **profile 文件必须通过 C-X1 同款「allow 机制」才能生效**（对照 direnv）：项目级 profile 来自仓库，等价于 direnv 的 `.envrc`——【事实】direnv 要求 `direnv allow .` 后才加载，且修改后需重新 allow。本规格应把 profile 文件视为**能力请求源**，首次使用 + 内容变更后都要求重新确认，确认记录内容哈希。 | 【裁决建议】 |
| 6 | **profile 中的秘密只能「引用」不能「包含」**：字段值形如 `secret://keychain/gh-token`，展开时由 C-X5 具名能力注入，profile 文件本身可进 git；`check` 对 profile 做 secret 模式扫描，命中即拒绝。 | 【裁决建议】 |
| 7 | **版本锁定是对「工具矩阵」而非「profile 格式」**：profile 格式本身带 `schema = 1`；真正需要锁定的是 profile 声明的 `tools.rg = "^14"` 约束，激活时用 C-P6 的 `command.exists()` + 版本探测校验，不满足则**结构化拒绝并给 fix**（不是静默跳过）。 | 【裁决建议】 |

---

## 1. 问题定义：profile 到底要解决什么

### 1.1 痛点复述（来自任务书与 R4）

agent 在单次会话中反复设置相同变量/参数/env：每次 `niu -c` 都要重传 `--cwd /repo`、`--env NODE_ENV=test`、`--env PATH=...`。R4 §4 已经把这定性为「状态要写在命令里才可重放」，这是正确的，但代价是 token：R4 §5 指出 token 是稀缺资源。profile 的目标是**把重复的状态声明提取成可命名的、可版本化的文件**，而**不破坏** R4 §4 与 v3 §3.5 已经赢下的确定性。

### 1.2 两条不可妥协的边界

- **C-A2 确定性与可重放**：同一 profile + 同一命令 ⇒ 同一 EffectiveConfig。profile 不能引入「取决于执行历史的值」（如 `$RANDOM`、`$(date)`），除非显式走 `--seed`/`--at`。
- **C-A6 显式会话模型**：默认每次调用新进程；profile **不得**成为变相的「隐式持久状态」。尤其不能像 Bash 的 `BASH_ENV` 那样，靠一个环境变量就自动加载一个脚本文件——【事实】Bash 手册 §6.2：「When Bash is started non-interactively … it looks for the variable `BASH_ENV` in the environment … and uses the expanded value as the name of a file to read and execute」。这正是 F4「别名/rc/插件不确定性」的根源之一：环境里有一个变量，行为就变了，而调用者看不见。

---

## 2. 必答 (1)：profile 与 `--session` 句柄的关系

### 2.1 先澄清两个概念

| 概念 | 是什么 | 变化频率 | 谁写 |
|---|---|---|---|
| **profile** | 一组声明的配置（env、默认参数、cwd、PATH、能力请求、工具约束） | 低；随项目/任务版本化 | 人或 agent 一次性写好，之后复用 |
| **session**（v3 §5.1-24） | 运行时状态句柄：cwd/env/变量的**当前值**，可查询、可销毁；v2 加快照/导入导出 | 高；每条命令都可能改 | 运行时 |

关键区别：profile 回答「我**希望**环境是什么」，session 回答「环境**现在**是什么」。二者有重叠（都涉及 env/cwd），但语义不同：前者是意图，后者是事实。

### 2.2 三种建模方案

#### 方案 A：profile 是 session 的声明式模板（模板/实例关系）

`session create --from-profile p` 时读取 profile，把值灌进 session；之后 session 自主演化，与 profile 脱钩。

- 优点：心智模型直观（类/对象）；session 天然有初始状态。
- 缺点：
  - **没有 session 就没有 profile**——这与 v3 §3.5「默认无状态」直接冲突：agent 大多数调用不开 session，那 profile 就用不上，痛点没解决。
  - 「脱钩」意味着 profile 改了 session 不会变，但 agent 可能期望它变；反之 session 内 `cd` 后 cwd 与 profile 声明不一致，产生「声明 vs 实际」的二义。
  - 快照（v2）会把 profile 的值固化进快照，profile 的版本信息丢失。

#### 方案 B：profile 是独立层，纯调用期展开（无需 session）

每次调用时 `effective = merge(..., profile, cli)`，profile 是分层合并中的一层，与 session 无关。session 若存在，只是**在 effective 之上再叠加运行时状态**。

- 优点：
  - 与 §3.5 完全对齐：无 session 时仍然每次调用是纯函数，profile 只是把「重复输入」变成「命名引用」。
  - 与 direnv 模型同构：direnv 在每个 prompt 前重算 env diff，无持久进程。
  - profile 改了立刻生效（下次调用），无「脱钩」问题。
- 缺点：
  - 有 session 时需要定义「profile 值」与「session 内已改值」谁优先（§2.4 回答）。
  - 每次调用都要读文件并合并——需要缓存（§5.4 给出）。

#### 方案 C：profile 是「具名的 flag 集合」（宏展开）

`--profile p` 等价于把 p 文件内容展开为 `--cwd X --env A=B ...`，profile 文件只是一堆 flag 的别名。

- 优点：实现极简，无需新的合并语义；与 C-S8「一个符号一个含义」一致——profile 不引入新的值类型。
- 缺点：
  - 无法表达「分层」：一个 profile 不能继承另一个，也不能表达「只覆盖 PATH 前缀，其余保留」这类细粒度合并。
  - 无法表达结构化数据（工具约束、能力请求），因为它本质是 flag 字符串。
  - 无法做版本锁定与 schema 校验。

### 2.3 比较

| 维度 | A 模板/实例 | B 独立层 | C flag 宏 |
|---|---|---|---|
| 无 session 可用 | ✗ | ✓ | ✓ |
| 与 §3.5 默认无状态对齐 | 弱（诱导开 session） | 强 | 强 |
| 可重放（C-A2） | 快照后失去 profile 版本 | ✓（profile 进 `--explain`） | ✓ |
| 分层合并 | 需在 create 时做 | 自然 | ✗ |
| 结构化字段（工具/能力） | 可 | 可 | 难 |
| 实现成本 | 中 | 中 | 低 |
| 心智模型 | 直观但易误导 | 清晰（意图 vs 事实） | 清晰但表达力弱 |

### 2.4 【裁决建议】采纳 B，并吸收 C 的「透明展开」性质

**profile 是独立层，调用期纯函数展开；session 是可选的叠加层。** 具体规则：

1. **合并顺序固定**：`EffectiveConfig = merge(built-in ← system ← user ← project ← profile ← cli)`，低优先级在前。session **不在此链中**——session 是运行时状态，在 EffectiveConfig 之后叠加（§3.3）。
2. **profile 与 session 的叠加规则**（有 session 时）：
   - session **创建时**以当时的 EffectiveConfig 为基线，并记录 `profile_refs: [{path, sha256}]`。
   - session 内发生的 `cd`/`with-env` 修改是 **drift**，下次调用时 **drift 优先于 profile**（因为 drift 是 agent 显式做出的、更新的决定；否则 session 内 `cd` 会被 profile 静默「拉回」，违反 L2）。
   - 但 `--explain` 必须把三者分开显示：`profile_declared` / `session_drift` / `cli_override`。agent 看到 drift 与 profile 冲突时可以自己决定 `session reset` 或改 profile。
   - **例外**：CLI flag 显式给出时永远最高（它是本次调用的明确意图）。
3. **吸收 C 的透明性**：`--explain --format json` 必须输出 profile 展开后的**完整 EffectiveConfig**，并保证「把这段 EffectiveConfig 作为 flag 显式重传，执行结果逐字节相同」。这给出一个可测的不变量（§7 验收 1）：profile 是 flag 的**语法糖 + 分层机制**，而不是新的语义来源。

**代价**：
- 有 session 时多一套「drift vs profile」的解释规则，agent 需要理解三者。
- 每次调用读文件 + 合并的实现与缓存成本。
- profile 与 flag 的「等价展开」是一个强约束，某些字段（如 `imports`）无法直接映射为 flag，需要为它们定义 flag 等价物（见 §4.3）。

---

## 3. 必答 (2)：分层与优先级，以及如何避免「静默覆盖」

### 3.1 五层定义与查找规则

| 层 | 位置（跨平台统一用 logical path） | 谁写 | 是否进 git | allow 要求 |
|---|---|---|---|---|
| L0 built-in | 二进制内 | 发布方 | — | 无 |
| L1 system | `<data-dir>/system.<ext>`（Windows `%ProgramData%\<shell>\`，macOS `/Library/Application Support/<shell>/`，Linux `/etc/<shell>/`） | 管理员 | 否 | 随安装，隐含信任；但**不得**含能力 allow 规则（否则等于管理员绕过用户审批，与 C-X7「管理策略可锁定」方向相反，需 v4 单独裁决） |
| L2 user | `<config-dir>/user.<ext>`（Windows `%APPDATA%\<shell>\`，macOS `~/Library/Application Support/<shell>/`，Linux `~/.config/<shell>/`） | 用户 | 否 | 首次内容确认 |
| L3 project | `<repo>/.shellrc` 或 `<repo>/<shell>.toml`（**位置由语法组定名，本文只要求「仓库根目录可发现 + 向上查找到 git/worktree 根为止」**） | 团队 | 是 | **每次内容变更后重新 allow**（对照 direnv） |
| L4 session profile | `--profile <name>` 解析：先 `<config-dir>/profiles/<name>.<ext>`，再 `<repo>/.shell-profiles/<name>.<ext>` | agent/人 | 可（仓库内）或否（用户目录） | 同 L3 |
| L5 CLI flag | `--cwd`、`--env`、`--xxx` | 本次调用 | — | 无（调用者即授权者，但受 C-X1 裁决） |

这些目录选择参考 Nushell 的三平台 config dir 约定：【事实】Nushell `$nu.default-config-dir` 在 macOS 为 `~/Library/Application Support/nushell`，Linux 为 `~/.config/nushell`，Windows 为 `C:\Users\me\AppData\Roaming\nushell`；vendor autoload 在 Windows 为 `%ProgramData%`。这与硬约束「三平台一致」相符，本规格可直接采用同一套目录。

**查找终止规则**：向上查找 project 层时，遇到 `.git`（文件或目录）或文件系统根即停止；不跨越 worktree 边界。这是【判断】，理由是 git worktree 的 `.git` 是文件，若以「目录」判断会穿透到主仓库。

### 3.2 合并语义：按字段类型分三种

「合并」不是一个操作，不同字段类型合并规则不同：

| 字段类型 | 合并规则 | 例子 |
|---|---|---|
| **标量（覆盖 + 遮蔽）** | 高优先级整值替换；低优先级值保留在 `shadowed` 列表 | `cwd`, `env.NODE_ENV`, `defaults.format` |
| **有序列表（拼接）** | 高优先级在前；`PATH.pre` 前插、`PATH.post` 后插 | `path.pre`, `path.post`, `imports` |
| **记录（浅合并）** | 按 key 覆盖，不深度递归（避免「半层来自 A 半层来自 B」的诡异结果） | `defaults.<cmd>.<flag>`, `tools` |

【判断】选择**浅合并**而非深合并：深合并会产生「一个 record 的两个 key 分别来自两层」的状态，`--explain` 很难让 agent 一眼看懂；浅合并强迫每层要么整体给一个 record，要么不给。代价是「只想改 record 里一个 key」必须重复整个 record——可用 `defaults.<cmd>.<flag>` 的点路径语法缓解（每个 flag 是一个标量 key）。

**冲突检测**：同层内同一 key 出现两次 ⇒ `check` 报 `E_PROFILE_DUP_KEY` + fix（删除其一）；不同层 ⇒ 合法遮蔽。

### 3.3 合并后的状态机：EffectiveConfig → session 叠加

```
EffectiveConfig（纯函数，每次调用重算，可缓存）
   │
   ├─ 无 --session ──────────────────────────► 直接使用
   │
   └─ 有 --session
         │ session 不存在 → 以 EffectiveConfig 为基线创建，记录 profile_refs
         │ session 存在   → 叠加 session drift（cwd/env/变量中已改的）
         │                   优先级：cli > session drift > profile > project > user > system
         └─► --explain 分别输出三层来源
```

【判断】「session drift > profile」的理由已在 §2.4 给出；「cli > session drift」的理由是 CLI flag 是本次调用的明确意图，且 §3.5 裁决里 `--cwd` 正是用来覆盖 session 的机制。

### 3.4 避免「静默覆盖」违反 L2 的四条机制

L2 是「静默错误零容忍」。「静默覆盖」是它的一个变体：没有报错，但行为变了。以下四条缺一不可：

**M1 — 来源标注（provenance per key）**
EffectiveConfig 中每个值带 `source: {layer, path, line, sha256}`。`--explain --format json` 输出 `effective` 与 `shadowed` 两张表。

**M2 — 被遮蔽条目必须可见，且在特定条件下升级为 warning**
- 默认：`shadowed` 只在 `--explain` 中显示，不打扰正常输出（token 经济）。
- 升级为 `check` warning 的情形：
  - **能力相关字段被遮蔽**（`capabilities.request` / `capabilities.allow`）：安全相关永远不该被悄悄改。
  - **PATH 被遮蔽**：F7 工具矩阵漂移的直接来源。
  - **cwd 被遮蔽**：agent 以为在 A 目录实际在 B。
  - 修复建议：`fix: {action: "add --no-shadow-warn", ...}` 或 `fix: {action: "remove key from <path>#L<n>"}`。

**M3 — profile 文件变更后失效（内容哈希）**
allow 记录的是 `(path, sha256)`；文件一改，哈希不匹配 ⇒ 该层**整体不加载**并给结构化错误 `E_PROFILE_STALE_ALLOW` + `fix: profile allow <path>`。这与 direnv 一致：【事实】direnv 的 `.envrc` 修改后需重新 `direnv allow`（官网演示：首次 `.envrc is not allowed` → `direnv allow .` → 加载）。不采用 direnv 的「mtime」而用 sha256，是为了跨平台一致（git checkout 后 mtime 变但内容不变不应失效）。

**M4 — 不提供「关掉来源追踪」的开关**
对照 v3 对 `check --no-check` 的处置（M5：「契约不能被契约自身关闭」）：不提供 `--no-explain-provenance` 之类旗标。`--explain` 本身是按需的，但打开时必须完整。

### 3.5 与 C-X1 能力鉴权的交叉（简述，细节归安全组）

profile 的 `capabilities` 段是**请求**不是**授予**。合并后的 capabilities 请求进入 C-X1 两阶段求值（所有 deny 先全求值）。因此：
- 低层（user）可以 deny，高层（profile）不能「窄 allow」覆盖——与 v3 验收 12 一致。
- 项目级 profile 请求高危能力（`net.egress *`、`fs.write ~/**`）时，在 allow 环节就应高亮显示（direnv 的 `direnv allow` 只是 y/n，本规格应在 allow 前打印请求摘要）。

---

## 4. 必答 (3) 与 (4)：语法候选与作用域

### 4.1 先定作用域，再定语法（作用域决定语法需要表达什么）

#### 4.2 作用域清单：什么进 profile，什么不进

| 作用域 | 进 profile？ | 理由 / 对照 | 合并类型 |
|---|---|---|---|
| **env** | ✓ 进 | 核心用例；direnv/Nushell/Bash 都有 | 标量（逐 key） |
| **变量（语言变量初值）** | ✓ 进，但仅限**不可变常量** | C-S6/C-F3 默认 `let`；profile 给的是「初值」，会话内不可变。可变变量（`var`）不进 profile——它的值是运行时状态，属 session | 标量 |
| **默认参数（命令默认值）** | ✓ 进 | 这是 token 节省的大头：`defaults.ls.format = "json"` 让 agent 不必每次写 `--format json`。**约束**：只能引用 `describe <cmd>` 中已存在的 flag 名，`check` 校验，拼错报 `E_PROFILE_UNKNOWN_FLAG` + fix（对照 C-S10） | 记录（浅） |
| **cwd** | ✓ 进 | §3.5 的 `--cwd` 的 profile 化 | 标量 |
| **别名** | ✗ 不进 | C-S8：「交互特性（history expansion、别名）不进入语言文法」；R4 §4 坏设计示例正是「依赖交互式别名 ll」 | — |
| **函数 / 模块** | ◐ 只进**引用** | `imports: ["./tools/clean.nu"]`，函数本体在模块文件里，经 C-S7 显式 import；profile 不含函数体 | 有序列表 |
| **任意脚本（source 一段代码）** | ✗ 不进 | 见 §4.3 脚本式候选的反驳 | — |
| **能力声明** | ✓ 进（作为请求） | §3.5；C-X1 裁决 | 记录（浅）；且合并时**只能收窄不能放宽**（放宽需走 allow 流程，不能靠合并） |
| **PATH 与工具矩阵** | ✓ 进，但形态受限 | 只能 `path.pre` / `path.post`（列表），**不允许整段替换 PATH**（整段替换 = 静默丢弃系统工具，违反 L2 且是 F7 的另一个来源）。工具约束 `tools.rg = "^14"` 是**断言**，激活时用 C-P6 `command.exists()` + 版本探测校验，不满足即结构化拒绝 | 有序列表 / 记录 |
| **解析期开关（语法选项、strict 模式、方言）** | ✗ 不进 | **C-S2：禁止「某个名字是否已定义」改变语法解析**；§3.1 硬修正 2：「模式必须由显式入口决定，绝不允许 xonsh 式运行时判定」。若 profile 能设 `compat = true`，则同一段文本的含义取决于 `--profile`，正是 C-S2 禁止的形态。模式只能由入口（`--compat` / 文件头 pragma）决定 | — |
| **输出渲染偏好（`--format`、颜色）** | ◐ 进 `defaults`，但**非 TTY 时 C-D7 仍强制 machine 输出** | profile 不能把 agent 调用变成 human 输出 | 标量 |
| **时间 / 随机 seed** | ✓ 进 | C-A2：`--at`/`--seed` 的 profile 化，强化可重放 | 标量 |
| **秘密值** | ✗ 不进（只进引用） | C-X5；§0 第 6 条 | — |

【判断】上表最重要的两条红线是「解析期开关不进」和「脚本不进」。前者是 C-S2 的直接推论；后者见下节。

### 4.3 语法候选比较（含 LLM 生成友好度）

| 候选 | 形态示例 | 能否满足 §4.2 的作用域约束 | LLM 生成友好度 | 静态可校验 | 跨平台 |
|---|---|---|---|---|---|
| **(a) 声明式文件：TOML** | `[env]\nNODE_ENV = "test"\n[defaults.ls]\nformat = "json"` | ✓（标量/记录/列表都有） | 高：训练语料极多（Cargo.toml/pyproject）；无引号地狱 | ✓ 成熟解析器 | ✓ |
| **(b) 声明式文件：KDL** | `env { NODE_ENV "test" }` | ✓ | 中：语料较少；LLM 可能写出 KDL v1/v2 混合语法【判断】 | ✓ | ✓ |
| **(c) 声明式文件：自定义 DSL** | 自定 | ✓（取决于设计） | **低**：零语料，等于让 agent 学新语法——与 §5.1-13「面向 LLM 的 few-shot 文档」的负担相同 | 需自研 | ✓ |
| **(d) 声明式文件：用本语言自身写（Nushell 路线）** | `config.nu` 里 `$env.config.foo = 1` | ✗ **是脚本**：能写任意代码（`config.nu` 官方说明「run any other applications or commands at startup」【事实】） | 高（若本语言已有语料）/ 低（新语言） | ✗ 需执行才能知道结果 | ✓ |
| **(e) 脚本式 `source`** | `.envrc` 为 bash 代码【事实】 | ✗ 任意代码 | 高（bash 语料） | ✗ | ✗（bash 代码三平台语义不一致） |
| **(f) 内联注释块**（脚本头部 `# @profile cwd=/repo`） | 见右 | ◐ 只适合少量字段 | 中：容易与普通注释混淆；拼写错误无人发现 | ✓（若解析器支持） | ✓ |

**(e) 脚本式的致命问题**：
1. 【事实】direnv 的 `.envrc` 是 bash 代码，在 bash 子进程中执行；官网 FAQ 第 3 条明确「aliases and functions are not exportable right now」——即 direnv 自己也承认脚本式只能导出 env diff，导不出别名/函数。这说明脚本式并没有真正提供「更多表达力」，只是把不可导出的东西藏在了脚本里。
2. 执行任意代码 ⇒ 必须 `allow`，且 allow 后的代码仍可做任何事（direnv 的安全模型是「你信任这个文件」）。
3. 对 C-S3 两阶段分离不利：profile 必须先执行才能 `check` 脚本，而 profile 执行本身可能有副作用。
4. 跨平台：bash 代码在 Windows 上要走兼容层，与硬约束冲突。

**(d) 的诱惑与陷阱**：用本语言写配置看起来「一门语言走遍」，Nushell 就是这样。但 v3 §3.1 已裁决「模式由显式入口决定」，而 config 若是代码，则「配置里能否写 `--compat` 相关的东西」又回到 C-S2 的禁区。**配置应是数据**是本文的硬立场。

**(f) 内联注释块**的问题：它把 profile 绑定到单个脚本文件，不可跨脚本复用（违背「可复用」初衷）；且注释里的 typo（`# @profle`）就是 L2 定义的静默错误。可作为 v2 的「脚本局部覆盖」糖，不作为主机制。

### 4.4 【裁决建议】语法：声明式、纯数据、TOML 优先

- **格式**：TOML（理由：语料最多、解析器成熟、无引号地狱、三平台一致；与 v3 C-D5 已把 TOML 列入 `from`/`to` 总线一致——同一格式总线可复用）。
- **schema 版本**：文件首行 `schema = 1`；缺失或不支持 ⇒ 结构化拒绝。
- **禁止字段**：任何以 `_` 开头或不在 schema 中的 key ⇒ `E_PROFILE_UNKNOWN_KEY`（不静默忽略，对照 C-S10）。
- **表达力边界**：无表达式、无变量引用、无字符串插值。需要「引用其它值」时用显式的 `secret://` / `env-inherit:NAME` 两种 URI 形式（后者表示「从父进程环境继承 NAME，不存在则报错」）。
- 语法组可在此约束下决定 TOML vs KDL；本文的结论只要求「纯数据、无代码、无插值」。

**代价**：TOML 不支持注释以外的「条件」（如按平台分支）。跨平台分支用**显式字段**解决：`[tools.rg]\nversion = "^14"\nplatform = { windows = "...", macos = "..." }`，而不是代码里的 `if`。

---

## 5. 必答 (5)：生命周期

### 5.1 状态机

```
            ┌──────────┐  profile new / 写文件
            │  draft   │────────────────────────────┐
            └──────────┘                            ▼
                                              ┌──────────┐
   文件变更(sha256 变)  ┌──────────────────────│ unallowed│
        ┌──────────────┘                      └──────────┘
        ▼                                           │ profile allow <path>
  ┌──────────┐  allow 时记录 sha256                 ▼
  │  stale   │◄────────── 文件 sha256 ≠ allow 记录 ─────────┐
  └──────────┘                                      ┌──────────┐
        │ profile allow                              │ allowed  │
        └──────────────────────────────────────────►└──────────┘
                                                           │ --profile <name> 且 allowed
                                                           ▼
                                                     ┌──────────┐
                                                     │ active   │  本次调用内：EffectiveConfig 含此层
                                                     └──────────┘
                                                           │ 调用结束
                                                           ▼
                                                     （无持久状态；下次调用重新判定）
```

### 5.2 六个操作

| 操作 | 命令形态（建议） | 语义 | 幂等 |
|---|---|---|---|
| **创建** | `profile new <name> [--template <t>]` | 在 `<config-dir>/profiles/` 写入含 `schema = 1` 的骨架；`--template` 来自内置模板（如 `node`/`rust`/`python`） | ✓（已存在则 no-op 并提示） |
| **校验** | `profile check <path>` | 纯静态：schema、未知 key、flag 名是否存在、secret 模式扫描、工具约束语法。零副作用（与 `check <file>` 同一原则） | ✓ |
| **激活（allow）** | `profile allow <path>` | 打印请求摘要（尤其 capabilities / path / cwd 三项）→ 确认 → 记录 `(canonical_path, sha256)` 到 `<data-dir>/allows.<ext>` | ✓ |
| **使用** | `--profile <name>` | 解析路径 → 判定 allowed → 合并进 EffectiveConfig。**不是**状态切换，只是本次调用的一层 | — |
| **切换** | 不存在独立操作 | 「切换」= 下次调用换 `--profile` 或叠加 `--profile a --profile b`（后者 a 低于 b，同层规则：后者遮蔽前者，且必须在 `--explain` 显示） | — |
| **失效** | 自动 | 三种触发：① 文件 sha256 变 ② 文件删除 ③ schema 版本不被支持。失效后该层**不加载**并报 `E_PROFILE_STALE_ALLOW`/`E_PROFILE_MISSING`/`E_PROFILE_SCHEMA` | — |
| **撤销** | `profile deny <path>` | 删除 allow 记录 | ✓ |
| **列出** | `profile list --format json` | 每个 profile 的 path、sha256、allowed 状态、来源层 | ✓ |

### 5.3 版本锁定：锁什么

【判断】需要区分三种「版本」：

1. **profile schema 版本**（`schema = 1`）：锁的是格式。运行时向前兼容策略：只承诺读取 `schema ≤ 当前`；不承诺读取未来 schema。
2. **profile 内容版本**：allow 记录的 sha256 即内容版本。session 的 `profile_refs` 记录它，使快照（v2）能回答「当时用的是哪版 profile」。
3. **工具矩阵版本**（`tools.<name>.version`）：这才是 agent 真正关心的「环境可复现」。它是断言，不是安装器——不满足则拒绝并给 fix（`fix: {action: "install", hint: "..."}` 或 `fix: {action: "relax constraint to ^13"}`）。**不做**自动安装（那是 mise/asdf 的领域，且安装是有副作用的，不该由配置层触发）。

### 5.4 性能与缓存

- 单次调用读 ≤5 个小文件并合并：【判断】应在 1–5 ms 内；相对冷启动 p50 < 20 ms 的预算（C-P7）可接受，但必须计入。
- 缓存 key = 各层 `(path, sha256)` 的有序元组；任一层变则失效。
- 常驻模式（v2）下缓存跨调用复用，但 EffectiveConfig 仍按调用重算（从缓存读），保证无隐式状态。

### 5.5 与 t3 实测的关系

【事实】R3 实测：`niu -c` 别名数 0，`niu -ic` 别名数 33；`~/.niubashrc` 内容随向导状态变化。本规格的 profile 机制必须保持 `niu -c` 式的「非交互默认零加载」：
- **没有 `--profile` 也没有 project 层文件时，合并链只有 built-in + system + user**。
- **user 层是否默认加载？**【判断】这是一个需要 v4 明确的取舍：
  - 默认加载 user 层：人类友好（自己的 `defaults` 处处生效），但与 C-A2「默认无隐藏 rc」有张力。
  - 默认不加载 user 层：最纯粹，但 agent 每次都得传 `--profile user`，又回到 token 问题。
  - **建议折中**：user 层默认加载，但 (a) `--explain` 必须显示它；(b) `--no-profile` 可整体关闭（这是一个「关掉便利」而非「关掉契约」的开关，与 M5 不冲突）；(c) **交互 REPL 与 `niu -c` 等非交互路径使用同一套合并规则**——这正是 t3 的教训：`-c` 与 `-ic` 的 0 vs 33 差异才是 F4 的根源。profile 机制应让交互/非交互的差异只剩「REPL 多了 session 层」，而不是「加载的文件不同」。

---

## 6. 必答 (6)：对照现有实践

| 实践 | 【事实】来源 | 加载时机与分层 | 信任/allow | 对本规格的启示 |
|---|---|---|---|---|
| **Bash `BASH_ENV`** | Bash 手册 §6.2「Invoked non-interactively」 | 非交互时读环境变量 `BASH_ENV` 指向的文件并执行；「does not use the value of the PATH variable to search for the filename」 | **无**：环境里有个变量就执行一个文件 | **反面教材**。它是「隐式持久状态」的典型：行为取决于一个不可见的 env 变量。本规格 profile 必须**显式 `--profile`** 或由**文件位置**（project 层）发现，且 project 层需 allow。 |
| **Bash `ENV`（POSIX sh 模式）** | 同上「Invoked with name sh」/「Invoked in POSIX mode」 | 以 `sh` 名义调用时交互 shell 读 `ENV`；POSIX 模式下「No other startup files are read」 | 无 | 同上；另外说明「模式决定加载哪些文件」是 POSIX 的既定做法，v3 §3.1「模式由显式入口决定」与之同构 |
| **Bash 登录/交互分层** | §6.2 | `/etc/profile` → `~/.bash_profile`（首个存在者）；交互非登录读 `~/.bashrc`；`--noprofile`/`--norc`/`--rcfile` 可改 | 无 | 「首个存在者」策略（三选一）与本规格「全部叠加」不同——叠加更可预测（不存在「某个文件存在导致另一个被跳过」） |
| **zsh 分层** | zsh 5.9 文档 §5.1 | `/etc/zshenv`（不可绕过）→ `$ZDOTDIR/.zshenv` → 登录：`/etc/zprofile`、`.zprofile` → 交互：`/etc/zshrc`、`.zshrc` → 登录：`.zlogin`；`RCS`/`GLOBAL_RCS` 选项可关闭后续文件 | 无；但文档明确建议 `/etc/zshenv` 应尽量小 | ① 「按调用类型（登录/交互）决定加载哪些」是 zsh 的分层逻辑，**正是 t3 的 0 vs 33 问题**；本规格应避免。② `RCS`/`GLOBAL_RCS` 是「在文件里关掉后续文件」的机制——这是静默覆盖的极端形式（一个文件能关掉另一个），本规格**不提供**。 |
| **direnv `.envrc`** | direnv 官网 | 每个提示符前检查当前及父目录 `.envrc`；在 **bash 子 shell** 中执行并捕获导出的 env diff；`cd` 离开后 unload | **有**：`.envrc is not allowed` → `direnv allow .` → 加载；文件修改后需重新 allow | ① **目录触发 + allow** 是本规格 project 层的直接原型；② 子进程执行 + 只导出 env diff 的做法，反面证明脚本式导不出别名/函数（FAQ 3）；③ 「向上查找父目录」与 §3.1 的查找终止规则一致；④ direnv 只在交互提示符触发，**非交互 `niu -c` 式调用不触发**——本规格若要服务 agent，必须让 project 层在非交互调用也生效（这正是 allow 更重要的原因） |
| **Nushell `env.nu`/`config.nu`/`login.nu` + autoload** | Nushell Book「Configuration」 | 顺序：`env.nu` → `config.nu` → `login.nu`（登录时）→ vendor autoload → user autoload；autoload 目录内按**字节序**加载（`10.nu` 排在 `9.nu` 前，建议零填充）；三平台 config dir 不同（见 §3.1） | 无显式 allow；但 `--config`/`--env-config` 可指向其它文件 | ① 多文件按确定顺序叠加 = 本规格的「同层多文件」规则原型，且字节序的教训说明**必须文档化顺序**；② `$env.config` 是「不继承、不导出」的 record——本规格的 EffectiveConfig 也应是**不导出给子进程**的（子进程只看到 env 段）；③ Nushell 官方说 `env.nu` 历史用途已被「全部写在 config.nu」的最佳实践取代——说明「env 与其它配置分开文件」不是必要分层 |
| **Nushell `$env.config`** | 同上 | 「Not inherited from the parent process … Not exported to child processes」 | — | 上条②；另外 `$env.PROMPT_COMMAND` 接受闭包 = 配置里有代码，本文 §4.3 (d) 已论证不采纳 |

**综合对照结论**【判断】：
- Bash/zsh 的分层按「调用类型」切，agent 调用（非交互）与人类 REPL 看到不同配置——这是 t3 F4 的结构根源。本规格**不按调用类型分层**，只按**来源位置**分层。
- direnv 证明「目录触发 + allow」可行且用户已习惯；但它的脚本式与「仅交互触发」两点不能照搬。
- Nushell 证明「多文件确定顺序 + 三平台目录约定」可行；但配置即代码不采纳。
- 三者都没有「每个值标来源」的机制——这是本规格相对现有实践的新增，也是 L2 在配置层的落地。

---

## 7. 验收建议（供 v4 §7 增补）

| # | 验收项 | 对应结论 |
|---|---|---|
| P1 | **flag 等价**：任意 profile，`--explain --format json` 输出的 EffectiveConfig 作为显式 flag 重传，同一脚本三端输出逐字节相同 | §2.4 规则 3 |
| P2 | **来源完整**：EffectiveConfig 中每个 key 带 `source{layer,path,line,sha256}`；被遮蔽条目全部出现在 `shadowed` | M1 |
| P3 | **安全遮蔽告警**：低层 `capabilities.request` 被高层遮蔽时 `check` 必报 warning；`--strict` 升 error | M2 |
| P4 | **stale allow 拒绝**：`profile allow` 后修改文件一个字节，下次 `--profile` 报 `E_PROFILE_STALE_ALLOW` 且该层零条目生效（不是部分生效） | M3 |
| P5 | **解析期隔离**：profile 中出现 `compat`/`syntax`/`dialect` 类 key ⇒ `E_PROFILE_UNKNOWN_KEY`；同一段脚本在任何 profile 下 `check` 的解析结果（AST）相同 | C-S2 |
| P6 | **无代码**：profile 中出现函数定义、`source`、`import` 之外的任何可执行片段 ⇒ 拒绝；`imports` 指向的模块经 C-S7 显式 import | §4.2 |
| P7 | **秘密零残留**：profile 含字面 secret 模式 ⇒ `profile check` 拒绝；含 `secret://` 引用时 argv/日志/trace 无明文 | §0-6 |
| P8 | **工具断言**：`tools.rg.version = "^14"` 而本机 rg 13 ⇒ 结构化拒绝 + `fix`；不自动安装 | §5.3 |
| P9 | **三平台目录一致**：同一 profile 名在三端解析到 §3.1 表中的对应目录；路径以 logical path 显示 | 硬约束 |
| P10 | **非交互默认**：无 `--profile`、无 project 文件、无 user 文件时，`--explain` 显示 effective == built-in，别名数 0，与 t3 实测一致 | §5.5 |
| P11 | **session 叠加可解释**：session 内 `cd /x` 后以 profile `cwd = /y` 调用，实际 cwd = `/x`，`--explain` 同时列出 `profile_declared:/y` 与 `session_drift:/x` | §3.3 |
| P12 | **合并 p95**：5 层、每层 ≤200 key 的 profile 合并 p95 ≤ 5 ms（三端各 100 次） | §5.4 |

---

## 8. 开放问题（本文不裁决）

1. **user 层是否默认加载**：§5.5 给出折中建议，但最终取决于 v4 对「人类交互体验不得牺牲」与「默认无隐藏 rc」的权重。
2. **system 层能否含 capabilities allow**：管理员策略 vs 用户审批的张力；与 C-X7「管理策略可锁定」相关，归安全组。
3. **profile 的 `imports` 是否也需 allow**：模块文件是代码，按 C-X1 它本身受鉴权；但「profile 引用了一个未 allow 的模块」时，是拒绝整个 profile 还是只在 import 时鉴权？
4. **同层多 profile 的顺序**：`--profile a --profile b` 已定义 b 遮蔽 a；但 project 层目录下多个文件是否按 Nushell 的字节序？建议是，但需语法组定文件命名。
5. **profile 的可继承性**（profile 引用另一个 profile 作为 base）：本文未纳入 MVP；它与分层合并是正交的「纵向复用」，可能增加 `--explain` 的深度，需评估 token 成本。

---

## 9. 一页总结

profile 是**静态意图**，session 是**动态事实**，flag 是**本次意图**。三者关系：`cli > session drift > profile > project > user > system > built-in`，每个值可溯源，被遮蔽者可见，安全相关遮蔽必告警。profile 是**纯数据**（TOML 优先），不含代码、别名、函数、解析期开关；它经 **allow（内容哈希）** 后生效，修改即失效；它锁的是**工具矩阵**而非格式。交互与非交互走同一套合并，只差一个 session 层——这是对 t3「0 vs 33」的 structural fix。秘密只引用不包含。验收以「flag 等价逐字节相同」为锚。
