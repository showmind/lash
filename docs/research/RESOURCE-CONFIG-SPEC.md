# RESOURCE-CONFIG-SPEC · 资源预算与作业控制 + 配置语言 规格（v2 · 评审回应版）

> 作者：rc-chief-synthesizer（首席语言设计师 / 研讨主持人）
> 日期：2026-12-03
> 版本：**v2**（评审回应版）。v1 草案原样保留于 [RESOURCE-CONFIG-SPEC-v1.md](RESOURCE-CONFIG-SPEC-v1.md)。
> 评审输入：[17-资源与配置设计评审.md](17-资源与配置设计评审.md)（Blocker 3 / Major 10 / Minor 11 / Nit 5，合计 29 条）
> 上游：[FINAL-REPORT-v3.md](FINAL-REPORT-v3.md)（C-A1/A2/A3/A5/A6、C-P3/P5/P8、C-S2/S4/S5/S8/S10、C-D2/D6/D7、C-F1、§3.5、§5.1–5.3、§8.3、L1/L2/L3）、[PROFILE-SPEC-v2.md](PROFILE-SPEC-v2.md)（I1/I2/I3、§4 TOML、§6 作用域、§7 哈希、§9.5 句柄、§10 `profile_overridable`、§11 可重放、§12 规则表、§13 分期、§15 退出码）
> 研究输入：[15-资源预算研究.md](15-资源预算研究.md)（专题 A）、[16-配置语言研究.md](16-配置语言研究.md)（专题 B）
>
> **标注约定**：【裁决】= 本文正式立场；【继承】= 直接沿用既有裁决；【事实】= 一手核实（来源见两份研究报告）；【推断】= 设计推理；**[v2 修订 · Xn]** = 因评审意见 Xn 而改动的段落（X ∈ {B, M, m, n}）；【待补证】= 本文自认证据不足。
> **硬约束**：Windows / macOS / Linux 语义一致。平台差异只允许出现在实现层，并以 C-P5 能力字段显式暴露，不得静默模拟。
> **自包含声明**：本文不要求读者先读研究报告或评审；凡引用实测证据均在正文复述结论并给出处文件。

---

## 0. 变更日志与结论速览

### 0.1 相对 v1 的处置统计

| 级别 | 数量 | 接受 | 部分接受 | 驳回 |
|---|---|---|---|---|
| Blocker | 3 | 3 | 0 | 0 |
| Major | 10 | 9 | 1 | 0 |
| Minor | 11 | 8 | 3 | 0 |
| Nit | 5 | 5 | 0 | 0 |
| **合计** | **29** | **25** | **4** | **0** |

逐条处置见 §8。部分接受的四条：**M3**（接受删 `none`、增 `rlimit`、cgroup 归因；**不采纳** `--mem-monitor` 新 flag，改为 `--mem` 自身接受 `enforcement` 后缀）、**M8**（接受列入替代方案表；分期从 v2 候选**降为 v3 候选**）、**m9**（接受问题，**不改名** `--kill-after`，理由见 §8）、**n4**（接受登记改名，但补充：`job cancel` 是对 15 报告的修订而非「未言明」）。

### 0.2 关键变更（P0 三项 + 专题 B 收缩）

| # | 变更 | 影响 |
|---|---|---|
| B1 | `--background` 跨调用存活的前置从「session 快照」改为**会话服务进程**（持有 Job 句柄；v3 §5.2-7 常驻模式的特化）；`KILL_ON_JOB_CLOSE` 的句柄所有者是服务进程；「不做」表加一行 | A8 前置重写；§1.4.6 重写 |
| B2 | 「半截 stdout 不进管道」改写为两段：**Result 不含半截输出**（有界 tee 到 `data.partial_output`）+ **已流入下游的字节按 C-D6/C-S5 中途失败处置** | §1.4.1、A2 验收重写 |
| B3 | `--retry-on` 从「交集」改为**替代式**判定；加 `E_RETRY_ON_UNKNOWN_TAG`；示例与 A3 验收改为 MVP 可运行对象 | §1.4.5 重写 |
| M6 | **`profile:` 引用从 v2 移除**，降为 v3 候选；D 窄版收缩为「A + `secret://` + `env-inherit:`」 | §2.4/2.5/2.8/2.9 改写 |
| M1 | `ExitStatus` 增 `termination: exit\|budget\|cancel\|signal`，`terminated_by_cancel` 从它派生；C-P8 标**修订** | §1.3(b) |
| M2 | 新增 §1.4.8「内建命令上的预算 flag」；总表增「适用命令族」列 | A5 验收改内建 |
| M3 | `mem_enforcement` 删 `none`、增 `rlimit`；无机制 ⇒ `E_MEM_UNSUPPORTED` 启动前拒绝 | §1.4.3 重写 |

### 0.3 结论速览

**专题 A**：【裁决】内建为**同一前缀族**的命令级 flag（预算量纲用一等类型字面量）+ 一个 Job 对象 + `job` 命令族。预算越界走 Cancellation → 杀整棵进程树 → 结构化错误值；退出码不新增；墙钟是预算的边界条件。MVP = Job + `--timeout` + `--kill-after` + `--retry`（替代式白名单 + 幂等约束）+ `check` 规则（仅含 MVP 存在的 flag）；v2 = `--stall-timeout` / `--mem` / `--background`（依赖会话服务进程）。

**专题 B**：【裁决】不设计配置语言。B（独立 DSL）/ C（lash 子集）否决；**D 窄版 = TOML 基座 + 两类外部世界引用（`secret://` MVP 已有、`env-inherit:` v2 已列）**。v1 新增的 `profile:` 引用在 v2 **撤销**——它是配置内部的变量引用，与 PROFILE-SPEC-v2 §4.1 字面冲突，且收益被 `extends` + 「接受重复」+ 多 profile 叠加覆盖。

---

## 1. 专题 A：资源预算与作业控制

### 1.1 问题陈述

agent 调用外部命令时面临四类失控，现有工具在 Windows 上全部失效或静默出错：

| 失控 | 现有工具 | 【事实】缺陷（15 报告 §1.1 实测） |
|---|---|---|
| 命令挂死 / 跑太久 | GNU `timeout` | Windows 原生 `timeout.exe` 是**睡眠计时器**不是包装器；PATH 上的 `timeout` 是 Niubash 打包的 WinuxCmd。超时时 `rc=124`、**stderr 为空**、半截 stdout 原样流入下游（L2 违反）。不保证杀整棵树（`killpg` 可被 `setsid` 逃逸）。 |
| 临时性错误 | 手写重试循环 | 12 行 Bash、4 个出错点；默认重试**所有**错误（含 401/404），违反 C-A5「非幂等 + 自动重试 = 重复扣款」。 |
| 内存泄漏 | `ulimit` | Windows 无 `ulimit`；Linux `RLIMIT_RSS` 自 2.4.30 后**无效**；三端语义不一。 |
| 后台任务 | `nohup … &` + 轮询 | Windows 无 `nohup`；PID 写文件 + `sleep; ps` 轮询消耗 agent 工具调用次数。 |

### 1.2 定位裁决：内建为命令级一等参数

**【裁决】** 内建。理由三条：
1. **上下文要么写进代码，要么被拒绝**（PHILOSOPHY）：超时若在 harness 层，同一脚本换 agent 行为不同，且不可重放。
2. **L2 静默错误零容忍**：外部 `timeout` 的「半截输出 + 124 + 空 stderr」是教科书级静默错误；只有语言层才能把越界变成错误值。
3. **三平台一致**：Windows 没有 `timeout`/`ulimit`/`nohup` 的同义物；只有 lash 自己的 PAL 能给出同一语义。

**被否决或延后的替代方案**（显式列出）[v2 修订 · M8]：

| 方案 | 致命缺陷 / 定性 | 结论 |
|---|---|---|
| A' 提供 `timeout` 内置**命令**（包装）而非 flag | 包装层与 `--retry`/`--mem` 不可组合（三层嵌套）；包装参数无法归一到 replay 四元组 | **拒绝**；仅作 `--compat` 的 Bash 互操作翻译目标 |
| B' harness 层做超时 | 不在脚本里 ⇒ 不可重放、不可循环内组合、REPL 无此层（人与 agent 语义不同） | **拒绝**为主机制；harness 可做外层兜底，文档明示「兜底 ≠ 契约」 |
| C' 不做 | Windows 用户无同义命令；重试/后台全手写 | **拒绝** |
| D' 只暴露 `ulimit` 式命令 | Windows 无；三端语义不一 | **拒绝**；rlimit/cgroup/Job Object 是 §1.4 的实现层 |
| **E' 作用域糖 `with-timeout 30s { … }` / `with-budget` / `with-retry`** [v2 修订 · M8] | 不是包装命令，而是「为块内每条外部命令设 T2 级默认」，与 v3 已有 `with-cwd`/`with-env`/`with-cap` 同构；它填补「脚本内对外部命令设默认」这一空白（`[defaults]` 只对内建生效，profile 又是跨调用的）。**但**：它与 `[defaults.<cmd>]`、T3 flag 形成**第三种**默认值注入点，三者的优先级与 `--explain.overrides[]` 的显示规则需要先定；且 v1 的「熵 = 1」论证需扩展到作用域层 | **v3 候选**（v1 遗漏，v2 列入；不进 MVP/v2，理由：先让 T1/T2/T3 三层在实测中稳定，再评估是否需要第四层） |

> 评审 M8 建议 v2 候选。本文**部分接受**：列入表格、承认需求真实；但分期降为 v3 候选——在 `[defaults]` 尚无任何内建命令实测数据前，再加一层默认值来源会让 `--explain` 的来源追溯（I3）多一个分支，收益不足以抵消。

### 1.3 Job 对象：每次外部命令调用 = 一个 Job

**【裁决】** 这是 C-P3 Cancellation 的**第一个真实消费者**。v3 定义了 `job.cancel()` 的抽象但没有调用者；本节反向补齐抽象所需的三件事：

**(a) Job 的粒度与所有权。** 每次**外部命令**调用 = 一个 Job（不是每个脚本一个）。Job 生命周期 = 该次调用；`--background` 只是把生命周期延长到脚本之外（见 §1.4.6）。内建命令**不是** Job（无进程），其预算 flag 语义见 §1.4.8。[v2 修订 · M2]

**(b) `cancel_reason` 与 `ExitStatus`** [v2 修订 · M1]：

