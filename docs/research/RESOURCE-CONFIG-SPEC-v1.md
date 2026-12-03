# RESOURCE-CONFIG-SPEC · 资源预算与作业控制 + 配置语言 规格草案（v1）

> 作者：rc-chief-synthesizer（首席语言设计师 / 研讨主持人）
> 日期：2026-12-02
> 阶段：起草（r3-draft）。本稿供独立评审（17-资源与配置设计评审.md）逐条挑战，评审处置后出 v2。
> 上游：[FINAL-REPORT-v3.md](FINAL-REPORT-v3.md)（C-A1/A2/A3/A5/A6、C-P3/P5/P8、C-S2/S4/S8/S10、C-D2/D7、C-F1、§3.5、L1/L2/L3）、[PROFILE-SPEC-v2.md](PROFILE-SPEC-v2.md)（I1/I2/I3、§4 TOML、§7.3 哈希、§9.5 句柄、§10 `profile_overridable`、§11 可重放、§12 规则表、§13 分期、§15 退出码）
> 研究输入：[15-资源预算研究.md](15-资源预算研究.md)（专题 A）、[16-配置语言研究.md](16-配置语言研究.md)（专题 B）
>
> **标注约定**：【裁决】= 本稿的正式立场，评审可挑战但须列代价；【继承】= 直接沿用既有裁决，本稿不重开；【事实】= 一手核实（来源见两份研究报告）；【推断】= 设计推理；【待评审】= 本稿自认证据不足或存在歧义、提请评审裁定的项。
> **硬约束**：Windows / macOS / Linux 语义一致。本稿所有「平台差异」只允许出现在**实现层**，并以 C-P5 的方式（显式能力字段）暴露，不得静默模拟。
> **自包含声明**：本稿不要求读者先读两份研究报告；凡引用研究报告中的实测证据，均在正文中复述结论。

---

## 0. 结论速览

**专题 A（资源预算与作业控制）**：【裁决】**内建**，形态 = **六个同形命令级 flag + 一个 Job 对象 + 一个 `job` 命令族**。
`--timeout <duration>` / `--stall-timeout <duration>` / `--mem <filesize>` / `--limit N` / `--budget <filesize>`（后两者已有裁决）/ `--retry N [--retry-on <tags>]` / `--background`，外加 `--kill-after <duration>`（协作宽限）。所有预算越界走 **Cancellation → 杀整棵进程树 → 结构化错误值**（L2/L3），**退出码不新增**（通用失败 1，拒绝 GNU 的 124/137）。墙钟是「预算的边界条件」而非「状态的输入」：预算值进可重放四元组，墙钟结果只重放 `Err` 值。MVP = Job 对象 + `--timeout` + `--kill-after` + `--retry`（幂等约束）+ `check` 规则；v2 = `--stall-timeout` / `--mem` / `--background` + `job wait`。

**专题 B（配置语言）**：【裁决】**不设计配置语言**。四方案（A 纯 TOML / B 独立 DSL / C lash 子集 / D TOML + 受限引用）中 **B、C 否决，选 D（窄版）**：TOML 基座不变，引用只以**整值 URI** 形式存在（`secret://` MVP 已有；`env-inherit:` v2 已列；`profile:` 为本稿新增的 **v2 候选**，且只允许引用直接 `extends` 祖先）。**永不开**表达式层、字符串插值、`if`、算术、函数。D 可随时退回 A 而不损失 I1/I2/I3。

**两份研究报告的分歧**只有一处实质冲突（`--retry` 是否可被 profile 覆盖），本稿在 §4 显式裁决；另有四处为「一方未言明、本稿补齐」。处置统计：采纳 15 报告全部裁决；采纳 16 报告推荐方案；**驳回 16 报告对 `--retry` 的 `profile_overridable: false` 建议**（理由见 §4.1）。

---

## 1. 专题 A：资源预算与作业控制

### 1.1 问题陈述

agent 调用外部命令时面临四类失控，现有工具在 Windows 上全部失效或静默出错：

| 失控 | 现有工具 | 【事实】缺陷（15 报告实测） |
|---|---|---|
| 命令挂死 / 跑太久 | GNU `timeout` | Windows 原生 `timeout.exe` 是**睡眠计时器**不是包装器；PATH 上的 `timeout` 是 Niubash 打包的 WinuxCmd。超时时 `rc=124`、**stderr 为空**、半截 stdout 原样流入下游（L2 违反）。不保证杀整棵树（`killpg` 可被 `setsid` 逃逸）。 |
| 临时性错误 | 手写重试循环 | 12 行 Bash、4 个出错点；默认重试**所有**错误（含 401/404），违反 C-A5「非幂等 + 自动重试 = 重复扣款」。 |
| 内存泄漏 | `ulimit` | Windows 无 `ulimit`；Linux `RLIMIT_RSS` 自 2.4.30 后**无效**；三端语义不一。 |
| 后台任务 | `nohup … &` + 轮询 | Windows 无 `nohup`；PID 写文件 + `sleep; ps` 轮询消耗 agent 工具调用次数。 |

### 1.2 定位裁决：内建为命令级一等参数

**【裁决】** 内建。理由三条（每条对应一个既有原则）：
1. **上下文要么写进代码，要么被拒绝**（PHILOSOPHY）：超时若在 harness 层，同一脚本换 agent 行为不同，且不可重放。
2. **L2 静默错误零容忍**：外部 `timeout` 的「半截输出 + 124 + 空 stderr」是教科书级静默错误；只有语言层才能把越界变成错误值。
3. **三平台一致**：Windows 没有 `timeout`/`ulimit`/`nohup` 的同义物；只有 lash 自己的 PAL 能给出同一语义。

**被否决的替代方案**（显式列出）：

| 方案 | 致命缺陷 | 结论 |
|---|---|---|
| A' 提供 `timeout` 内置**命令**（包装）而非 flag | 包装层与 `--retry`/`--mem` 不可组合（三层嵌套）；包装参数无法归一到 replay 四元组 | 拒绝；仅作 `--compat` 的 Bash 互操作翻译目标 |
| B' harness 层做超时 | 不在脚本里 ⇒ 不可重放、不可循环内组合、REPL 无此层（人与 agent 语义不同） | 拒绝为主机制；harness 可做**外层兜底**，但文档明示「兜底 ≠ 契约」 |
| C' 不做 | Windows 用户无同义命令；重试/后台全手写 | 拒绝 |
| D' 只暴露 `ulimit` 式命令 | Windows 无；三端语义不一 | 拒绝；但 rlimit/cgroup/Job Object 是 §1.4 的**实现层** |

### 1.3 Job 对象：每次外部命令调用 = 一个 Job

**【裁决】** 这是 C-P3 Cancellation 的**第一个真实消费者**。v3 定义了 `job.cancel()` 的抽象但没有调用者；本节反向补齐抽象所需的三件事：

**(a) Job 的粒度与所有权。** 每次外部命令调用 = 一个 Job（不是每个脚本一个）。Job 生命周期 = 该次调用；`--background` 只是把生命周期延长到脚本之外（见 §1.4.6）。

**(b) `cancel_reason` 枚举**（v3 只给了 `terminated_by_cancel: bool`，不够 agent 分支）：

| reason | 触发者 | 协作宽限 |
|---|---|---|
| `Timeout` | `--timeout` 到期 | 有（`--kill-after`） |
| `StallTimeout` | `--stall-timeout` 到期 | 有 |
| `MemoryLimit` | `--mem` 越界 | **无**（内存超限通常已无法优雅退出） |
| `UserCancel` | 用户 Ctrl-C / `job cancel` | 有 |
| `ParentCancel` | 父脚本退出而 Job 仍存活（仅 `--background` 无 session 时） | 有 |

`ExitStatus` 字段：`code`、`terminated_by_cancel: bool`、`cancel_reason: … | null`、`tree_kill: "guaranteed" | "best_effort"`、`mem_enforcement: "kernel" | "monitor" | "none"`（v2，随 `--mem`）。

**(c) 树杀的平台实现与诚实标注。**

| 平台 | 机制 | 保证等级 |
|---|---|---|
| Windows | Win32 Job Object：`KILL_ON_JOB_CLOSE`，**不设** `BREAKAWAY_OK` ⇒ 子进程无法用 `CREATE_BREAKAWAY_FROM_JOB` 逃逸；`TerminateJobObject` 一次终止全部 | **【事实】内核保证** `guaranteed` |
| Linux | 进程组 `killpg`；若可用则叠加 cgroup v2（与 `--mem` 共用）；子进程仍可能 `setsid()` 逃逸 | `best_effort` |
| macOS | 进程组 `killpg` | `best_effort` |

**【裁决】** `tree_kill` 字段是 C-P5「平台差异不静默模拟」的直接应用：Windows 更强是事实，lash 不把 POSIX 伪装成 Windows，也不把 Windows 降级到 POSIX。**禁止** Windows 上设 `BREAKAWAY_OK`。

> 【待评审】Linux 上是否用 `PR_SET_CHILD_SUBREAPER` 收养孤儿后再杀，可把 `best_effort` 提升为接近 `guaranteed`；本稿未实测，列为 v2 实现期评估项，不影响 MVP 语义。

### 1.4 六个预算维度逐条规格

#### 1.4.0 总表

| 维度 | flag | 量纲 | 默认 | 越界 → 错误 tag | `profile_overridable` | 分期 |
|---|---|---|---|---|---|---|
| 时间 | `--timeout <duration>` | `duration`（C-D2 一等类型） | `0s` = 无限 | `Timeout` | **true** | **MVP** |
| 无进展 | `--stall-timeout <duration>` | `duration` | `0s` = 关闭 | `StallTimeout` | true | v2 |
| 内存 | `--mem <filesize>` | `filesize`（C-D2） | `0b` = 不限 | `OutOfMemory` | true | v2 |
| 输出量 | `--limit N` / `--budget <filesize>` | `int` / `filesize` | 命令签名默认（见 1.4.4） | 截断**不是错误**：`truncated: true` + `hint` | true（已有示例） | MVP【继承 C-A3】 |
| 重试 | `--retry N` + `--retry-on <tags>` | `int` + `list<tag>` | `0` = 不重试 | 耗尽后抛**最后一次原始错误** + `attempts` | **true，受幂等约束**（§4.1 裁决） | **MVP** |
| 后台 | `--background` | bool 开关 | 前台 | — | **false**（两报告一致） | v2 |
| 宽限 | `--kill-after <duration>` | `duration` | `2s` | — | false（与 `--background` 同类：调用形态） | **MVP** |

**退出码【继承 C-P8 + PROFILE-SPEC-v2 §15】**：`0` 成功 / `1` 通用失败（含**全部预算越界**）/ `2` 用法错误 / `3` 策略拒绝 / `126`/`127` 找不到或不可执行 / `130` 取消（**仅 `UserCancel`/`ParentCancel`**）。
**【裁决】不引入 124/137。** 退出码是 8 位互操作边界（C-S4），agent 读 `Err.data` 不读退出码。

> 【待评审】`Timeout` 是「预算越界」还是「取消」？本稿裁为**越界 → 退出码 1**，而非 130。理由：130 在 C-P8 的语义是「被外部取消」，agent 据 130 决定「是否重试」时，超时应与普通失败同类处理。若评审认为 `Timeout` 应归 130，须同时说明 `--retry-on timeout` 与退出码的交互。

#### 1.4.1 时间：`--timeout <duration>`

**语法**
```
curl https://api.example.com --timeout 30s
node build.js --timeout 2m --kill-after 5s
```
`duration` 是 C-D2 一等类型字面量（`30s` / `2m` / `1h30m`），**不接受裸整数**（消灭「30 是秒还是毫秒」歧义，C-S8 熵 = 1）。

**语义。** 从**命令进程启动**起算的墙钟上限；到期 `job.cancel(reason=Timeout)`：协作式（POSIX `SIGTERM` / Windows `CTRL_BREAK_EVENT`，需子进程在独立 console group）→ 等待 `--kill-after`（默认 `2s`）→ 强制（`SIGKILL` / `TerminateJobObject`）。

**默认值 `0s` = 无限【裁决】。** 不设有限默认值：lash 大量短命令（C-P7 的「快」精神），有限默认会在交互模式下莫名杀掉 `npm install`，违反「人类体验不得牺牲」。代价由 `check` 补偿：**`W_NO_TIMEOUT`**（外部命令 + 无 `--timeout` + 无 `--background`），fix：「加 `--timeout 30s`」「或 `--background` 后 `job wait`」；`--strict` 升 error；agent 路径（非 TTY）可由 profile 把该 warning 升 error（与 C-S10 未消费表达式 warning 同机制）。

**错误对象**
```
Err {
  tag: "Timeout", code: "E_TIMEOUT",
  message: "command exceeded --timeout 30s",
  fix: [
    "--timeout 60s",
    "--background then `job wait <id>`",
    "if stuck on I/O: --stall-timeout 15s detects earlier"      # v2 起有效
  ],
  data: {
    timeout: "30s", elapsed_ms: 30120,
    partial_output: "…",                  # 已捕获的 stdout/stderr，受 --budget 约束
    truncated: true,                      # C-A3 三字段精神
    tree_kill: "guaranteed" | "best_effort",
    cancel: { by: "Timeout", graceful_ms: 2000, forced: true }
  }
}
```

**半截 stdout 不进管道【裁决】。** 它只是 `data.partial_output`。若流入下游，`from json` 会报「格式错误」——那是**症状**，agent 会去修 JSON 而不是修超时（L3 失败）。

**跨平台实现要点。**
- 计时：运行时单一定时器（tokio `timeout` 风格：超时返回 `Err(Elapsed)`，与 `Result[T,E]` 天然对齐），**不用** `setitimer`/`SIGALRM`（Windows 无）。
- 协作信号：POSIX `killpg(pgroup, TERM)`；Windows `GenerateConsoleCtrlEvent(CTRL_BREAK_EVENT, pgid)`。**Windows 上 Ctrl-Break 需要子进程在独立 console group**：lash 启动外部命令时以 `CREATE_NEW_PROCESS_GROUP` 创建。
- 强制：POSIX `killpg(pgroup, KILL)`；Windows `TerminateJobObject`。