| `cancel_reason` | 触发者 | 协作宽限 | `termination` |
|---|---|---|---|
| `Timeout` | `--timeout` 到期 | 有（`--kill-after`） | `budget` |
| `StallTimeout` | `--stall-timeout` 到期 | 有 | `budget` |
| `MemoryLimit` | `--mem` 越界 | **无** | `budget` |
| `UserCancel` | 用户 Ctrl-C / `job cancel` | 有 | `cancel` |
| `ParentCancel` | 父脚本退出而 Job 仍存活（仅 `--background` 无 session 时） | 有 | `cancel` |

```
ExitStatus {
  code: int,                                   # 子进程退出码；被信号杀死时为 128+signal（POSIX）或 1（Windows）
  termination: "exit" | "budget" | "cancel" | "signal",
  terminated_by_cancel: bool,                  # == (termination == "cancel")    ← v2 钉死
  cancel_reason: "Timeout" | "StallTimeout" | "MemoryLimit" | "UserCancel" | "ParentCancel" | null,
  tree_kill:  "guaranteed" | "best_effort",    # Job 树杀保证等级（内建命令省略此键）
  graceful:   "signal" | "console_event" | "none",   # 协作阶段实际使用的机制   ← v2 新增 [m1]
  mem_enforcement: "kernel" | "rlimit" | "monitor"   # 随 --mem（v2），见 §1.4.3 [M3]
}
```

**`terminated_by_cancel` 的语义**：仅 `UserCancel`/`ParentCancel`（`termination == "cancel"`）。预算越界是 `termination: "budget"`、`terminated_by_cancel: false`，退出码 1——这样 `job.cancel(reason=Timeout)` 与「取消标志为 false」不再矛盾：`cancel()` 是**机制**，`terminated_by_cancel` 是**用户意图语义**。`termination: "signal"` 覆盖「子进程被外部 SIGKILL / Linux OOM killer 杀死」——lash 观察到死亡但不是它杀的；`--mem` 的 cgroup 路径必须把这种情况与 `MemoryLimit` 区分（§1.4.3）。

**(c) 树杀的平台实现与诚实标注** [v2 修订 · m5]：

| 平台 | 机制 | `tree_kill` |
|---|---|---|
| Windows | Win32 Job Object：`KILL_ON_JOB_CLOSE`，**不设** `BREAKAWAY_OK` ⇒ 子进程无法用 `CREATE_BREAKAWAY_FROM_JOB` 逃逸；`TerminateJobObject` 一次终止全部 | **【事实】内核保证** `guaranteed` |
| Linux | **cgroup v2 可用**（需委派或特权）：子进程无法逃出 cgroup，`cgroup.kill`（内核 ≥ 5.14）一次杀整组 ⇒ `guaranteed`。**否则**：进程组 `killpg` + `PR_SET_CHILD_SUBREAPER`（只收**孤儿**，对存活且 `setsid()` 的进程无效）⇒ `best_effort` | `guaranteed` \| `best_effort` |
| macOS | 进程组 `killpg` | `best_effort` |

**【裁决】** `tree_kill` 按**实际机制**分级，不按平台硬编码。Windows 更强是事实，lash 不把 POSIX 伪装成 Windows，也不把 Windows 降级到 POSIX。**禁止** Windows 上设 `BREAKAWAY_OK`。

> 【待补证】cgroup v2 在容器内常不可用（委派权限），此时 Linux 退回 `best_effort`；subreaper 与 §1.4.6 的会话服务进程天然配对（服务进程即 subreaper），随 v2 评估（评审 Q3 裁定）。

### 1.4 六个预算维度逐条规格

#### 1.4.0 总表 [v2 修订 · M2/M10/n1]

| 维度 | flag | 量纲 | 默认 | 越界 → 错误 tag | 适用命令族 | `profile_overridable` | 分期 |
|---|---|---|---|---|---|---|---|
| 时间 | `--timeout <duration>` | `duration`（C-D2 一等类型） | `0s` = 无限 | `Timeout` | extern + builtin | **true** | **MVP** |
| 无进展 | `--stall-timeout <duration>` | `duration` | `0s` = 关闭 | `StallTimeout` | extern + builtin | true | v2 |
| 内存 | `--mem <filesize>` | `filesize`（C-D2） | `0b` = 不限 | `OutOfMemory` | **extern only**（内建 ⇒ `E_FLAG_NOT_APPLICABLE`） | true | v2 |
| 输出量 | `--limit N` / `--budget <filesize>` | `int` / `filesize` | 命令签名默认（见 1.4.4） | 截断**不是错误** | extern + builtin | true【继承 C-A3】 | MVP |
| 重试 | `--retry N` + `--retry-on <tags>` | `int` + `list<tag>` | `0` = 不重试 | 耗尽后抛**最后一次原始错误** + `attempts` | extern + builtin | **true，受幂等约束**（§4.1） | **MVP** |
| 重试退避 | `--retry-backoff <duration>` | `duration` | `500ms` | — | extern + builtin | **false**（与 `--at`/`--seed` 同类：改变墙钟时序） [M10] | **MVP** |
| 宽限 | `--kill-after <duration>` | `duration` | `2s` | — | extern only | **false**（调用形态） | **MVP** |
| 后台 | `--background` | bool 开关 | 前台 | — | extern only | **false** | v2 |

措辞：预算量纲（`--timeout`/`--stall-timeout`/`--mem`/`--budget`）用一等类型字面量；`--retry`/`--limit` 是计数；`--background` 是开关。它们是**同一前缀族**，不全是 `<amount>` 形态（评审 n1）。

**退出码【继承 C-P8 + PROFILE-SPEC-v2 §15；v2 对 C-P8 标「修订」】**：`0` 成功 / `1` 通用失败（含**全部预算越界**）/ `2` 用法错误 / `3` 策略拒绝 / `126`/`127` 找不到或不可执行 / `130` 取消（**仅 `termination == "cancel"`**，即 `UserCancel`/`ParentCancel`）。
**【裁决】不引入 124/137。** 退出码是 8 位互操作边界（C-S4），agent 读 `Err.data` 不读退出码。对 C-P8 原文「取消固定映射为 130」这是**修订**（限缩为用户/父级取消），须在 v3 §0 处置表登记（§5）。

> 【待补证】harness 在 lash 之外只看退出码 + stderr 时，`Timeout`=1 与「命令自己 exit 1」不可区分。C-S4 允许此（信息在结构化 stderr），**前提**是 A2 验收里写明「非 TTY 下 stderr 输出结构化 `Err{tag:"Timeout"}`」。

#### 1.4.1 时间：`--timeout <duration>`

**语法**
```
curl https://api.example.com --timeout 30s
node build.js --timeout 2m --kill-after 5s
```
`duration` 是 C-D2 一等类型字面量（`30s` / `2m` / `1h30m`），**不接受裸整数**（消灭「30 是秒还是毫秒」歧义，C-S8）。

**语义。** 从**命令进程启动**起算的墙钟上限；到期 `job.cancel(reason=Timeout)`：协作式（POSIX `SIGTERM` / Windows `CTRL_BREAK_EVENT`）→ 等待 `--kill-after`（默认 `2s`）→ 强制（`SIGKILL` / `TerminateJobObject`）。

**协作阶段的诚实性** [v2 修订 · m1]。Windows `GenerateConsoleCtrlEvent` 需要**调用进程有控制台**且子进程共享它；agent 路径常被 harness 以管道/无窗口方式拉起 lash（无控制台），此时协作阶段**实际为空**：直接等满 `--kill-after` 后 `TerminateJobObject`。lash 以 `CREATE_NEW_PROCESS_GROUP` 启动子进程（子进程默认忽略 Ctrl-C，lash 自行转发 `UserCancel`）。`ExitStatus.graceful` 记录实际机制（`signal` / `console_event` / `none`）。`--kill-after 0s` 语义：跳过协作直接强杀（三端一致）。

**默认值 `0s` = 无限【裁决】。** 不设有限默认值：lash 大量短命令（C-P7 的「快」精神），有限默认会在交互模式下莫名杀掉 `npm install`，违反「人类体验不得牺牲」。代价由 `check` 补偿：**`W_NO_TIMEOUT`**（外部命令 + 无 `--timeout` + 无 `--background`），fix：「加 `--timeout 30s`」「拆分命令」。升级机制 [v2 修订 · M5]：`--strict` 全升 error；或命令级 `--warn W_NO_TIMEOUT=error` 单升。**不经 profile**——PROFILE-SPEC-v2 §6 作用域表没有 `[check]` 段，加它要动 schema；flag 进 argv 可重放。若将来要 profile 化，列为 PROFILE-SPEC v3 的 schema 增补候选，**不进 MVP**。

**错误对象**
```
Err {
  tag: "Timeout", code: "E_TIMEOUT",
  message: "command exceeded --timeout 30s",
  fix: [                                   # fix[] 按「当前版本存在的 flag」条件渲染 [m4]
    "--timeout 60s",
    "split the command into smaller steps"
    # v2 起: "--background then `job wait <id>`"
    # v2 起: "if stuck on I/O after producing output: --stall-timeout 15s"   [m2]
  ],
  data: {
    timeout: "30s", elapsed_ms: 30120,
    partial_output: "…",                   # 有界 tee，上限见下 [M9]
    truncated: true,                       # partial_output 是否被截断
    tree_kill: "guaranteed" | "best_effort",
    graceful: "signal" | "console_event" | "none",
    cancel: { by: "Timeout", graceful_ms: 2000, forced: true }
  }
}
```

**半截输出与流式管道** [v2 修订 · B2]。v1 写的「半截 stdout 不进管道」是绝对裁决，与 C-D6「真流式 + 背压友好」矛盾：`curl big.json | from json` 若流式，超时前已进入 `from json` 的字节不可能被撤回。v2 改为两段：
1. **Result 不含半截输出**：无论流式与否，该调用的 Result 是 `Err(Timeout)`；`partial_output` 只出现在 `data` 中（运行时对流做**有界 tee**，上限 `min(--budget, 4KiB)`，常量进 schema [M9]）。
2. **已流入下游的字节**按 C-D6/C-S5 的中途失败语义处置：`Err` 短路**后续**阶段，不回滚已发生的下游副作用（`| save`、`| each {|x| http post}`），与 `curl` 在第 3 行后 `exit 1` **同构**。这不是超时独有的问题，而是流式语义下所有中途失败共有的问题。

`--timeout` **不改变**该命令的流式性（不强制缓冲到结束——那与「agent 常处理大 JSON」冲突且吃内存）。

**跨平台实现要点。**
- 计时：运行时单一定时器（tokio `timeout` 风格：超时返回 `Err(Elapsed)`，与 `Result[T,E]` 天然对齐），**不用** `setitimer`/`SIGALRM`（Windows 无）。
- 协作信号：POSIX `killpg(pgroup, TERM)`；Windows `GenerateConsoleCtrlEvent(CTRL_BREAK_EVENT, pgid)`（无控制台时为 `none`，见上）。
- 强制：POSIX `killpg(pgroup, KILL)` 或 cgroup `cgroup.kill`；Windows `TerminateJobObject`。