#### 1.4.2 无进展：`--stall-timeout <duration>`（v2）

**语义。** 命令**连续 N 秒**没有 stdout/stderr 字节、也没有退出 ⇒ `cancel(reason=StallTimeout)`。与 `--timeout` 正交：后者是总时长上限，前者是「活着但不动」（网络 IO 挂死、等 stdin、死锁）。

**实现。** 六维中**唯一零平台差异**：读管道线程每收到字节即 `last_progress = now`；计时器每 250ms 检查。

**默认 `0s` = 关闭**（`git gc` 类命令合法地长时间无输出）。

**错误。** `tag: "StallTimeout"`、`code: "E_STALL_TIMEOUT"`，fix：「检查是否等待 stdin（`< /dev/null`）」「网络端点是否可达」「若命令本来就慢，只用 `--timeout`」。

**分期理由。** 需要 1.4.1 的 Job + Cancellation 基础设施稳定；MVP 内 `--timeout` 已覆盖挂死场景的多数（挂死终会超总时长）。

#### 1.4.3 内存：`--mem <filesize>`（v2）

**语义。** Job **整体**内存上限（非单进程）；越界 ⇒ `cancel(reason=MemoryLimit)`，**无协作宽限**，直接强杀。

**跨平台实现（三端差异最大的一维）。**

| 平台 | 首选 | 降级 | `mem_enforcement` |
|---|---|---|---|
| Windows | Job Object `JOB_OBJECT_LIMIT_JOB_MEMORY`（Job 内所有进程**总和**；与树杀同一 Job） | — | `kernel` |
| Linux | cgroup v2 `memory.max`（Job 级） | `RLIMIT_AS`（每进程；`RLIMIT_RSS` 现代 Linux 无效，**不用**） | `kernel` / `kernel`（`mem_limit_scope: "process"`） |
| macOS | 【待评审】`setrlimit(RLIMIT_AS)` 对 `mmap` 不可靠（15 报告未实测） | 运行时轮询 `proc_pid_rusage` + 超 RSS 即杀 | `monitor` |

**【裁决】** `ExitStatus.mem_enforcement` **必须诚实标注**；`monitor` 级不得静默当 `kernel` 级（C-P5）。`--explain` 的能力查询段暴露 `process.mem_limit_enforcement()` 供脚本分支。

**错误。** `tag: "OutOfMemory"`、`code: "E_MEM_LIMIT"`、`data: { limit: "512MiB", peak: "513MiB", scope: "job"|"process", enforcement: "kernel"|"monitor" }`，fix：「`--mem 1GiB`」「编译/打包类命令内存峰值本就高，建议 `--background`」。

#### 1.4.4 输出量：`--limit` / `--budget`【继承 C-A3，只补交互】

- 截断**不是错误**：返回值带 `total` / `truncated` / `hint`，退出码 0。
- **与 `--timeout` 的优先级【裁决】**：`Timeout`/`OutOfMemory` > `Budget`。超时是失败，截断是「成功 + 截断」。超时错误的 `partial_output` **本身受 `--budget` 约束**（错误值不能把上下文灌爆）。
- **`--budget` 默认随 `--format`【裁决】**：`human` 宽松（1MiB）、`json` 收紧（64KiB）；非 TTY 默认 machine ⇒ 收紧（C-D7）。

#### 1.4.5 重试：`--retry N` + `--retry-on <tags>`

**语法**
```
curl https://api.example.com/data --timeout 10s --retry 3 --retry-on transient_network,rate_limited
get users --retry 2                       # 内建命令：白名单默认 = 签名 retryable_tags
rm -rf build --retry 1                    # ✗ check: E_RETRY_NON_IDEMPOTENT
```

**语义。** 只对**可重试错误**重试，最多 N 次；指数退避 + 抖动（`base = 500ms`，`--retry-backoff <duration>` 可配）。**可重试 = 错误对象 `retryable: true` ∩ `--retry-on` 白名单**。

**可重试错误的默认分类（错误 tag 层面，跨平台归一 C-F1/§8.3-1）。**

| tag | 默认 `retryable` | 理由 |
|---|---|---|
| `Timeout` / `StallTimeout` | **否** | 重试超时命令大概率再超时；网络抖动场景可显式 `--retry-on timeout` |
| `TransientNetwork`（连接重置、DNS 临时失败、HTTP 429/502/503/504） | 是 | 抖动是常态 |
| `RateLimited` | 是 | 必须退避 |
| `NotFound` / `PermissionDenied` / `Usage` / `Canceled` | 否 | 重试只会更糟或违反用户意图 |
| 外部命令退出码 | **unknown → 否** | 外部命令退出码语义不可知（C-A5：`idempotent` 默认 `unknown`） |

**白名单语法用错误 tag 字符串，不用退出码数字【裁决】。** 退出码是外部互操作边界、跨程序不归一；tag 是 lash 归一后的语义。`--retry-on 22,56,28` **拒绝**（`check`：`E_RETRY_ON_EXIT_CODE`，fix：「用错误 tag：`transient_network`」）。

> 【待评审】外部命令（如 `curl`）退出码 22/56/28 如何映射到 `TransientNetwork`？本稿建议：`extern` 声明（v3 C-A5）可附 `retryable_exit_codes = [22, 56, 28] → "TransientNetwork"` 的映射，由 lash 归一；未声明的外部命令不映射。这是 v2 `extern` 的一部分，MVP 内外部命令只能 `--retry-on timeout` 或声明后重试。

**与 C-A5 幂等性的耦合（本维最重要的对齐点）。**
- `idempotent: false` 的命令 + `--retry > 0` ⇒ `check` 报 **`E_RETRY_NON_IDEMPOTENT`**，fix：「去掉 `--retry`」「或 `--assume-idempotent`（记审计）」。
- 外部命令 `idempotent` 默认 `unknown` ⇒ `--retry` 需 `--assume-idempotent` 或 `extern` 声明。
- **`--assume-idempotent` 固定 `profile_overridable: false`**【继承 PROFILE-SPEC-v2 §10.1】：profile 不能替 agent 做出「我保证幂等」的断言。

**重试耗尽【裁决】。** 抛**最后一次原始错误**（保留原 tag/code/fix），`data` 追加 `attempts: 4, backoff_total_ms: 6500`，`fix` 追加「已重试 3 次仍失败：检查端点状态」。**不**包装成 `RetryExhausted`——下游 `match` 应匹配原始原因，包装会让 agent 多学一个 tag 且丢失原 fix。

**每次尝试独立 Job【裁决】。** `--timeout` / `--mem` 对每次尝试独立生效；总时长上界 = `retry × (timeout + backoff)`，`--explain` 给出 `worst_case_duration`。

#### 1.4.6 后台：`--background` + `job` 命令族（v2）

**语义。** 命令启动后立即返回 **Job 句柄**（结构化值 `{id, pid, started_at, output_path}`），脚本继续；`job wait <id> [--timeout <duration>]` 阻塞并返回该命令的 Result（含 stdout）；`job list` / `job cancel <id>` / `job logs <id>`。

**Job 属于会话【裁决】。** `--background` 的 Job 是**状态**，必须挂在 `--session <id>` 上。无 session 的脚本里用 `--background`：脚本退出时 Job 被 `cancel(reason=ParentCancel)`（**不留孤儿**，这是与 `nohup` 的本质区别），并 warning `W_BG_NO_SESSION`，fix：「`--session <id>` 让 Job 存活」。这保住了「无 session 可重放」（I2）：Job 本身不进 replay 四元组。带 Job 的调用与带 session 的调用一样，在 v2 快照落地前 `--replay` 报 `E_REPLAY_SESSION_UNSUPPORTED`（复用已有错误码）。

**`job wait --timeout` 与命令级 `--timeout` 同名【裁决】。** 接受同名（语义同类：都是「等待的上限」），但两者独立：`--background --timeout X` 是**命令**的运行上限（后台也会超时被杀）；`job wait --timeout Y` 是**等待**的上限（等待超时 ≠ 命令超时，命令继续跑）。`check` 对两者同时出现给 hint。

**`--background` 固定 `profile_overridable: false`**（与 `--format` 同类：改变调用形态/返回时机，不是「资源量」）。两份研究报告在此一致。

**与 Nushell 的差异【事实】。** Nushell `job spawn` 返回整数 id、闭包返回值被丢弃；lash 返回可等待的句柄且 `job wait` 返回完整 Result——对 agent 更友好。

#### 1.4.7 语法熵检验（C-S8）

全部 `--<resource> <amount>` 同形；量纲用一等类型字面量，无单位歧义。两两组合：

| 组合 | 关系 |
|---|---|
| `--timeout` × `--stall-timeout` | 正交，先触发者赢；`check`：`--stall-timeout > --timeout` 给 `W_STALL_GT_TIMEOUT` |
| `--timeout` × `--retry` | 正交，每次尝试独立 timeout；`--explain.worst_case_duration` |
| `--mem` × `--retry` | 正交，每次尝试独立 Job |
| `--background` × `--timeout` | 有交互（§1.4.6），已文档化 + hint |
| `--retry` × `idempotent` | **非正交，有约束**（有意：语言层不变量优先于正交性） |
| `--limit/--budget` × 全部 | 正交，截断不改变其它维度结果 |

**熵 = 1**：同一预算语义只有一种写法；两处约束均由 `check` 静态捕获。

### 1.5 与 Cancellation / 可重放 / profile 的交互汇总

**Cancellation**：见 §1.3。本专题不新增取消机制，只补 `cancel_reason` 与 `tree_kill`/`mem_enforcement` 两个诚实字段。

**可重放【裁决】。** 墙钟是「预算的边界条件」而非「状态的输入」：
1. `--timeout 30s` 是 argv ⇒ 自然进四元组 `(argv, cwd, env_diff, profile_hash)` ⇒ replay 时预算值逐字节相同。
2. 墙钟**结果**不可重放也不该重放（冷/热缓存机器结论不同）。`--replay` 遇到原日志记 `timed_out: true` 时，**整体重放原 `Err(Timeout)` 值**并标 `replay_of: "timeout"`——下游的重试/分支逻辑仍可测。
3. `--retry` 的退避 `sleep` 是墙钟；但**尝试次数**与**白名单判定**是确定性的：replay 记录每次尝试的 `exit_code` 序列。
4. 与 `--at`/`--seed`（C-A2）同一精神：时间可以注入，墙钟结果不可注入。

**profile defaults**：见 §4.1（含两报告分歧的裁决）。

### 1.6 专题 A 的 MVP / v2 / 不做

**MVP**（与 v3 §5.1 第 19 条「Cancellation 取代裸信号」合并实现）

| # | 项 | 验收要点 |
|---|---|---|
| A1 | Job 对象（内部）：每次外部命令 = 一个 Job；Windows Job Object（`KILL_ON_JOB_CLOSE`，不设 `BREAKAWAY_OK`）；POSIX 进程组 + 尽力树杀；`ExitStatus` 带 `terminated_by_cancel` / `cancel_reason` / `tree_kill` | 三端：`node mid.js`（派生 detached 孙进程）被 `--timeout` 杀后孙进程不存活；Windows `tree_kill == "guaranteed"`，POSIX 为 `"best_effort"` |
| A2 | `--timeout <duration>` + `--kill-after`（默认 2s）：`Err(Timeout)` 带 `fix[]` + `data.{elapsed_ms, partial_output, truncated, tree_kill}`；半截输出不进管道 | GNU timeout 的「rc=124 + 空 stderr + 半截 stdout」三反例全部变正例 |
| A3 | `--retry N` + `--retry-on <tags>`：错误 tag 白名单；拒绝退出码白名单；幂等约束 `E_RETRY_NON_IDEMPOTENT`；耗尽抛原始错误 + `attempts` | `curl --retry 3` 对 404 不重试；`RateLimited` 退避重试；`rm --retry 1` 在 `check` 被拒；`--retry-on 22` 被拒 |
| A4 | `check` 规则：`W_NO_TIMEOUT`、`W_STALL_GT_TIMEOUT`（v2 前只对 `--stall-timeout` 存在时有意义，规则先落地）、`W_BG_NO_SESSION`（同）、`E_RETRY_NON_IDEMPOTENT`、`E_RETRY_ON_EXIT_CODE` | 零副作用；`--strict` 行为明确 |
| A5 | profile 交互：`--timeout/--retry/--retry-on/--limit/--budget` 进 `profile_overridable: true`；`--background/--assume-idempotent/--kill-after` 固定 false | `[defaults.curl] timeout = "10s"` 生效且 `--explain.overrides[]` 可见 |

> 注：`[defaults.<cmd>]` 只引用**主语言内置命令**签名（PROFILE-SPEC-v2 §6），因此 `[defaults.curl]` 在 MVP **不生效**（外部程序默认参数不做，PROF-16）。A5 的实际可验收对象是内建命令（如 `get`/`http`）。本稿把 `curl` 作为示例是为了语义可读，实现期以 `describe <cmd>` 中 `profile_overridable: true` 的命令为准。

**v2**

| # | 项 | 前置 |
|---|---|---|
| A6 | `--stall-timeout`（零平台差异） | A1 稳定 |
| A7 | `--mem`：Windows `JOB_MEMORY` / Linux cgroup v2 → `RLIMIT_AS` / macOS 监控型；`mem_enforcement` 诚实标注 | **评审补证 macOS**（15 报告 Q2） |
| A8 | `--background` + `job wait/list/cancel/logs`；绑定 `--session`；无 session 时 `ParentCancel` | session 快照（v3 §5.2-5） |
| A9 | `extern` 声明附 `retryable_exit_codes` 映射 | v3 C-A5 `extern` |

**明确不做**