#### 1.4.2 无进展：`--stall-timeout <duration>`（v2）

**语义。** 命令**连续 N 秒**没有 stdout/stderr 字节、也没有退出 ⇒ `cancel(reason=StallTimeout)`。与 `--timeout` 正交：后者是总时长上限，前者是「活着但不动」。

**progress 的定义与边界** [v2 修订 · m2]。progress 只看**管道字节**，不看 CPU/IO。因此 `curl -o big.bin`（写文件、stdout 零字节）、DB 迁移、视频转码会「合法地无 stdout」却持续有进展，按此定义会被误杀。v2 的处置：(a) 文档明示此边界，`--stall-timeout` 的适用场景是「**有输出后停住**」（网络 IO 挂死、等 stdin、死锁）；(b) `StallTimeout` 的 `data` 带进度证据 `bytes_last_interval`、`cpu_ms_delta`，让 agent 能区分「等 stdin」与「静默工作」；(c) `Timeout` 的 fix 推荐语改为「若卡在 I/O（有输出后停住）」（§1.4.1）。

**实现。** 六维中**唯一零平台差异**：读管道线程每收到字节即 `last_progress = now`；计时器每 250ms 检查。

**默认 `0s` = 关闭**（`git gc` 类命令合法地长时间无输出）。

**错误。** `tag: "StallTimeout"`、`code: "E_STALL_TIMEOUT"`，fix：「检查是否等待 stdin（`< /dev/null`）」「网络端点是否可达」「若命令本来就慢且无输出，只用 `--timeout`」。

#### 1.4.3 内存：`--mem <filesize>`（v2）[v2 修订 · M3]

**语义。** Job **整体**内存上限（非单进程）；越界 ⇒ `cancel(reason=MemoryLimit)`，**无协作宽限**。

**诚实性优先**：`mem_enforcement` 的三个值对应三种**语义不同**的机制，不得混标：

| 平台 | 机制 | `mem_enforcement` | 越界时的实际行为 | lash 能否产出 `OutOfMemory` |
|---|---|---|---|---|
| Windows | Job Object `JOB_OBJECT_LIMIT_JOB_MEMORY`（Job 内总和） | `kernel` | 内核拒绝分配，进程通常以分配失败崩溃；`TerminateJobObject` 兜底 | 能 |
| Linux | cgroup v2 `memory.max`（Job 级） | `kernel` | 内核 OOM killer 发 `SIGKILL`。**归因**：lash 读 `memory.events` 的 `oom_kill` 计数前后差分，差分 > 0 才标 `MemoryLimit`，否则标 `termination: "signal"`（外部杀死） | 能（需归因） |
| Linux | `RLIMIT_AS` 降级（每进程；cgroup 不可用时） | **`rlimit`** | 内核让 `mmap/brk` 返回 `ENOMEM`，**不产生终止**：进程可能处理该错误继续跑，或以自己的退出码退出 | **不承诺**；仅在子进程以 `ENOMEM` 类错误退出时尽力映射 |
| macOS | 运行时轮询 `proc_pid_rusage` + 超 RSS 即杀 | `monitor` | lash 观察到超限后主动 `cancel` | 能，但有轮询延迟 |

**【裁决】**
1. **删除 `mem_enforcement: "none"`**：不存在「用户给了 `--mem` 却 unlimited 执行」的状态。平台无任何机制 ⇒ **启动前拒绝** `E_MEM_UNSUPPORTED`（`check` 与 `run` 均报），fix：「本平台无内核级内存上限」。
2. **`rlimit` 单列一级**：它注入的是分配失败，不是内存上限终止；与 Job Object / cgroup 同标 `kernel` 是不诚实的。
3. **`monitor` 级须显式 opt-in**：macOS 或 Linux 降级到监控型时，`--mem 512MiB` 报 `E_MEM_MONITOR_ONLY`（check 期），fix：「`--mem 512MiB --mem-enforcement monitor` 显式接受监控级」。**不**新增 `--mem-monitor` flag（评审建议）；用 `--mem-enforcement <level>` 声明**接受**的最低等级，默认 `kernel|rlimit`。这样 flag 数不增，且 agent 的 argv 里可见它接受了什么等级。
4. cgroup 路径的 `peak` 来源：`memory.peak`（内核 ≥ 5.19），否则省略该键。

> 【待补证】macOS `RLIMIT_AS` 对 `mmap` 的实际效果未实测（评审环境为 Windows，无法代测；评审 Q2 裁定维持待补证）。无论结果如何，按上表 macOS 的 `rlimit` 若被证实无效则直接走 `monitor`。

**错误。** `tag: "OutOfMemory"`、`code: "E_MEM_LIMIT"`、`data: { limit: "512MiB", peak: "513MiB"?, scope: "job"|"process", enforcement: "kernel"|"rlimit"|"monitor", attributed_by: "job_object"|"cgroup_oom_kill"|"monitor"|"enomem_exit" }`，fix：「`--mem 1GiB`」「编译/打包类命令内存峰值本就高，建议 `--background`」。

#### 1.4.4 输出量：`--limit` / `--budget`【继承 C-A3，只补交互】[v2 修订 · M9]

- 截断**不是错误**：返回值带 `total` / `truncated` / `hint`，退出码 0。
- **与 `--timeout` 的优先级【裁决】**：`Timeout`/`OutOfMemory` > `Budget`。超时是失败，截断是「成功 + 截断」。
- **`--budget` 默认随 `--format`【裁决，v2 补契约】**：`human` 宽松（1MiB）、`json` 收紧（64KiB）；非 TTY 默认 machine ⇒ 收紧（C-D7）。T1 默认因此不是单一常量，`describe <cmd>` 对 `--budget` 显示**双默认** `default: {human: "1MiB", machine: "64KiB"}`，且 `--explain` 记录本次生效值（进 I2 的 flag 等价路径）。
- **错误 envelope 不受 `--budget` 截断**：错误值不能被预算截掉 `tag/fix`（L3）。其大小由内部常量封顶：`partial_output` 上限 = `min(--budget, 4KiB)`。

#### 1.4.5 重试：`--retry N` + `--retry-on <tags>` [v2 修订 · B3/M10/m10/n2]

**语法**
```
# 内建命令：--retry-on 省略 ⇒ 重试集合 = 签名中 retryable: true 的 tag
get users --retry 2

# 外部命令：idempotent 默认 unknown ⇒ check 期需 --assume-idempotent 或 extern 声明
curl https://api.example.com/data --timeout 10s --retry 3 --assume-idempotent --retry-on timeout

# --retry-on 给出 ⇒ 替代默认集合（可扩大到 timeout，也可缩小）
get users --retry 3 --retry-on rate_limited

# ✗ check 拒绝
rm -rf build --retry 1                          # E_RETRY_NON_IDEMPOTENT（idempotent: false）
curl https://x --retry 2                        # E_RETRY_IDEMPOTENCY_UNKNOWN（外部命令，未声明）
get users --retry 1 --retry-on transient_net    # E_RETRY_ON_UNKNOWN_TAG
curl https://x --retry 1 --retry-on 22          # E_RETRY_ON_EXIT_CODE（白名单用 tag 不用退出码）
```

**判定式（替代式，非交集）【裁决】。**
- `--retry-on` **省略** ⇒ 重试集合 = 该命令签名中 `retryable: true` 的 tag（内建）；外部命令 = ∅，除非有 `extern` 声明（v2）。
- `--retry-on <tags>` **给出** ⇒ 重试集合 = **给定的 tag 集合**（替代默认集合）。可扩大（`timeout`）也可缩小（只 `rate_limited`）。
- `--retry-on` 的每个 tag 必须是该命令已知的 tag（内建签名 `retryable_tags` ∪ 核心 tag；外部命令为 `extern` 声明的 tag 值集合），否则 `E_RETRY_ON_UNKNOWN_TAG`。

v1 的「可重试 = `retryable: true` ∩ `--retry-on`」已删除：它让 `--retry-on timeout`（`Timeout.retryable = false`）永远为空集，与同一节的逃生口自相矛盾。

**默认 `retryable` 分类（错误 tag 层面，跨平台归一 C-F1）。** 这是「`--retry-on` 省略时的默认集合」，**不再是硬门**：

| tag | 默认 `retryable` | 理由 |
|---|---|---|
| `Timeout` / `StallTimeout` | 否 | 重试超时命令大概率再超时；网络抖动场景可显式 `--retry-on timeout` |
| `TransientNetwork`（连接重置、DNS 临时失败、HTTP 429/502/503/504） | 是 | 抖动是常态 |
| `RateLimited` | 是 | 必须退避 |
| `NotFound` / `PermissionDenied` / `Usage` / `Canceled` | 否 | 重试只会更糟或违反用户意图 |
| 外部命令退出码 | unknown → 否 | 退出码语义不可知（C-A5） |

**白名单语法用错误 tag 字符串，不用退出码数字【裁决】。** `--retry-on 22,56,28` 拒绝（`E_RETRY_ON_EXIT_CODE`，fix：「用错误 tag」）。退出码 → tag 的映射是 `extern` 声明的**数据**（v2）：`retryable_exit_codes = [22, 56, 28] → "TransientNetwork"`；`check` 规则：`--retry-on` 的 tag ∈ 该命令的 tag 值集合，否则 `E_RETRY_ON_UNKNOWN_TAG`（与上一条同一规则，评审 m10）。

**与 C-A5 幂等性的耦合（本维最重要的对齐点）。**
- `idempotent: false` + `--retry > 0` ⇒ `check` 报 **`E_RETRY_NON_IDEMPOTENT`**，fix：「去掉 `--retry`」。
- 外部命令 `idempotent` 默认 `unknown` + `--retry > 0` ⇒ `check` 报 **`E_RETRY_IDEMPOTENCY_UNKNOWN`** [M10]，fix 三选项与 C-A5 对齐：「`--assume-idempotent`（记审计）」「`extern` 声明 idempotent」「先 `--dry-run`」。
- **`--assume-idempotent` 固定 `profile_overridable: false`**【继承 PROFILE-SPEC-v2 §10.1】：profile 不能替 agent 做出「我保证幂等」的断言。

**MVP 的诚实边界**：MVP 内 `--retry` 对外部命令**只在 `--assume-idempotent` 下可用**，且可重试的 tag 只有 `Timeout`（外部命令的退出码不映射 tag）。A3 验收对象因此是内建命令 `get`/`http`。