| 不做 | 理由 |
|---|---|
| 把 124/137 当 lash 退出码 | 退出码是外部边界不是信息载体（C-S4） |
| 默认 `--timeout` 有限值 | 违反「人类交互不得牺牲」；长命令被莫名杀掉 |
| 「超时后把半截 stdout 当成功」或任何「部分成功」状态 | 违反 L2；症状掩盖原因 |
| `retryable` 基于退出码数字白名单 | 退出码跨程序不归一；用 tag（C-F1） |
| 对 `idempotent: false` 的命令静默重试 | 违反 C-A5 |
| `--background` 脱离 session 存活 | 违反 §3.5 默认无状态 + 可重放；孤儿 Job 是 `nohup` 的老问题 |
| Windows 上设 `BREAKAWAY_OK` | 破坏树杀保证 |
| `--mem` 的 `monitor` 级静默当 `kernel` 级 | 违反 C-P5 |
| `RetryExhausted` 包装 tag | 下游应匹配原始原因；包装丢失原 fix |
| Windows 上用 POSIX 信号名（`SIGTERM`）作为用户可见概念 | 用户只见 `--kill-after` 与 `cancel_reason`；信号是实现层 |

---

## 2. 专题 B：配置语言

### 2.1 问题陈述

PROFILE-SPEC-v2 §4.1 裁定 profile 用 TOML，「无表达式、无变量引用、无字符串插值、无条件、无平台分支」；I1 要求「配置是数据」。任务书问：当配置需要**条件、引用、计算、工具断言、跨文件组合**时 TOML 表达力不足——是否需要一门配置 lang（类比 Nushell `config.nu` 的「配置即代码」），还是坚持 TOML，或第三条路？

### 2.2 五个「TOML 写不出」场景的逐个检验

【推断，依据 16 报告 §1.2】张力是真实的，但多数场景**在 lash 的信任模型下本来就不该由配置层做**：

| # | 场景 | TOML 写得出？ | 该由配置层做？ | 结论 |
|---|---|---|---|---|
| 1 | **条件**：CI 下 `limit = 20` 否则 `50` | ✗ | **否**。依赖运行时状态 ⇒ 同一 profile 含义随调用变化 ⇒ 违反 L1 与 I2（有效值无法 flag 重放）。正确做法：两个 profile + 调用方选 `--profile ci` | 伪命题 |
| 2 | **秘密引用**：`GH_TOKEN` 来自 keychain | ✗（字面写泄密） | **是**。v2 §9.5 已解：`secret://ci/gh-token` 整值 URI | 真需求，已有解 |
| 3 | **计算**：`LOG_LEVEL = upper(NODE_ENV)` | ✗ | **否**。制造求值顺序问题；`--explain` 须先求值；哈希须覆盖求值结果。正确做法：直接写结果 `"warn"`，计算在调用方 | 伪命题 |
| 4 | **工具断言**：需要 node ≥ 20 | ✓ `[tools.node] version = ">=20"` | **是**，但形态是**声明**而非探测；探测在 `check`/`--explain`（v2 §10.2） | 非问题 |
| 5 | **跨文件组合**：web-tests 继承 base-node | ✗（TOML 无 include） | **是**。唯一一个 TOML 在数据层真写不出、且配置层真需要的场景。v2 用 `extends`（≤3）解决——把「组合」变成一个键的值 | 真需求，已有解 |

**剩余真缺口只有两个**：按平台分支（v2 已列 `[env]` 平台分支表 / 显式表）、同文件 DRY（§2.5 裁为不做）。

### 2.3 为什么「配置即代码」在 shell 里是惯例，以及它为什么不适合 lash

【事实，16 报告 §2 一手核实】四种采用「配置即代码」的 shell：

| 实践 | 配置是代码？ | 非交互调用默认加载？ | 关键事实 |
|---|---|---|---|
| Nushell `config.nu` | 是（parse + evaluate，官方文档明言可「Run any other applications or commands at startup」） | **否**：`nu -c "ls"` 不加载 `env.nu`/`config.nu` | 有 `-n/--no-config-file` 全关开关；autoload 按文件名字节序（`10.nu` 排在 `9.nu` 前） |
| Elvish `rc.elv` | 是 | **否**：运行脚本不 evaluate rc | `-compileonly` 明言不能用于检查 rc |
| fish universal variables | 否（但是**磁盘持久可变状态**） | 是（持久） | 官方警告「不要在 `config.fish` 里 append，否则每个新 shell 都会变长」 |
| direnv `.envrc` | 是（bash 代码） | 仅交互提示符 | FAQ 自承「导不出别名和函数」；前提 Unix-like，**不支持原生 Windows** |

三条推论：
1. 它们全部需要「别加载」开关，且 Nushell/Elvish 的非交互调用**默认不加载**配置——这是 t3 报告「`niu -c` 0 别名 / `niu -ic` 33 别名」问题的同构根源。lash 的 I1「只显式引用」是对这个事实的直接吸收，不是凭空的洁癖。
2. 「配置即代码」在 shell 里出现，是因为**该 shell 没有别的配置载体**，不是因为代码比数据更好。
3. 工业级「约束后的代码」（CUE / Dhall / Jsonnet / Starlark）全部在把代码约束得像数据（禁副作用、保证终止、确定性、可归一化）。它们解决的是「必须写代码时如何安全」；lash 的配置层**没有「必须写代码」这个前提**。Dhall 证明配置即代码可以保证终止——所以反对它的理由**不是**「会 hang」，而是 I1「含义在字面」：即便 Dhall 保证终止，`./config.dhall` 的含义仍要归一化后才可见。

### 2.4 四方案与裁决

| 方案 | 形态 | 决定 | 核心理由 |
|---|---|---|---|
| **A 纯 TOML** | profile = 纯 TOML，不足处在调用方脚本解决 | **基线** | I1 完整；`profile check` 纯静态零 normalizer；哈希 = 文本规范化 IR；LLM 语料最多 |
| **B 独立配置 DSL** | 自造语法 | **否决** | 零语料（LLM 生成友好度最低）；实现成本 = 一门语言（lexer/parser/类型/求值/错误/normalizer/LSP）；哈希对象须是求值结果 ⇒ 需 canonical normal form；L3 的 fix 对新语言不可预估；与 C-D5 格式总线不对齐 |
| **C lash 子集做配置** | `.lash` 声明子集 | **否决** | I1 直接失守（它就是代码，PROFILE-SPEC-v2 §13.3 永不做）；子集边界即规范——Starlark 要做到确定性/密封/终止，其规范达 4838 行，**成本 ≈ 方案 B**；C-S2 冲突（脚本引用规则在配置里是否允许）；Nushell 已示范代价（非交互不加载 ⇒ 0 vs 33） |
| **D TOML + 受限引用** | TOML 基座 + 整值 URI 引用 | **采纳（窄版）** | 见 §2.5 |

**A 与 D 的关系**：D = A + 一条窄门。若实现期发现 `profile:` 引用对 `--explain.sources[]` 的改动超预算，**退回 A 不损失任何 I1/I2/I3 性质**，只损失跨 profile 的 DRY 便利。这是 D 相对 B/C 的结构优势：**它可以退回**。

### 2.5 方案 D（窄版）规格

**分层结构**
```
第 0 层  纯 TOML（schema = 1）                       ← MVP，不变【继承 v2 §4.1】
第 1 层  整值 URI 引用                                ← 只有三类，各自独立分期
          ├ secret://<store>/<path>                  ← MVP 已有【继承 v2 §9.5】
          ├ env-inherit:<NAME>                       ← v2 已列【继承 v2 §13.2】
          └ profile:<ancestor>/<dotted.path>         ← 本稿新增，v2 候选
第 2 层  不存在                                      ← 永不开：表达式、插值、if、算术、函数
```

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
summary = "web 包：继承 base，limit 复用祖先值"
extends = "base"