**重试耗尽【裁决】。** 抛**最后一次原始错误**（保留原 tag/code/fix），`data` 追加 `attempts: 4, backoff_total_ms: 6500`，`fix` 追加「已重试 3 次仍失败：检查端点状态」。**不**包装成 `RetryExhausted`——下游 `match` 应匹配原始原因（C-F1 字符串 tag 匹配）。

**退避与确定性**：指数退避 + 抖动，`base = --retry-backoff`（默认 `500ms`）；抖动序列 = `f(--seed, attempt_index)`，无 `--seed` 时用运行时随机（replay 记录每次尝试的 `exit_code` 序列，见 §1.5）。`--explain` 的 info 段给出 `worst_case_duration = retry × (timeout + backoff_max)` 作为**估计**，不是契约。

**每次尝试独立 Job【裁决】。** `--timeout` / `--mem` 对每次尝试独立生效。

#### 1.4.6 后台：`--background` + `job` 命令族（v2）[v2 修订 · B1/M4/m6]

**语义。** 命令启动后立即返回 **Job 句柄**（结构化值 `{id, started_at, output_path}`），脚本继续；`job wait <id> [--timeout <duration>]` 阻塞并返回该命令的 Result；`job list` / `job cancel <id>` / `job logs <id>`。句柄以服务进程分配的 `id` 为**唯一键**，不含 `pid`（跨进程无意义）。

**生命周期：谁持有 Job 句柄（B1 的核心修订）。** v1 写「挂 session 即可跨调用存活」在 v3 §3.5「每次调用新进程」+ Windows `KILL_ON_JOB_CLOSE` 下**不可实现**：lash 调用进程退出 ⇒ 最后一个 Job 句柄关闭 ⇒ 后台 Job 随之被杀。若为存活而不设 `KILL_ON_JOB_CLOSE`，lash 崩溃即泄漏整棵树。两个目标只能由一个**外在于调用进程的持有者**同时满足：

| 路径 | Job 句柄持有者 | 脚本退出时 | 跨调用 |
|---|---|---|---|
| **无 `--session`** | 调用进程 | `cancel(reason=ParentCancel)`，**不留孤儿**（与 `nohup` 的本质区别）；warning `W_BG_NO_SESSION` | 否 |
| **有 `--session`** | **会话服务进程**（持有该 session 全部 background Job 的 Job 句柄；Windows 上是 `KILL_ON_JOB_CLOSE` 的句柄所有者；POSIX 上作为 subreaper） | Job 存活，归服务进程托管 | **是**（经服务进程） |

**A8 的前置因此是「会话服务进程」**——v3 §5.2-7「常驻/守护模式」的特化，而**不是** v3 §5.2-5 的「session 快照」（那是数据快照，不是进程托管）。`job wait <id>` 在「下一次调用」里执行时，是新进程向服务进程查询。无 session 路径维持 v1 语义（调用进程就是持有者，成立）。

**并行惯用法** [m6]：
```
let a = curl https://a.example/big.json --background --timeout 2m
let b = curl https://b.example/big.json --background --timeout 2m
job wait $a.id
job wait $b.id
```
多 Job 完成顺序非确定 ⇒ **含 ≥ 1 个 background Job 的脚本，无论有无 session，`--replay` 均拒绝**（复用 `E_REPLAY_SESSION_UNSUPPORTED`，`data.reason: "background_jobs"`）。

**`job wait --timeout` 到期的错误对象** [M4]：返回 `Err{tag: "WaitTimeout", code: "E_JOB_WAIT_TIMEOUT", data: {job_id, state: "running", elapsed_ms}, fix: ["job wait <id>", "job cancel <id>", "job logs <id>"]}`。**不取消 Job**。它与命令级 `Timeout` 是不同 tag——若复用 `Timeout`，下游 `match e.tag == "Timeout"` 会把一个仍在运行、可继续等待的 Job 当成已杀的命令去「修超时」（L3 失败）。同名 flag 维持（都是「等待的上限」），`check` 对 `--background --timeout X` + `job wait --timeout Y` 给 hint。

**`--background` 固定 `profile_overridable: false`**（改变返回时机，调用方必须显式知道）。

**与 Nushell 的差异【事实】。** Nushell `job spawn` 返回整数 id、闭包返回值被丢弃；lash 返回可等待的句柄且 `job wait` 返回完整 Result。

#### 1.4.7 语法熵检验（C-S8）

全部预算量纲 `--<resource> <amount>` 同形（一等类型字面量，无单位歧义）；计数与开关各一形态。两两组合：

| 组合 | 关系 |
|---|---|
| `--timeout` × `--stall-timeout` | 正交，先触发者赢；`check`（v2）：`--stall-timeout > --timeout` 给 `W_STALL_GT_TIMEOUT` |
| `--timeout` × `--retry` | 正交，每次尝试独立 timeout |
| `--mem` × `--retry` | 正交，每次尝试独立 Job |
| `--background` × `--timeout` | 有交互（§1.4.6），已文档化 + hint |
| `--retry` × `idempotent` | **非正交，有约束**（有意：语言层不变量优先于正交性） |
| `--retry` × `--retry-on` | 非正交（`--retry-on` 无 `--retry` 时无意义 ⇒ `E_RETRY_ON_WITHOUT_RETRY`） |
| `--limit/--budget` × 全部 | 正交 |

**熵 = 1**：同一预算语义只有一种写法；约束均由 `check` 静态捕获。

#### 1.4.8 内建命令上的预算 flag [v2 修订 · M2，新增]

v1 的预算语义全部是**进程**语义（Job、树杀、`partial_output`），而 `[defaults.<cmd>]` 只对内建命令生效 ⇒ MVP 内 `profile_overridable: true` 的 `--timeout` 没有任何合法目标。v2 定义内建命令上的预算 flag：

| flag | 内建命令语义 | `data.tree_kill` | 备注 |
|---|---|---|---|
| `--timeout` | 命令内部总墙钟（同一运行时定时器） | 省略该键 | `Err` 结构与外部命令相同 |
| `--stall-timeout` | 无响应字节 | 省略 | 仅 IO 类内建命令（`http`/`get`）有意义；其它内建 ⇒ `E_FLAG_NOT_APPLICABLE` |
| `--mem` | — | — | 内建命令 ⇒ `E_FLAG_NOT_APPLICABLE`（check 期）；内建的内存由 lash 自身进程预算管理，不属本专题 |
| `--retry` | 同外部命令；可重试 tag 来自内建签名 | 省略 | 内建 HTTP 的 `TransientNetwork`/`RateLimited` 由内建产生，无需 `extern` |

**【裁决】** 两个实现族（extern Job 路径 / builtin 运行时路径）是**实现层的事实**，用户可见的 flag 名、错误 tag、`fix[]` 结构三端一致、两族一致。A5 验收对象因此为 `[defaults.get] timeout = "10s"` + `[defaults.http] retry = 2`。

### 1.5 与 Cancellation / 可重放 / profile 的交互汇总

**Cancellation**：见 §1.3。本专题不新增取消机制，只补 `cancel_reason`、`termination`、`tree_kill`、`graceful`、`mem_enforcement` 五个字段。

**可重放【裁决】。** 墙钟是「预算的边界条件」而非「状态的输入」：
1. `--timeout 30s` 是 argv ⇒ 自然进四元组 `(argv, cwd, env_diff, profile_hash)` ⇒ replay 时预算值逐字节相同。
2. 墙钟**结果**不可重放也不该重放。`--replay` 遇到原日志记 `termination: "budget"` 时，**整体重放原 `Err(Timeout)` 值**并标 `replay_of: "timeout"`——下游的重试/分支逻辑仍可测。
3. **重放单元 = 一次外部命令调用的 Result**（含 `attempts` 与每次 `exit_code`）[m3]；尝试级数据只作为 `data` 字段重放，不单独驱动控制流。
4. 与 `--at`/`--seed`（C-A2）同一精神：时间可以注入，墙钟结果不可注入。
5. 含 background Job 的调用 ⇒ 拒绝重放（§1.4.6）。

**profile defaults**：见 §4.1（含两报告分歧的裁决）。

### 1.6 专题 A 的 MVP / v2 / 不做

**MVP**（与 v3 §5.1 第 19 条「Cancellation 取代裸信号」合并实现）[v2 修订 · B2/B3/M2/M5/m4]

| # | 项 | 验收要点 |
|---|---|---|
| A1 | Job 对象（内部）：每次外部命令 = 一个 Job；Windows Job Object（`KILL_ON_JOB_CLOSE`，不设 `BREAKAWAY_OK`）；Linux cgroup v2 → 进程组 + subreaper；macOS 进程组；`ExitStatus` 带 `termination` / `terminated_by_cancel` / `cancel_reason` / `tree_kill` / `graceful` | 三端：`node mid.js`（派生 detached 孙进程）被 `--timeout` 杀后孙进程不存活；Windows `tree_kill == "guaranteed"`；Linux 无 cgroup 时 `"best_effort"`；无控制台的 Windows 下 `graceful == "none"` |
| A2 | `--timeout <duration>` + `--kill-after`（默认 2s）：`Err(Timeout)` 带 `fix[]`（仅 MVP 存在的 flag）+ `data.{elapsed_ms, partial_output, truncated, tree_kill, graceful}` | 流式模式下：下游收到 `Err(Timeout)` 且 Result 不含半截数据；非 TTY 下 stderr 为结构化 `Err{tag:"Timeout"}`，退出码 1；GNU timeout 的「rc=124 + 空 stderr + 半截 stdout 当成功」三反例全部变正例 |
| A3 | `--retry N` + `--retry-on <tags>`（替代式）：`E_RETRY_NON_IDEMPOTENT` / `E_RETRY_IDEMPOTENCY_UNKNOWN` / `E_RETRY_ON_UNKNOWN_TAG` / `E_RETRY_ON_EXIT_CODE`；耗尽抛原始错误 + `attempts` | `get users --retry 2` 对 `NotFound` 不重试、对 `RateLimited` 退避重试；`get users --retry 2 --retry-on timeout` 对 `Timeout` 重试（替代式生效）；`rm --retry 1` 被拒；`curl … --retry 2` 无 `--assume-idempotent` 被拒 |
| A4 | `check` 规则（**仅含 MVP 存在的 flag**）：`W_NO_TIMEOUT`（`--strict` 或 `--warn W_NO_TIMEOUT=error` 升级）、`E_RETRY_NON_IDEMPOTENT`、`E_RETRY_IDEMPOTENCY_UNKNOWN`、`E_RETRY_ON_UNKNOWN_TAG`、`E_RETRY_ON_EXIT_CODE`、`E_RETRY_ON_WITHOUT_RETRY` | 零副作用；`W_STALL_GT_TIMEOUT` / `W_BG_NO_SESSION` 随 v2 的 flag 落地 |
| A5 | profile 交互：`--timeout/--retry/--retry-on/--limit/--budget` 进 `profile_overridable: true`；`--background/--assume-idempotent/--kill-after/--retry-backoff` 固定 false | `[defaults.get] timeout = "10s"` 与 `[defaults.http] retry = 2` 生效且 `--explain.overrides[]` 可见；`[defaults.get] retry_backoff = "1s"` ⇒ `E_PROFILE_PARAM_LOCKED` |

**v2**

| # | 项 | 前置 |
|---|---|---|
| A6 | `--stall-timeout`（零平台差异；progress = 管道字节，`data` 带进度证据） | A1 稳定 |
| A7 | `--mem`：Windows `JOB_MEMORY`（kernel）/ Linux cgroup v2（kernel，`oom_kill` 差分归因）→ `RLIMIT_AS`（rlimit）/ macOS 监控型（monitor，显式 opt-in）；无机制 ⇒ `E_MEM_UNSUPPORTED` | **评审补证 macOS**（待补证） |
| A8 | `--background` + `job wait/list/cancel/logs`；**有 session 时由会话服务进程托管**；无 session 时 `ParentCancel`；含 background Job ⇒ 拒绝重放 | **会话服务进程**（v3 §5.2-7 特化，随 v2 session 快照一起落地） |
| A9 | `extern` 声明附 `retryable_exit_codes` → tag 映射；`--retry-on` 与 extern tag 一致性检查 | v3 C-A5 `extern` |
| A10 | `W_STALL_GT_TIMEOUT`、`W_BG_NO_SESSION` 两条 check 规则 | A6 / A8 |

**明确不做**

| 不做 | 理由 |
|---|---|
| 把 124/137 当 lash 退出码 | 退出码是外部边界不是信息载体（C-S4） |
| 默认 `--timeout` 有限值 | 违反「人类交互不得牺牲」；长命令被莫名杀掉 |
| 「超时后把半截 stdout 当成功」或任何「部分成功」状态 | 违反 L2；症状掩盖原因 |
| **lash 调用进程直接持有跨调用存活的 Job 句柄** [v2 · B1] | Windows 下与 `KILL_ON_JOB_CLOSE` 对立（ lash 崩溃即泄漏整棵树）；跨调用托管只能由会话服务进程承担 |
| `retryable` 基于退出码数字白名单 | 退出码跨程序不归一；用 tag（C-F1） |
| 对 `idempotent: false` 的命令静默重试 | 违反 C-A5 |
| `--background` 脱离 session 存活 | 违反 §3.5 默认无状态 + 可重放 |
| Windows 上设 `BREAKAWAY_OK` | 破坏树杀保证 |
| `--mem` 的 `monitor`/`rlimit` 级静默当 `kernel` 级；`mem_enforcement: "none"` 仍执行 | 违反 C-P5 / L2 |
| `RetryExhausted` 包装 tag；`job wait --timeout` 复用 `Timeout` tag | 下游应匹配原始原因；包装丢失原 fix；`WaitTimeout` 与 `Timeout` 语义不同 |
| 用户可见概念中出现 POSIX 信号名（`SIGTERM`） | 信号是实现层；`--kill-after` 命名见 §8 m9 |

---

## 2. 专题 B：配置语言

### 2.1 问题陈述

PROFILE-SPEC-v2 §4.1 裁定 profile 用 TOML，「无表达式、无变量引用、无字符串插值、无条件、无平台分支」；I1 要求「配置是数据」。任务书问：当配置需要**条件、引用、计算、工具断言、跨文件组合**时 TOML 表达力不足——是否需要一门配置 lang，还是坚持 TOML，或第三条路？

### 2.2 五个「TOML 写不出」场景的逐个检验

【推断，依据 16 报告 §1.2】张力是真实的，但多数场景**在 lash 的信任模型下本来就不该由配置层做**：

| # | 场景 | TOML 写得出？ | 该由配置层做？ | 结论 |
|---|---|---|---|---|
| 1 | **条件**：CI 下 `limit = 20` 否则 `50` | ✗ | **否**。依赖运行时状态 ⇒ 同一 profile 含义随调用变化 ⇒ 违反 L1 与 I2。正确做法：两个 profile + 调用方选 `--profile ci` | 伪命题 |
| 2 | **秘密引用**：`GH_TOKEN` 来自 keychain | ✗（字面写泄密） | **是**。v2 §9.5 已解：`secret://ci/gh-token` 整值 URI | 真需求，已有解 |
| 3 | **计算**：`LOG_LEVEL = upper(NODE_ENV)` | ✗ | **否**。制造求值顺序问题；`--explain` 须先求值；哈希须覆盖求值结果。正确做法：直接写结果 | 伪命题 |
| 4 | **工具断言**：需要 node ≥ 20 | ✓ `[tools.node] version = ">=20"` | **是**，但形态是**声明**而非探测；探测在 `check`/`--explain`（v2 §10.2） | 非问题 |
| 5 | **跨文件组合**：web 继承 base | ✗（TOML 无 include） | **是**。唯一一个 TOML 在数据层真写不出、且配置层真需要的场景。v2 用 `extends`（≤3）解决 | 真需求，已有解 |

**剩余真缺口**：按平台分支（显式表，§2.7）、同文件 DRY（§2.6 裁为不做）、**跨 profile 的「叶子复用祖先某个值」**（v1 用 `profile:` 解决，v2 撤销——见 §2.5 与 §8 M6）。

### 2.3 为什么「配置即代码」在 shell 里是惯例，以及它为什么不适合 lash

【事实，16 报告 §2 一手核实】四种采用「配置即代码」的 shell：

| 实践 | 配置是代码？ | 非交互调用默认加载？ | 关键事实 |
|---|---|---|---|
| Nushell `config.nu` | 是（parse + evaluate，官方文档明言可「Run any other applications or commands at startup」） | **否**：`nu -c "ls"` 不加载 `env.nu`/`config.nu` | 有 `-n/--no-config-file` 全关开关；autoload 按文件名字节序（`10.nu` 排在 `9.nu` 前） |
| Elvish `rc.elv` | 是 | **否**：运行脚本不 evaluate rc | `-compileonly` 明言不能用于检查 rc |
| fish universal variables | 否（但是**磁盘持久可变状态**） | 是（持久） | 官方警告「不要在 `config.fish` 里 append，否则每个新 shell 都会变长」 |
| direnv `.envrc` | 是（bash 代码） | 仅交互提示符 | FAQ 自承「导不出别名和函数」；前提 Unix-like，**不支持原生 Windows** |

三条推论：
1. 它们全部需要「别加载」开关，且 Nushell/Elvish 的非交互调用**默认不加载**配置——这是 t3 报告（[03-Niubash-兼容路线.md](03-Niubash-兼容路线.md) §2 实测 `niu -c` 0 别名 / `niu -ic` 33 别名）问题的同构根源 [n3]。lash 的 I1「只显式引用」是对这个事实的直接吸收。
2. 「配置即代码」在 shell 里出现，是因为**该 shell 没有别的配置载体**，不是因为代码比数据更好。
3. 工业级「约束后的代码」（CUE / Dhall / Jsonnet / Starlark）全部在把代码约束得像数据。它们解决的是「必须写代码时如何安全」；lash 的配置层**没有「必须写代码」这个前提**。Dhall 证明配置即代码可以保证终止——所以反对它的理由**不是**「会 hang」，而是 I1「含义在字面」。

### 2.4 四方案与裁决 [v2 修订 · M6]

| 方案 | 形态 | 决定 | 核心理由 |
|---|---|---|---|
| **A 纯 TOML** | profile = 纯 TOML，不足处在调用方脚本解决 | **基线** | I1 完整；`profile check` 纯静态零 normalizer；哈希 = 文本规范化 IR；LLM 语料最多 |
| **B 独立配置 DSL** | 自造语法 | **否决** | 零语料；实现成本 = 一门语言；哈希对象须是求值结果 ⇒ 需 canonical normal form；L3 的 fix 对新语言不可预估；与 C-D5 格式总线不对齐 |
| **C lash 子集做配置** | `.lash` 声明子集 | **否决** | I1 直接失守（它就是代码，v2 §13.3 永不做）；子集边界即规范——Starlark 要做到确定性/密封/终止，其规范达 4838 行，**成本 ≈ 方案 B**；C-S2 冲突；Nushell 已示范代价 |
| **D TOML + 外部世界引用** | TOML 基座 + 整值 URI 引用 | **采纳（窄版，v2 收缩）** | 见 §2.5 |
| **D-多 profile 叠加** [v2 新增对照] | `--profile base --profile web` 标量叠加（PROFILE-SPEC-v2 §13.2 已列为 v2 项） | **维持 v2 既有项，作为 `profile:` 的替代** | 零新前缀即可覆盖「叶子复用祖先值」的大部分场景；评审 §5-4 指出它是 `profile:` 的直接竞争者 |

**A 与 D 的关系**：D = A + 一条窄门（两类 URI 前缀）。两者已是 PROFILE-SPEC-v2 既有项，本文只补「值不进哈希」。若实现期发现 `env-inherit:` 的 `--explain` 改动超预算，退回 A 不损失任何 I1/I2/I3 性质。

### 2.5 方案 D（窄版）规格 [v2 修订 · M6：移除 `profile:`]

**分层结构**
```
第 0 层  纯 TOML（schema = 1）                       ← MVP，不变【继承 v2 §4.1】
第 1 层  整值 URI 引用（外部世界）                     ← 只有两类
          ├ secret://<store>/<path>                  ← MVP 已有【继承 v2 §9.5】
          └ env-inherit:<NAME>                       ← v2 已列【继承 v2 §13.2】
第 2 层  不存在                                      ← 永不开：表达式、插值、if、算术、函数
第 1.5 层 配置内部引用（profile:）                    ← v2 撤销；v3 候选（进入条件见下）
```