[env]
NODE_ENV   = "test"
LOG_LEVEL  = "env-inherit:LOG_LEVEL"      # 第 1 层·v2：从父进程继承，缺失报错

[defaults.get]
limit   = "profile:base/defaults.get.limit"   # 第 1 层·v2 候选：引用直接祖先的具名值
timeout = "30s"                               # 覆盖祖先（被遮蔽者可见，I3）

[tools.rg]
version = "^14"
```

```toml
# ✗ profile check 必拒（第 2 层永不开放）
schema = 1
[env]
LOG_LEVEL = "${NODE_ENV}"                        # ✗ E_PROFILE_INTERPOLATION（已有）
PATH_V    = "$HOME/bin"                          # ✗ E_PROFILE_INTERPOLATION（已有）
[defaults.get]
limit     = "profile:other/defaults.get.limit"   # ✗ E_PROFILE_REF_TARGET（other 不在 extends 链上）
timeout   = "profile:web/defaults.get.timeout"   # ✗ E_PROFILE_REF_TARGET（不能引用同文件）
count     = "x profile:base/defaults.get.limit"  # ✗ E_PROFILE_REF_EMBEDDED（引用必须整值）
```

**四条设计规则**

1. **引用必须是整值 URI**（把 v2 §9.1 对 `secret://` 的规则推广到全部三类）：嵌入字符串 ⇒ `E_PROFILE_REF_EMBEDDED`。理由：「这是引用」在词法上可判定，`check` 不需解析字符串内部。
2. **`profile:` 只允许引用直接 `extends` 祖先**（不递归、不跨链、不引用同文件）。理由：保持 `sources[]` 一跳可达；同文件引用会引入「谁先定义」的顺序问题（这正是 CUE 用格论解决的问题，lash 不想要格）。
3. **引用值的类型必须与目标字段类型一致**（`check` 校验）；展开后的值进 `--explain.effective`，`sources[].resolved_from` 指向祖先文件 + 行。
4. **不加「默认值」表达式、不加「条件」**：默认值由 T1/T2/T3 三层承担（v2 §10.1）；条件由调用方（flag / 选 profile）承担；平台分支用显式表。

**三类引用的语义对照**

| 引用 | 何时解析 | 值是否进哈希 H | `--explain` 显示 | 缺失行为 |
|---|---|---|---|---|
| `secret://` | 调用时（能力鉴权后） | **否**（句柄文本进 H） | 句柄本身（I3 脱敏） | `E_SECRET_NOT_FOUND` / `E_SECRET_CAP_DENIED` |
| `env-inherit:` | 调用时 | **否**（句柄文本进 H）【裁决，见下】 | 展开值 + `resolved_from: "env:NAME"` | `E_ENV_INHERIT_MISSING`，fix：「`--env NAME=…`」或在祖先 profile 写字面值 |
| `profile:` | **解析期**（查表） | 是（URI 文本进 H；被引用者经 `extends` 闭包进 H） | 展开值 + `resolved_from: "file:<path>#L<n>"` | `E_PROFILE_REF_TARGET` |

**`env-inherit:` 的值不进哈希【裁决】。** 与 `secret://` 同理：若值进 H，同一 profile 在不同父环境下 H 不同，信任锚失效、三端同哈希不可证。I2 的 flag 等价路径：`--explain.effective.env_diff.set` 输出展开值，作为 `--env NAME=<展开值>` 重传——与 `secret://` 在 flag 路径由 `--env` 解析完全同构。

**I1/I2/I3 对齐自检**

| 不变量 | D（窄版）如何守住 |
|---|---|
| **I1** 数据非代码、只显式引用 | URI 是**字符串数据**，不是表达式；解析器只认识三个前缀；无求值、无顺序、无副作用。判据：能否不执行任何东西就用 `--explain` 显示有效值？能（查表 + 调用期取 env/secret） |
| **I2** flag 等价可重放 | `--explain` 输出展开值 + 来源；作为 flag 重传逐字节相同。哈希对象仍是文本（URI 文本 + 闭包 IR），无需 normalizer |
| **I3** 每值可溯源 | `sources[]` 对 URI 值显示 `source: {layer: "profile", path, line}` 且 `resolved_from`；被 `--retry-on` 式覆盖的祖先值仍可见（`shadowed[]`） |
| **C-S2** 一套引用规则 | profile 内**没有** lash 脚本的 `$X`/`${X}` 引用；URI 是数据的约定而非语言的引用语法。`${…}` 仍 `E_PROFILE_INTERPOLATION` |
| **信任模型** 哈希锚定文本 | H 覆盖「URI 文本 + 被引用祖先的 IR」；祖先变 ⇒ H 变 ⇒ `E_PROFILE_UNTRUSTED`。信任摘要（R3 含值）显示展开值 + 来源，审查者能看到「这个值来自 base」 |

**与 16 报告任务书 D 方案的差别**：任务书 D 写的是「引用 / 默认值 / 条件三样」。本稿**砍掉后两样**只留「引用」——默认值已有三层机制，条件击穿 I2。

### 2.6 同文件 DRY：唯一的真空白，裁决为不做

场景：`[defaults.get] limit = 50` 与 `[defaults.list] limit = 50` 想写一处。

| 方式 | 代价 |
|---|---|
| 字符串插值 `path = "${cwd}/bin/x"` | 击穿 I1：插值是 C-S2 之外的另一套引用；插值结果参与哈希 ⇒ 哈希覆盖求值结果 |
| 字段引用 `ref(cwd)` | 需要求值顺序 + 路径拼接 + 类型系统；这是把 Jsonnet 塞进 profile |
| **接受重复** | 代价是「改一处忘另一处」，但 **`profile check` 可静态检测同类重复**并给 `W_PROFILE_DUPLICATE_LITERAL`（本稿列为 v2 候选，可能噪声大于价值） |

**【裁决】接受重复。** DRY 是代码的美德，因为代码会被执行、重复导致逻辑分叉；数据重复不导致逻辑分叉，只导致不一致，而不一致**可以被静态检测**。用表达式消除重复是用「求值复杂度」换「文本整洁度」，在 I1 的账本上是亏的。跨文件 DRY 已由 `extends`（及 v2 候选 `profile:`）解决，同文件 DRY 的量级很小。

### 2.7 平台分支：显式表，三平台全写是有意的不便

```toml
[tools.custom-tool]                                   # v2：tools.<name>.path
version = "1.0"
platform = { windows = "C:/tools/ct.exe", macos = "/opt/ct/bin/ct", linux = "/usr/bin/ct" }
```

**【裁决】** 平台分支只用显式表（10-profile §4.4 已批）；`check` 要求**三键齐全**或含 `default` 键（两者其一，缺 ⇒ `E_PLATFORM_TABLE_INCOMPLETE`，fix：补齐）。三平台全写让平台差异在 `--explain` 里**可见**，而不是藏在 `if sys.os == …` 的求值里。这是硬约束「三平台一致」在配置层的具体形态：**一致的是 schema，不是值**。

> 【待评审】「三键齐全」vs「至少含 `default`」：前者更严（遗漏平台在 check 期暴露），后者更省。本稿倾向前者，16 报告开放问题 3 未裁决。

### 2.8 对 PROFILE-SPEC-v2 条目的影响

| v2 条目 | 本稿建议 | 性质 |
|---|---|---|
| §4.1「无表达式、无变量引用、无字符串插值、无条件、无平台分支」 | **维持**；补一句「引用只以整值 URI 形式存在（三类前缀）」 | 措辞补充 |
| §9.1/§9.5 `secret://` 整值 + 解析器契约 | **维持**；作为第 1 层的范式 | 无变化 |
| §13.2 `env-inherit:NAME` | **维持**为 v2；**明确值不进哈希**；新增 `E_ENV_INHERIT_MISSING` | 需 v2 明确 |
| §13.2 `[env]` 平台分支表 | **维持**；显式表 + 完整性检查 | 无变化 |
| §12 规则表 | 新增候选：`E_PROFILE_REF_EMBEDDED`（推广 §9.1 的 `E_PROFILE_SECRET_HANDLE_EMBEDDED`，MVP 可先作为后者的泛化命名）、`E_PROFILE_REF_TARGET`（v2）、`E_ENV_INHERIT_MISSING`（v2）、`E_PLATFORM_TABLE_INCOMPLETE`（v2）、`W_PROFILE_DUPLICATE_LITERAL`（v2 候选，可选） | v2 候选 |
| §11.1 `--explain` | 新增候选：`sources[].resolved_from`（URI 引用的展开来源） | v2 候选 |
| §17 开放问题 5（句柄类型化表 vs URI） | **倾向 URI**：URI 是「整值引用」的唯一形态；类型化表会让引用有两种表示 | 倾向 |
| §13.3「用本语言写配置」永不做 | **维持**；本稿 §2.4 方案 C 的否决是其论证补充 | 论证补充 |

### 2.9 专题 B 的 MVP / v2 / 不做

**MVP**：不变。纯 TOML（第 0 层）+ `secret://`（第 1 层之一）。本稿**不向 MVP 添加任何配置语言特性**。

**v2**
| # | 项 |
|---|---|
| B1 | `env-inherit:<NAME>`：值不进哈希；`E_ENV_INHERIT_MISSING`；`--explain.resolved_from: "env:NAME"` |
| B2 | `profile:<ancestor>/<dotted.path>`：只引直接祖先、解析期展开、类型一致校验；`E_PROFILE_REF_TARGET` |
| B3 | `E_PROFILE_REF_EMBEDDED`（泛化句柄嵌入错误到全部 URI 前缀） |
| B4 | `[tools.<name>] path` 平台分支显式表 + 完整性检查 |
| B5 | （可选）`W_PROFILE_DUPLICATE_LITERAL` |

**不做（永不做）**

| 不做 | 理由 |
|---|---|
| 独立配置 DSL（方案 B） | 零语料 + 一门语言成本 + normalizer 哈希 + L3 fix 不可预估 |
| 用 lash 子集/本语言写配置（方案 C） | I1 直接失守；子集规范成本 ≈ B；Nushell 已示范代价（v2 §13.3 已列） |
| 表达式层 / 字符串插值 / `if` / 算术 / 函数 / 「默认值」表达式 | 击穿 I1；哈希对象从文本变成求值结果；条件击穿 I2 |
| 同文件字段引用（`profile:` 指向同文件） | 引入「谁先定义」顺序问题；同文件 DRY 用重复 + 静态检测 |
| 按运行时状态（TTY / `CI` 变量 / OS）选择 profile 内的值 | L1/I2；正确做法是多 profile + 调用方选 |
| 第 4 种引用前缀不经评审新增 | 每加一种引用必须同时定义前缀 + check 规则 + explain 字段，天然阻止蔓延 |
| KDL / 其他格式替换 TOML | 语料、解析器、C-D5 复用三理由仍成立；KDL 记录为 v3 换格式候选 |

---

## 3. 跨平台注意事项（两专题合并）

| 主题 | Windows | macOS | Linux | 一致点 |
|---|---|---|---|---|
| 树杀 | Job Object（内核保证，不设 `BREAKAWAY_OK`） | 进程组（尽力） | 进程组（尽力；cgroup/subreaper 为 v2 评估） | 用户只见 `tree_kill` 字段 |
| 协作取消 | `CTRL_BREAK_EVENT`（需 `CREATE_NEW_PROCESS_GROUP`） | `SIGTERM` | `SIGTERM` | 用户只见 `--kill-after` 与 `cancel_reason` |
| 内存上限 | `JOB_MEMORY`（Job 级，kernel） | 监控型（monitor）【待补证】 | cgroup v2（Job 级）→ `RLIMIT_AS`（每进程） | 用户只见 `mem_enforcement` + `mem_limit_scope` |
| 无进展检测 | 运行时逻辑 | 同 | 同 | **零差异** |
| 重试退避 | 运行时逻辑 | 同 | 同 | **零差异**；抖动用 `--seed` 可确定化 |
| profile 文件 | TOML；CRLF/LF 不进哈希 | 同 | 同 | §7.3 已裁决 |
| `env-inherit:` | 从父进程环境取 | 同 | 同 | 零差异（env 是 OS 中立的） |
| 平台分支表 | 显式 `windows` 键 | `macos` | `linux` | schema 一致，值不同，`--explain` 可见 |

---

## 4. 两份研究报告分歧的显式裁决

### 4.1 实质分歧：`--retry` 是否可被 profile 覆盖

| 立场 | 出处 | 论据 |
|---|---|---|
| **`--retry` = `profile_overridable: true`（受幂等约束）** | 15 报告 §4.2 | 「本项目所有 HTTP 命令默认重试 2 次」是合理的 profile 用法；`E_RETRY_NON_IDEMPOTENT` 是语言层不变量，profile 不能绕过 |
| **`--retry` = `false`** | 16 报告 §6 | `retry` 改变**执行语义**（失败后是否再执行），应与 `--at`/`--seed` 同列；至少 `--explain.overrides[]` 无条件显示 |

**【裁决】`--retry`/`--retry-on` = `profile_overridable: true`，受幂等约束；`--background` = `false`。**

理由（逐条回应 16 报告的论据）：
1. **16 报告把 `retry` 与 `background` 并列为「执行语义」，但二者有本质区别**：`background` 改变**返回时机**（脚本继续 vs 阻塞），调用方必须知道这一点才能写对后续逻辑，所以它必须由调用方显式声明；`retry` 只改变**失败路径的长度**，成功路径的返回值逐字节相同，调用方无需知道重试是否发生。
2. **I2 不受影响**：`--retry` 值进 `--explain.effective.defaults`，与 `--timeout` 一样可作为 flag 重传；16 报告担心的「flag 重放得到不同等待行为」是 `background` 的问题，不是 `retry` 的。
3. **安全性由幂等约束保证，不靠锁**：`E_RETRY_NON_IDEMPOTENT` 对 profile 默认值与 T3 flag **同样生效**——`[defaults.rm] retry = 1` 在 `check` 期即被拒。锁 `profile_overridable` 是在幂等约束之上再加一层，收益为零。
4. **接受 16 报告的一半**：`--explain.overrides[]` **无条件列出** `retry`/`retry_on` 的来源（无论来自 T2 还是 T1），envelope `profile_applied.defaults` 显示 `get.retry`。这是可见性要求，与可覆盖性正交。