**为什么撤销 `profile:`**（评审 M6/M7，本文接受）：
1. `secret://` 与 `env-inherit:` 引用的是**配置之外的世界**（keychain、父进程环境）；`profile:` 引用的是**配置内部的另一个值**。「含义 = 那边的那个值」正是**变量引用**的定义。PROFILE-SPEC-v2 §4.1 字面是「无变量引用」；16 报告 §1.3 自己把「变量引用 `ref = other`」列为有意不做。v1 用「整值 URI」的形式把它做了回来，却在影响表里把 §4.1 标成「维持」——那是修订，不是维持。
2. 它解决的「跨 profile DRY」已被 `extends`（标量继承）解决；多 profile 叠加（§2.4 D-叠加）再覆盖一层。它真正多出来的能力只有「让叶子里的两个键绕道祖先复用同一个值」，而 §2.6 刚裁决「同文件接受重复」——两条裁决方向相反。
3. 成本不是「百行级」：第三种前缀 + 两条错误码 + explain 字段 + 信任摘要的「展开值 + 来源」+ 三个未定义语义（祖先字面值 vs 有效值、TOML 类型层的 IR 引用节点、一码多因）。
4. **v3 候选的进入条件**（与 v2 对 `extends` 推 v2 的条件同构）：出现 ≥ 2 个真实项目 profile 的实测需求，且多 profile 叠加被证实不够用。届时须同时定义评审 M7 的三项。

**语法示例（含正反例）**

```toml
# <config-dir>/profiles/base.toml   ← 用户目录
schema  = 1
summary = "通用开发环境"

[defaults.get]
timeout = "10s"          # 专题 A 的 flag（profile_overridable: true）

[tools.node]
version = ">=20"
```

```toml
# <workspace>/.shell/profiles/web.toml   ← 项目目录
schema  = 1
summary = "web 包：继承 base"
extends = "base"

[env]
NODE_ENV   = "test"
LOG_LEVEL  = "env-inherit:LOG_LEVEL"      # 第 1 层·v2：从父进程继承，缺失报错

[defaults.get]
limit   = 50                               # 与祖先重复 ⇒ 接受重复（§2.6）
timeout = "30s"                            # 覆盖祖先（被遮蔽者可见，I3）

[tools.rg]
version = "^14"
```

```toml
# ✗ profile check 必拒
schema = 1
[env]
LOG_LEVEL = "${NODE_ENV}"                              # ✗ E_PROFILE_INTERPOLATION（已有）
[defaults.get]
limit     = "profile:base/defaults.get.limit"          # ✗ E_PROFILE_UNKNOWN_KEY / E_PROFILE_INTERPOLATION 类错误：v2 不识别此前缀
count     = "x secret://ci/t"                          # ✗ E_PROFILE_SECRET_HANDLE_EMBEDDED（引用必须整值）
```

**三条设计规则**（v1 四条，去 `profile:` 后合并为三条）：
1. **引用必须是整值 URI**（继承 v2 §9.1 对 `secret://` 的规则）：嵌入字符串 ⇒ `E_PROFILE_SECRET_HANDLE_EMBEDDED`（MVP 现名；v2 泛化为 `E_PROFILE_REF_EMBEDDED` 时保留旧码为别名，评审 Q6 裁定）。
2. **引用的只能是配置之外的世界**：keychain（`secret://`）、父进程环境（`env-inherit:`）。**配置内部不得引用配置**——这是 §4.1「无变量引用」在 URI 时代的精确表述。
3. **不加「默认值」表达式、不加「条件」**：默认值由 T1/T2/T3 三层承担；条件由调用方承担；平台分支用显式表。

**两类引用的语义对照**

| 引用 | 何时解析 | 值是否进哈希 H | `--explain` 显示 | 缺失行为 |
|---|---|---|---|---|
| `secret://` | 调用时（能力鉴权后） | **否**（句柄文本进 H） | 句柄本身（I3 脱敏） | `E_SECRET_NOT_FOUND` / `E_SECRET_CAP_DENIED` |
| `env-inherit:` | 调用时 | **否**（句柄文本进 H）【裁决】 | `--explain` 显示展开值 + `resolved_from: "env:NAME"`；**`--trace`/审计/快照默认显示句柄 `env-inherit:NAME` 而非值**，与 `secret://` 一致；`env_diff.set` 中来源为 `env-inherit:` 的值按凭证类键名脱敏（与 `overrides[].inherited_value` 同规则）[m7] | `E_ENV_INHERIT_MISSING`，fix：「`--env NAME=…`」或在祖先 profile 写字面值 |

**`env-inherit:` 的值不进哈希【裁决】。** 若值进 H，同一 profile 在不同父环境下 H 不同，信任锚失效、三端同哈希不可证。I2 的 flag 等价路径：`--explain.effective.env_diff.set` 输出展开值，作为 `--env NAME=<展开值>` 重传。

**I1/I2/I3 对齐自检**

| 不变量 | D（窄版）如何守住 |
|---|---|
| **I1** 数据非代码、只显式引用 | URI 是**字符串数据**，不是表达式；解析器只认识两个前缀；无求值、无顺序、无副作用、**无配置内部寻址** |
| **I2** flag 等价可重放 | `--explain` 输出展开值 + 来源；作为 flag 重传逐字节相同。哈希对象仍是文本，无需 normalizer |
| **I3** 每值可溯源 | `sources[]` 对 URI 值显示 `source: {layer: "profile", path, line}` 且 `resolved_from`；被覆盖的祖先值仍可见（`shadowed[]`） |
| **C-S2** 一套引用规则 | profile 内没有 lash 脚本的 `$X`/`${X}`；`${…}` 仍 `E_PROFILE_INTERPOLATION` |
| **信任模型** 哈希锚定文本 | H 只覆盖本文本（+ `extends` 闭包）；信任摘要显示展开值 + 来源 |
| **§4.1 无变量引用** | 两类 URI 均指向外部世界；配置内部引用不存在 [v2] |

### 2.6 同文件 DRY：唯一的真空白，裁决为不做

场景：`[defaults.get] limit = 50` 与 `[defaults.list] limit = 50` 想写一处。

| 方式 | 代价 |
|---|---|
| 字符串插值 | 击穿 I1；插值结果参与哈希 |
| 字段引用 | 需要求值顺序 + 类型系统；这是把 Jsonnet 塞进 profile |
| **接受重复** | 代价是「改一处忘另一处」；v1 提议的 `W_PROFILE_DUPLICATE_LITERAL` 在 v2 **删除**（评审 m11：同文件两个 `50` 相等是常态，规则要判断「同类」必须知道字段语义，是会持续调参的 lint；若将来要做，放 `profile check --pedantic`） |

**【裁决】接受重复，不加检测规则。** 数据重复不导致逻辑分叉，只导致不一致。跨文件 DRY 由 `extends` + 多 profile 叠加解决，同文件 DRY 的量级很小。

### 2.7 平台分支：显式表，三平台全写是有意的不便 [v2 修订 · m8]

```toml
[tools.custom-tool]                                   # v2：tools.<name>.path
version = "1.0"
platform = { windows = "C:/tools/ct.exe", macos = "unavailable", linux = "unavailable" }
```

**【裁决】** 平台分支只用显式表；`check` 要求**三键齐全**（评审 Q5 裁定），**允许值 `"unavailable"` 表示「本平台不提供」**：探测时按 `required = false` 处理，`--explain` 显示 `tools.<name>.unavailable_on: ["macos", "linux"]`。写一个不存在的路径会在探测时变成 `E_PROFILE_TOOL_UNMET`，哨兵是诚实表达「其它平台没有」的唯一方式。三平台全写让平台差异在 `--explain` 里**可见**。

### 2.8 对 PROFILE-SPEC-v2 条目的影响 [v2 修订 · M6/n5]

| v2 条目 | 本文建议 | 性质 |
|---|---|---|
| §4.1「无表达式、无变量引用、无字符串插值、无条件、无平台分支」 | **维持原文**（去 `profile:` 后无需修订）；只加一句「`secret://`/`env-inherit:` 是对外部世界的引用，不是变量引用」 | 措辞补充 |
| §9.1/§9.5 `secret://` 整值 + 解析器契约 | **维持** | 无变化 |
| §13.2 `env-inherit:NAME` | **维持**为 v2；**明确值不进哈希**；新增 `E_ENV_INHERIT_MISSING`；`--trace`/`env_diff.set` 中按凭证名脱敏 | 需 v2 明确 |
| §13.2 `[env]` 平台分支表 / `[tools.X] path` 平台表 | **维持**；三键齐全 + `"unavailable"` 哨兵 | 无变化 + 哨兵 |
| §12 规则表 | 新增候选：`E_PROFILE_REF_EMBEDDED`（泛化句柄嵌入错误到两类前缀，旧码保留别名）、`E_ENV_INHERIT_MISSING`、`E_PLATFORM_TABLE_INCOMPLETE` | v2 候选 |
| §11.1 `--explain` | 新增候选：`sources[].resolved_from`（`env-inherit:` 的展开来源） | v2 候选 |
| §13.3「用本语言写配置」永不做 | **维持**；§2.4 方案 C 的否决是其论证补充 | 论证补充 |
| §17 开放问题 5（句柄类型化表 vs URI） | **本文不裁，仅记录倾向 URI**（裁决权在 PROFILE-SPEC v3）[n5] | 记录 |

### 2.9 专题 B 的 MVP / v2 / 不做 [v2 修订 · M6/m11]

**MVP**：不变。纯 TOML（第 0 层）+ `secret://`。本文**不向 MVP 添加任何配置语言特性**。

**v2**
| # | 项 |
|---|---|
| B1 | `env-inherit:<NAME>`：值不进哈希；`E_ENV_INHERIT_MISSING`；`--explain.resolved_from: "env:NAME"`；trace/审计脱敏 |
| B2 | `E_PROFILE_REF_EMBEDDED`（泛化句柄嵌入错误到两类前缀，旧码别名） |
| B3 | `[tools.<name>] path` 平台分支显式表 + 三键齐全 + `"unavailable"` 哨兵 |

**v3 候选**
| # | 项 | 进入条件 |
|---|---|---|
| B4 | `profile:<ancestor>/<path>` 配置内部引用 | ≥ 2 个真实项目 profile 实测需求，且多 profile 叠加不够用；须同时定义祖先字面值 vs 有效值、IR 引用节点、错误码分因 |

**不做（永不做）**

| 不做 | 理由 |
|---|---|
| 独立配置 DSL（方案 B） | 零语料 + 一门语言成本 + normalizer 哈希 + L3 fix 不可预估 |
| 用 lash 子集/本语言写配置（方案 C） | I1 直接失守；子集规范成本 ≈ B；Nushell 已示范代价 |
| 表达式层 / 字符串插值 / `if` / 算术 / 函数 / 「默认值」表达式 | 击穿 I1；哈希对象从文本变成求值结果；条件击穿 I2 |
| **同文件字段引用**（任何形式，含 `profile:` 指向同文件） | 引入「谁先定义」顺序问题；§4.1 无变量引用 |
| 按运行时状态选择 profile 内的值 | L1/I2；正确做法是多 profile + 调用方选 |
| 第 3 种引用前缀不经评审新增 | 每加一种引用必须同时定义前缀 + check 规则 + explain 字段 |
| `W_PROFILE_DUPLICATE_LITERAL` 进默认规则表 | 评审 m11；若做，`--pedantic` |
| KDL / 其他格式替换 TOML | 语料、解析器、C-D5 复用三理由仍成立；KDL 记录为 v3 换格式候选 |