**代价**：profile 可以让一个 `idempotent: true` 的命令默认重试 N 次，agent 若不看 `--explain` 不知道重试次数。缓解：重试耗尽错误的 `data.attempts` 始终可见；`--trace` 记录每次尝试。

### 4.2 其它「一方未言明」之处的补齐

| # | 事项 | 15 报告 | 16 报告 | 本稿裁决 |
|---|---|---|---|---|
| 1 | `--retry-on` 是否算 PROFILE-SPEC-v2 §10.1「所有 `repeatable` 参数固定 false」 | 指出歧义，建议「repeatable = 可多次出现的 flag，列表型不算」 | 未言明 | **采纳 15**：repeatable 指**可多次出现**的 flag（如 `--env`），`--retry-on` 是单次出现的列表值，不属此列。提请 PROFILE-SPEC-v2 §10.1 加一句定义 |
| 2 | 预算 flag 进 `[defaults]` 的实际生效对象 | 示例用 `curl` | 未言明 | **补齐**：`[defaults.<cmd>]` 只引用主语言内置命令（v2 §6），外部程序默认参数不做；MVP 内可验收对象是内建命令 |
| 3 | `--kill-after` 的 `profile_overridable` | 未列 | 未言明 | **补齐为 false**：它是协作宽限，属调用形态而非资源量，与 `--background` 同类 |
| 4 | `Timeout` 的退出码 | 1（通用失败） | 未言明 | **维持 1**，提请评审确认（§1.4.0 待评审） |
| 5 | `env-inherit:` 值是否进哈希 | 不涉及 | 建议不进 | **采纳 16**：不进哈希 |

---

## 5. 对上游文档的增补建议（供 v4 / PROFILE-SPEC v3 整合）

| 上游 | 位置 | 增补 |
|---|---|---|
| FINAL-REPORT-v3 → v4 | C-P3 | `ExitStatus` 增 `cancel_reason ∈ {Timeout, StallTimeout, MemoryLimit, UserCancel, ParentCancel}`、`tree_kill`、`mem_enforcement`（v2） |
| v4 | C-P8 | 加一句「预算越界（Timeout/StallTimeout/OutOfMemory）属通用失败 1，细节在错误值；130 仅用于 UserCancel/ParentCancel」 |
| v4 | §5.1 第 19 条 | 合并 A1–A5（Job 对象 + `--timeout` + `--kill-after` + `--retry` + check 规则 + profile 交互） |
| v4 | §8.3 | 加一条「资源预算的平台差异只以 C-P5 能力字段暴露（`tree_kill` / `mem_enforcement`），用户可见概念中不出现信号名」 |
| PROFILE-SPEC-v2 → v3 | §10.1 | 定义 `repeatable` = 可多次出现的 flag；列表型参数不属此列 |
| PROFILE-SPEC-v2 → v3 | §6 `[defaults.<cmd>]` | 列明预算 flag 的 `profile_overridable`（本稿 §1.4.0 总表） |
| PROFILE-SPEC-v2 → v3 | §4.1 | 补「引用只以整值 URI 形式存在」 |
| PROFILE-SPEC-v2 → v3 | §13.2 | `env-inherit:` 值不进哈希；新增 `profile:` 引用（B2）及其两条错误码 |

---

## 6. 提请评审项（本稿自认的空白）

| # | 问题 | 位置 | 本稿倾向 |
|---|---|---|---|
| Q1 | `Timeout` 退出码 1 还是 130 | §1.4.0 | 1 |
| Q2 | macOS `--mem` 实现未实测（`RLIMIT_AS` 对 `mmap` 是否无效） | §1.4.3 | 若无效则 macOS 走 `monitor` 并文档化；评审方在 macOS 实测 |
| Q3 | Linux 是否用 `PR_SET_CHILD_SUBREAPER` 提升树杀保证 | §1.3 | v2 实现期评估，不影响 MVP 语义 |
| Q4 | 外部命令退出码 → 错误 tag 的映射是否进 `extern` 声明 | §1.4.5 | 进 v2 `extern`（`retryable_exit_codes`）；MVP 外部命令只能 `--retry-on timeout` 或声明后重试 |
| Q5 | 平台分支表「三键齐全」vs「至少 default」 | §2.7 | 三键齐全 |
| Q6 | `E_PROFILE_REF_EMBEDDED` 是否在 MVP 即作为 `E_PROFILE_SECRET_HANDLE_EMBEDDED` 的泛化命名（改名有迁移成本） | §2.8 | MVP 保持现名，v2 泛化时保留旧码为别名 |
| Q7 | 15 报告 Q5：Niubash 宿主下 `timeout` 树杀「看似有效」实为宿主 Job 的功劳，R5 §3.2 是否加脚注 | 上游 | 加脚注（不影响本稿裁决，但影响实测结论的可推广性） |

---

## 7. 一页总结

**专题 A**：资源预算**应内建**为六个同形命令级 flag + 一个 Job 对象 + `job` 命令族。每个维度都是 `--<resource> <amount>`（一等类型字面量，熵 = 1），默认值都是「不限」，越界都走 Cancellation → 杀整棵树 → 结构化错误值（`fix[]` + `data`），退出码不新增。`--timeout` 是 C-P3 Cancellation 的第一个消费者，反向要求 `cancel_reason` 枚举与 `tree_kill`/`mem_enforcement` 诚实字段。墙钟是预算的边界条件：预算值进 replay 四元组，墙钟结果只重放 `Err` 值。重试与 C-A5 幂等性硬耦合（白名单用错误 tag 不用退出码；`idempotent: false` 禁止重试；耗尽抛原始错误）。后台 Job 必须挂 session，无 session 则 `ParentCancel`，不留孤儿。MVP = Job + `--timeout` + `--kill-after` + `--retry` + check 规则；v2 = `--stall-timeout` / `--mem` / `--background`。

**专题 B**：lash **不需要一门配置语言**。五个「TOML 写不出」场景中三个本就不该由配置层做，两个已由 v2 用「数据内的显式字段」解决（`secret://` URI、`extends`）。「配置即代码」的四种 shell 实践全部是代码、全部需要「别加载」开关、Nushell/Elvish 非交互默认不加载——这是 I1 的一手依据。四方案中 B（独立 DSL）与 C（lash 子集）否决，**采纳 D（窄版）**：TOML 基座 + 整值 URI 引用（`secret://` MVP / `env-inherit:` v2 / `profile:` v2 候选且只引直接祖先），永不开表达式、插值、`if`、算术、函数。同文件 DRY 是唯一真空白，裁决为接受重复 + 静态检测。D 可随时退回 A。

**分歧裁决**：`--retry` 可被 profile 覆盖（受幂等约束），`--background` 不可；`--retry-on` 是列表型不算 repeatable；`env-inherit:` 值不进哈希。