---

## 3. 跨平台注意事项（两专题合并）[v2 修订 · m1/m5/M3]

| 主题 | Windows | macOS | Linux | 一致点 |
|---|---|---|---|---|
| 树杀 | Job Object（内核保证） | 进程组（尽力） | cgroup v2（保证）→ 进程组 + subreaper（尽力） | 用户只见 `tree_kill` |
| 协作取消 | `CTRL_BREAK_EVENT`，**无控制台时为空** | `SIGTERM` | `SIGTERM` | 用户只见 `--kill-after`、`cancel_reason`、`graceful` |
| 内存上限 | `JOB_MEMORY`（kernel） | 监控型（monitor，opt-in）【待补证】 | cgroup v2（kernel）→ `RLIMIT_AS`（rlimit） | 用户只见 `mem_enforcement` + `scope` + `attributed_by`；无机制 ⇒ 拒绝 |
| 无进展检测 | 运行时逻辑 | 同 | 同 | **零差异** |
| 重试退避 | 运行时逻辑 | 同 | 同 | **零差异**；抖动 = `f(--seed, attempt)` |
| 后台 Job 托管 | 会话服务进程持有 Job 句柄 | 同（subreaper） | 同（subreaper） | 用户只见 `job wait/list/cancel` |
| profile 文件 | TOML；CRLF/LF 不进哈希 | 同 | 同 | §7.3 已裁决 |
| `env-inherit:` | 从父进程环境取 | 同 | 同 | 零差异 |
| 平台分支表 | 显式 `windows` 键或 `"unavailable"` | `macos` | `linux` | schema 一致，值不同 |

---

## 4. 两份研究报告分歧的显式裁决

### 4.1 实质分歧：`--retry` 是否可被 profile 覆盖（评审 D-1 维持）

| 立场 | 出处 | 论据 |
|---|---|---|
| **`--retry` = `profile_overridable: true`（受幂等约束）** | 15 报告 §4.2 | 「本项目所有 HTTP 命令默认重试 2 次」是合理的 profile 用法；`E_RETRY_NON_IDEMPOTENT` 是语言层不变量，profile 不能绕过 |
| **`--retry` = `false`** | 16 报告 §6 | `retry` 改变**执行语义**，应与 `--at`/`--seed` 同列 |

**【裁决】`--retry`/`--retry-on` = `true`，受幂等约束；`--background`/`--retry-backoff`/`--kill-after` = `false`。**

理由：
1. `background` 改变**返回时机**，调用方必须知道才能写对后续逻辑；`retry` 只改变**失败路径的长度**，成功路径的返回值逐字节相同。
2. I2 不受影响：`--retry` 值进 `--explain.effective.defaults`，可作为 flag 重传。
3. 安全性由幂等约束保证，不靠锁：`E_RETRY_NON_IDEMPOTENT` 对 profile 默认值与 T3 flag 同样生效。
4. 可见性：`--explain.overrides[]` **无条件列出** `retry`/`retry_on` 的来源；envelope `profile_applied.defaults` 显示 `get.retry`。
5. `--retry-backoff` 改变墙钟时序（退避总时长），与 `--at`/`--seed` 同类，固定 `false`（评审 M10）[v2]。

### 4.2 其它「一方未言明」之处的补齐

| # | 事项 | 15 报告 | 16 报告 | 本文裁决 |
|---|---|---|---|---|
| 1 | `--retry-on` 是否算 §10.1「所有 `repeatable` 参数固定 false」 | 指出歧义 | 未言明 | **repeatable = 可多次出现的 flag**；列表型不属此列（评审 D-2 维持） |
| 2 | 预算 flag 进 `[defaults]` 的实际生效对象 | 示例用 `curl` | 未言明 | 只对内建命令；内建命令的预算语义见 §1.4.8 [v2 · M2] |
| 3 | `--kill-after` 的 `profile_overridable` | 未列 | 未言明 | `false`（评审 D-3 维持） |
| 4 | `Timeout` 的退出码 | 1 | 未言明 | 1（评审 Q1 裁定）；`terminated_by_cancel: false` [v2 · M1] |
| 5 | `env-inherit:` 值是否进哈希 | 不涉及 | 建议不进 | 不进（评审 D-5 维持） |
| 6 | `job kill` vs `job cancel` 命名 | `job kill` | 不涉及 | **`job cancel`**（与 C-P3 Cancellation 对齐）；`job kill` 作 `--compat` 翻译目标 [v2 · n4] |

---

## 5. 对上游文档的增补建议（供 v4 / PROFILE-SPEC v3 整合）[v2 修订 · M1/M5/n5]

| 上游 | 位置 | 增补 / 修订 |
|---|---|---|
| FINAL-REPORT-v3 → v4 | C-P3 | `ExitStatus` 增 `termination: exit\|budget\|cancel\|signal`、`terminated_by_cancel`（派生）、`cancel_reason` 五值、`tree_kill`、`graceful`、`mem_enforcement`（`kernel\|rlimit\|monitor`，v2） |
| v4 | C-P8 | **修订**（非增补一句）：130 仅 `UserCancel`/`ParentCancel`；预算越界属 1；登记为对 v3 的修订 |
| v4 | C-A6 / §3.5 | `--background` 跨调用存活依赖**会话服务进程**（§5.2-7 特化）；含 background Job 的调用 `--replay` 拒绝 |
| v4 | §5.1 第 19 条 | 合并 A1–A5 |
| v4 | §8.3 | 「资源预算的平台差异只以能力字段暴露；用户可见概念不出现 POSIX 信号名」 |
| v4 | §5.2 | 新增候选：`with-timeout`/`with-budget`/`with-retry` 作用域糖（v3 候选，M8） |
| PROFILE-SPEC-v2 → v3 | §4.1 | **维持原文**；只加「`secret://`/`env-inherit:` 为外部世界引用，不是变量引用」 |
| PROFILE-SPEC-v2 → v3 | §6 | 作用域表**不增** `[check]` 段（M5） |
| PROFILE-SPEC-v2 → v3 | §10.1 | 定义 `repeatable`；列预算 flag 的 `profile_overridable`（含 `--retry-backoff` = false） |
| PROFILE-SPEC-v2 → v3 | §13.2 | `env-inherit:` 值不进哈希；`env_diff.set`/trace 中按凭证名脱敏 |
| PROFILE-SPEC-v2 → v3 | §17 | 开放问题 5 由 v3 自裁；本文不裁 |
| R5 §3.2（03 报告或 FINAL-REPORT 对应节） | — | 加脚注：「Niubash 宿主下 `timeout` 树杀观测受引擎 Job 影响，不能推广到 Git Bash/Linux」（评审 Q7） |

---

## 6. 遗留的待补证项

| # | 问题 | 位置 | 状态 |
|---|---|---|---|
| Q2 | macOS `RLIMIT_AS` 对 `mmap` 是否无效 | §1.4.3 | **待补证**（评审方为 Windows 环境）；无论结果，`rlimit` 不标 `kernel`，macOS 走 `monitor` 须 opt-in |
| Q3 | Linux cgroup v2 在容器内的可用性；subreaper 与会话服务进程配对 | §1.3(c) / §1.4.6 | v2 实现期评估 |
| — | harness 外部只看退出码时 `Timeout`=1 与 exit 1 不可区分 | §1.4.0 | 已由 A2 验收「非 TTY stderr 结构化」覆盖；不再开放 |

---

## 7. 一页总结

**专题 A**：资源预算**内建**为同一前缀族的命令级 flag + 一个 Job 对象 + `job` 命令族。预算量纲用一等类型字面量（熵 = 1），默认值都是「不限」，越界都走 Cancellation → 杀整棵树 → 结构化错误值（`fix[]` + `data`），退出码不新增。`--timeout` 是 C-P3 Cancellation 的第一个消费者，反向要求 `ExitStatus` 的 `termination` / `terminated_by_cancel` / `cancel_reason` / `tree_kill` / `graceful` / `mem_enforcement` 六个诚实字段。**半截输出**：Result 不含半截数据（有界 tee 到 `data`），已流入下游的字节按 C-D6/C-S5 中途失败处置，与任何外部命令中途崩溃同构。**重试**：`--retry-on` 是替代式判定（非交集），白名单用错误 tag 不用退出码，与 C-A5 幂等硬耦合（`idempotent: false` 禁止；`unknown` 需 `--assume-idempotent`/`extern`/`--dry-run`；耗尽抛原始错误）。**后台**：无 session 时脚本退出即 `ParentCancel`；跨调用存活**依赖会话服务进程**持有 Job 句柄（v3 §5.2-7 特化），lash 调用进程不得直接持有跨调用 Job 句柄。墙钟是预算的边界条件：预算值进 replay 四元组，墙钟结果只重放 `Err` 值。MVP = Job + `--timeout` + `--kill-after` + `--retry` + check 规则；v2 = `--stall-timeout` / `--mem` / `--background`。

**专题 B**：lash **不需要一门配置语言**。五个「TOML 写不出」场景中三个本就不该由配置层做，两个已由 v2 用「数据内的显式字段」解决。「配置即代码」的四种 shell 实践全部是代码、全部需要「别加载」开关、Nushell/Elvish 非交互默认不加载——这是 I1 的一手依据。四方案中 B/C 否决，**采纳 D 窄版 = TOML 基座 + 两类外部世界引用（`secret://` MVP、`env-inherit:` v2，值不进哈希）**。v1 新增的 `profile:` 配置内部引用在 v2 **撤销**（它是变量引用，与 §4.1 冲突；收益被 `extends` + 接受重复 + 多 profile 叠加覆盖），降为 v3 候选。永不开表达式、插值、`if`、算术、函数。

**分歧裁决**：`--retry` 可被 profile 覆盖（受幂等约束），`--background`/`--retry-backoff`/`--kill-after` 不可；`--retry-on` 是列表型不算 repeatable；`env-inherit:` 值不进哈希；`job cancel`（非 `job kill`）。

---

## 8. 评审意见逐条处置表（17-资源与配置设计评审.md，29 条）

### 8.1 Blocker（3/3 处置）

| # | 意见 | 处置 | 理由与落地 |
|---|---|---|---|
| **B1** | `--background`「挂 session 即存活」在每次新进程 + `KILL_ON_JOB_CLOSE` 下不可实现；前置应为会话服务进程 | **接受** | 评审正确：v1 把「状态可导出」（session 快照）误当成「进程可托管」。落地：§1.4.6 重写（句柄持有者表；`id` 为唯一键，去 `pid`）；A8 前置改为会话服务进程；「不做」表加「lash 调用进程直接持有跨调用 Job 句柄」；无 session 路径维持 |
| **B2** | 「半截 stdout 不进管道」与 C-D6 流式管道矛盾 | **接受** | 评审正确：这是流式语义下所有中途失败共有的问题，不是超时独有的保证。落地：§1.4.1 改为两段（Result 不含半截 + 已流入下游按 C-S5 处置）；明确 `--timeout` 不改变流式性；A2 验收改为「流式模式下下游收到 Err 且 Result 不含半截数据」 |
| **B3** | `--retry-on` 交集式使 `--retry-on timeout` 永远为空；MVP 外部命令重试路径失效 | **接受** | 评审正确：交集式与同节的逃生口自相矛盾。落地：§1.4.5 改为替代式判定；删「∩」；加 `E_RETRY_ON_UNKNOWN_TAG`；示例与 A3 验收改为 `get`/`http`；明示 MVP 外部命令只在 `--assume-idempotent` 下可重试且仅 `timeout` 可重试 |

### 8.2 Major（10 条：接受 9 / 部分接受 1）

| # | 意见 | 处置 | 理由与落地 |
|---|---|---|---|
| **M1** | `terminated_by_cancel` 取值未定义；C-P8 应标「修订」 | **接受** | 落地：§1.3(b) 增 `termination: exit\|budget\|cancel\|signal` 四态，`terminated_by_cancel == (termination == "cancel")`；预算越界为 `budget`、标志 false、退出码 1——`cancel()` 是机制，标志是用户意图语义。§5 对 C-P8 标「修订」。A2 加「非 TTY stderr 结构化 Err」 |
| **M2** | 预算语义只对外部命令定义，`[defaults]` 只对内建生效 ⇒ A5 空验收 | **接受** | 落地：新增 §1.4.8「内建命令上的预算 flag」；总表增「适用命令族」列（`--mem` 内建 ⇒ `E_FLAG_NOT_APPLICABLE`）；A5 验收改 `[defaults.get]`/`[defaults.http]`；明示两个实现族是实现层事实，用户可见面一致 |
| **M3** | `mem_enforcement: none` 静默执行；`RLIMIT_AS` 不产生终止不应标 kernel；cgroup OOM 归因未定义 | **部分接受** | 接受：删 `none`（无机制 ⇒ `E_MEM_UNSUPPORTED` 启动前拒绝）；增 `rlimit` 一级；cgroup 路径用 `memory.events.oom_kill` 差分归因，差分为 0 ⇒ `termination: "signal"`；`peak` 来源 `memory.peak`。**不采纳** `--mem-monitor` 新 flag：改为 `--mem-enforcement <level>` 声明接受的最低等级（默认 `kernel\|rlimit`），monitor 须显式 opt-in——flag 数不增，且 argv 中可见 agent 接受了什么等级。落地 §1.4.3 |
| **M4** | `job wait --timeout` 错误对象未定义；复用 `Timeout` 会误导 agent | **接受** | 落地：§1.4.6 定义 `Err{tag: "WaitTimeout", code: "E_JOB_WAIT_TIMEOUT", data: {job_id, state: "running", elapsed_ms}}`，不取消 Job；「不做」表加一行 |
| **M5** | 「profile 把 `W_NO_TIMEOUT` 升 error」无 schema 支撑 | **接受** | 评审正确：v2 §6 作用域表没有 `[check]` 段。落地：§1.4.1 升级机制改为 `--strict` / `--warn W_NO_TIMEOUT=error`（进 argv，可重放）；profile 化列为 PROFILE-SPEC v3 候选，不进 MVP；§5 增「作用域表不增 `[check]` 段」 |
| **M6** | `profile:` 是变量引用，与 §4.1 冲突，收益被 `extends` + 接受重复覆盖，建议砍掉 | **接受** | 评审正确：配置内部引用与「接受重复」方向相反，且 v1 把 §4.1 标「维持」实为修订。落地：§2.4/2.5/2.8/2.9 删除 `profile:`，D 窄版收缩为两类外部世界引用；`profile:` 降 v3 候选并写明进入条件；§2.4 增「多 profile 叠加」对照行；§2.8 §4.1 行改回「维持原文」 |
| **M7** | 若保留 `profile:`，三项语义未定义 | **接受（随 M6 失效）** | `profile:` 已移除，三项定义成为 v3 候选的进入条件之一（§2.9 B4） |
| **M8** | 被忽略的替代方案 `with-timeout` 作用域糖 | **部分接受** | 接受：需求真实（脚本内对外部命令设默认目前无表达），列入 §1.2 替代方案表 E'。**不采纳** v2 候选分期：它与 `[defaults]`、T3 flag 形成第三种默认值注入点，在 `[defaults]` 尚无实测前加层会让 I3 来源追溯多一分支；降为 v3 候选，§5 登记 |
| **M9** | `--budget` 默认随 `--format` 使 T1 非常量；`partial_output` 可撑爆 envelope | **接受** | 落地：§1.4.4 `describe` 显示双默认、`--explain` 记录生效值；`partial_output` 上限 `min(--budget, 4KiB)`；错误 envelope 不受 `--budget` 截断 |
| **M10** | 幂等 `unknown` 错误码未命名；`--retry-backoff` 漏出总表且应 false | **接受** | 落地：`E_RETRY_IDEMPOTENCY_UNKNOWN`（fix 三选项与 C-A5 对齐，含 `--dry-run`）；`--retry-backoff` 进总表、`false`；退避 = `f(--seed, attempt)` 写明 |

### 8.3 Minor（11 条：接受 8 / 部分接受 3）

| # | 意见 | 处置 | 理由与落地 |
|---|---|---|---|
| **m1** | Windows 无控制台时协作阶段为空；应增 `graceful` 字段 | **接受** | 落地：`ExitStatus.graceful: signal\|console_event\|none`；§1.4.1 写明无控制台回退与 `--kill-after 0s` 语义；§3 表更新 |
| **m2** | `StallTimeout` 的 fix 会误导「有进展但无 stdout」的命令 | **接受** | 落地：§1.4.2 明示 progress = 管道字节的边界；`data` 带 `bytes_last_interval`/`cpu_ms_delta`；`Timeout` 的 fix 推荐语改为「有输出后停住」 |
| **m3** | 重放粒度两种并存 | **接受** | 落地：§1.5 明确「重放单元 = 一次调用的 Result（含 attempts 与 exit_code 序列）；尝试级数据只作 data 字段」 |
| **m4** | MVP A4 含 v2 flag 的规则；fix[] 引用 MVP 不存在的 flag | **接受** | 落地：A4 删 `W_STALL_GT_TIMEOUT`/`W_BG_NO_SESSION`（移至 A10）；`fix[]` 按「当前版本存在的 flag」条件渲染 |
| **m5** | Linux cgroup v2 可提供真保证；subreaper 只收孤儿 | **接受** | 落地：§1.3(c) `tree_kill` 按实际机制分级（cgroup ⇒ guaranteed；进程组 + subreaper ⇒ best_effort）；§3 表更新 |
| **m6** | `--background` 并行惯用法与重放状态未声明 | **接受** | 落地：§1.4.6 加并行示例；「含 ≥ 1 个 background Job 的脚本无论有无 session `--replay` 均拒绝」 |
| **m7** | `env-inherit:` 展开值进 `env_diff.set` 随 trace/审计落盘 | **接受** | 落地：§2.5 对照表与规则：trace/审计/快照默认显示句柄而非值；`env_diff.set` 按凭证类键名脱敏 |
| **m8** | 平台表需允许「本平台不可用」哨兵 | **接受** | 落地：§2.7 允许 `"unavailable"`；探测按 `required = false`；`--explain` 显示 `unavailable_on[]` |
| **m9** | `--kill-after` 命名泄漏 kill 文化，建议 `--grace` | **部分接受** | 接受问题（`kill` 对 Windows 用户是外来文化）。**不改名**：(a) `--grace` 语义模糊（grace period 的 grace？与 `graceful` 字段同名易混）；(b) `--kill-after` 是 GNU `timeout -k` 的名字，agent 语料中已有，改名增加 few-shot 成本；(c) 评审自己也将其归为 Nit/Minor 之间。落地：不做表措辞改为「不出现 POSIX 信号名」；`--grace` 记录为 v3 命名候选 |
| **m10** | extern tag 映射与 `--retry-on` 一致性检查 | **接受** | 落地：§1.4.5 `check` 规则「`--retry-on` 的 tag ∈ 该命令 tag 值集合，否则 `E_RETRY_ON_UNKNOWN_TAG`」；A9 |
| **m11** | 删 `W_PROFILE_DUPLICATE_LITERAL` | **接受** | 落地：§2.6/2.9 删除；若做放 `--pedantic` |

### 8.4 Nit（5/5 处置）

| # | 意见 | 处置 | 落地 |
|---|---|---|---|
| **n1** | 「六个同形 `--<resource> <amount>`」措辞不准 | **接受** | §0.3/§1.4.7 改为「同一前缀族；预算量纲用一等类型字面量」；总表加量纲列 |
| **n2** | `--retry-on transient_network,rate_limited` 与默认集合重复 | **接受** | §1.4.5 示例只保留改变默认集合的用法（`--retry-on timeout` / `--retry-on rate_limited`） |
| **n3** | 「0 别名 / 33 别名」未给出处 | **接受** | §2.3 补 [03-Niubash-兼容路线.md](03-Niubash-兼容路线.md) §2 |
| **n4** | `job kill` → `job cancel` 改名未登记 | **接受** | §4.2 第 6 行登记；`job kill` 作 `--compat` 翻译目标 |
| **n5** | 对 v2 开放问题 5「倾向 URI」应标「不裁」 | **接受** | §2.8 末行改为「本文不裁，仅记录倾向」 |

### 8.5 对评审 7 项裁定的确认

评审 §8 对本文 v1 §6 七项的裁定（Q1=1、Q2 待补证、Q3 v2 评估、Q4 进 v2 extern、Q5 三键齐全、Q6 维持、Q7 加脚注）**全部接受**，已分别落入 §1.4.0 / §1.4.3 / §1.3(c) / §1.4.5+A9 / §2.7 / §2.8 / §5。
