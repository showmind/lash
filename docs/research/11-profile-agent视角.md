# 11 · 会话级 Profile：agent 工效学与 token 经济视角

> 作者：profile-agent-economist（agent harness / token 经济专家）
> 日期：2026-12-01
> 上游输入：[FINAL-REPORT-v3.md](FINAL-REPORT-v3.md)（§2.3 C-A2/C-A6、§3.5、§5.1 第 14/24 条、§7 验收）、[04-Agent工效学.md](04-Agent工效学.md)（R4，P0-4 / P1-7 / P1-8）、[03-Niubash-兼容路线.md](03-Niubash-兼容路线.md)（R3 §2.4 / F4，t3 的「rc 不加载」实测）
> 硬约束：Windows / macOS / Linux 语义一致。本文所有建议都在此约束下成立。
> 立场：**profile 不是「让 agent 少打字」的语法糖，而是把 v3 §3.5 已经承认的那笔「状态税」从「每调用支付」改成「每会话支付一次」的记账方式变更**——前提是它不能把 v3 刚刚消灭的隐藏状态从后门放回来。

---

## 0. 结论先行

| # | 结论 | 一句话理由 |
|---|---|---|
| 1 | **痛点是真的，但主要不是「字符数」而是「复利」** | 每调用 ~89 tok 的样板在 100 次调用、无缓存的多轮循环里累计重发 ≈ **45 万 tok 输入**（§1.3）；有前缀缓存时仍 ≈ 5.4 万 |
| 2 | **profile 必须是「声明式数据 + 版本哈希」，不能是「可执行 rc」** | 否则 t3 实测的 `niu -c` 0 别名/无 rc 副作用的确定性优势被一笔勾销（§4） |
| 3 | **引用必须走显式 `--profile <name>`，发现必须走机器可读 `profile list --format json`，且默认不列出** | 让 agent「知道有哪些 profile」的成本必须是 0 token（不调用就是 0）或一次 ≤ 300 tok 的调用，而不是每次 self-describe 都膨胀（§2） |
| 4 | **`--explain` 必须输出 profile 的 name/hash/有效 env diff/被覆盖参数** | 这是 C-A2「确定性可重放」在 profile 时代的最小充要条件（§3） |
| 5 | **profile 是「工具调用默认值」的一种，但比工具默认值多一层「可见性义务」** | 工具 schema 默认值是 `describe` 可查的静态契约；profile 是会话期可变的动态层，必须在**每次输出**里留痕（§5） |
| 6 | **失败模式全部可以静态检测，检测规则应进 `check` 而非运行时** | 悬空引用、循环 `extends`、参数被覆盖三类都能在零副作用的 `check` 阶段拦下，符合 L2/L3（§6） |

---

## 1. 量化痛点：agent 单次会话中的重复样板

### 1.1 典型模式（取自本 harness 的真实工具签名）

本会话的 `bash` / `ops_bash` 工具就是活样本。agent 在**每一次**调用中重复写的内容：

| 模式 | 实例（每次调用都出现） | 为什么必然重复 |
|---|---|---|
| **W1 工作目录** | `workdir: "E:\\nocodingworks\\packages\\web"` | v3 §3.5 裁决「默认无状态、`cd` 不跨调用」→ 每次必须重申 cwd。这是**裁决的直接代价**，v3 §3.5 自己已承认「增加少量 token」 |
| **W2 env 前缀 / `with-env`** | `JAVA_HOME=/c/jdk17 PATH="/c/tools/bin:$PATH" cmd` 或 `with-env NODE_ENV=production CI=1 LOG_LEVEL=warn -- cmd` | 同上；环境是调用级状态 |
| **W3 固定 flag 组** | `--format json --limit 50 --no-color` | C-D7 非 TTY 默认 machine 输出后仍需 `--limit`；每个数据命令都要带 |
| **W4 调用元数据** | `"description":"Run unit tests for the web package"` | harness 强制字段，与任务无关但是每调用固定格式 |
| **W5 守卫样板** | `cd /e/nocodingworks && …`、`[ -f "$p" ] && …` | 跨平台路径三写法 + fail-fast 习惯 |
| **W6 回显噪声** | `[exit code: 0]` `[cwd: resolvedFrom=…]`（工具回显头） | 不是 agent 写的，但 agent 必须**读**，占输出侧上下文 |

### 1.2 token 估算模型

byte-level BPE（GPT / DeepSeek / Qwen 家族）在这类文本上的经验速率——按文本类型分档，而不是笼统的「1 tok ≈ 4 字符」：

| 文本类型 | 速率（字符/token） | 原因 |
|---|---|---|
| 散文 / 标识符 | 4.0 | 常见词合并 |
| CLI flag、snake_case 键、JSON 标点 | 3.0 | `--`、`=`、`"`、`,` 各自切成 token |
| **Windows 反斜杠路径** | **2.2** | 每个 `\` 与盘符 `:` 单独成 token——引号地狱的 token 版本 |
| shell 变量 + 引号混排 | 2.8 | `"$PATH"` 中 `$`、`"` 都是切点 |

估算脚本（Node 26，本机运行；公式与复现见文末附录）：

```
tok(s) = ceil(len(s) / rate(s))
per_call = Σ tok(part_i)
```

### 1.3 估算结果（每调用样板 ≈ 89 tok）

| 样板部件 | 字符 | ≈ tok |
|---|---|---|
| workdir（Windows 路径） | 43 | 20 |
| env 前缀（2 变量） | 45 | 15 |
| with-env 块（3 变量） | 52 | 18 |
| 固定 flag 组 | 36 | 12 |
| description 字段 | 51 | 15 |
| `cd &&` 守卫 | 23 | 9 |
| **合计 / 调用** | | **≈ 89** |
| （输出侧）回显元数据 / 调用 | | ≈ 30 |

**单次累加（朴素模型）**：

| 调用次数 N | 输入样板 | 含回显元数据 | 占 32k 上下文 | 占 128k |
|---|---|---|---|---|
| 20 | ≈ 1 800 tok | ≈ 2 500 tok | 5.6 % | 2.0 % |
| 50 | ≈ 4 450 tok | ≈ 6 300 tok | 13.9 % | 4.9 % |
| 100 | ≈ 8 900 tok | ≈ 12 600 tok | 27.8 % | 7.0 % |

**复利模型（真实成本）**：在多轮工具循环中，第 k 次调用的样板会作为历史被第 k+1…N 轮**再次作为输入发送**。无缓存时总输入 = `per_call × N(N+1)/2`：

| N | 无缓存累计重发 | 有前缀缓存（缓存部分按 10 % 计费等效） |
|---|---|---|
| 20 | ≈ 18 700 tok | ≈ 3 600 tok 等效 |
| 50 | ≈ 113 000 tok | ≈ 15 800 tok 等效 |
| 100 | **≈ 449 000 tok** | ≈ 53 800 tok 等效 |

> **【判断】** 这才是 profile 的真正卖点：不是「省 8 900 tok」，而是「省掉 8 900 tok 在后续每一轮里的重复计费」。前缀缓存能把这个数字压低一个数量级，但缓存命中的前提是**前缀字节级稳定**——而 W1–W4 恰好位于每次调用参数的中后段（`command` 字段之后是 `workdir`），是缓存友好的位置；真正的缓存杀手是 W6 回显里**每调用都变**的 `[cwd: resolvedFrom=…]`。profile 顺带把前者收敛成常量，后者则是独立问题（§5.3）。

### 1.4 对照：profile 的成本

| 项 | 字符 | ≈ tok | 频次 |
|---|---|---|---|
| 一次性声明（完整 profile，含 cwd/env/flags/path_prepend） | 207 | ≈ 69 | **每会话 1 次**（通常写在版本化文件里，agent 根本不付——由 harness 注入引用） |
| 每调用引用 `--profile web-tests ` | 20 | ≈ 7 | 每调用 |
| 发现成本（`profile list --format json`） | — | ≈ 80–300 | 每会话 0–1 次 |

**回本点**：声明 + 引用相对朴素样板的节省 = `(89 − 7) × N − 69`，**N ≥ 1 即回本**；相对复利模型，N = 20 时节省 ≈ 16 000 tok 输入。

### 1.5 时间成本（非 token）

每次调用多写 ~250 字符的样板，对生成延迟的影响 ≈ 1 个输出 token ≈ 15–40 ms（输出侧远贵于输入侧）；100 次调用 ≈ 1.5–4 s 纯样板生成，外加 agent 每次「回忆 cwd 是什么」的一次推理往返。这个量级小于 token 成本，但**注意力成本**更大：样板越多，模型把 `workdir` 写错（路径拼错、盘符漏掉）的概率越高，这是 §6 要讨论的静默错误来源之一。

---

## 2. 与 harness 的接口：发现、引用、零成本知情

### 2.1 三种接口，只有一种对 agent 友好

| 接口 | 人类体验 | agent 体验 | 裁决 |
|---|---|---|---|
| **(a) 文件名约定**：`.shell/profiles/*.toml` 自动扫描 | 自然 | agent 必须先 `ls` 目录再逐个读文件；每个 profile 一次 `read` 调用 ≈ 2 × N 次 tool call | **只作存储层，不作发现接口** |
| **(b) self-describe 全量嵌入**：`shell --self-describe` 时把所有 profile 内容内联 | 无感 | 每次自描述膨胀 N × ~70 tok；profile 多了就是 R4 §5 说的「把真正重要信息挤出去」 | **否决** |
| **(c) 机器可读索引 + 按名引用**：`profile list --format json` 只返回 name/summary/hash/keys，不返回值 | 无感 | 不调用 = 0 token；调用一次 = 一个紧凑表 | **采纳** |

### 2.2 `profile list --format json` 的最小 schema

```json
{
  "schema": "shell.profile.list.v1",
  "profiles": [
    {"name": "web-tests", "hash": "sha256:9f3a…c2", "extends": "base-node",
     "summary": "cwd=packages/web, NODE_ENV=production, json output, limit 50",
     "keys": ["cwd", "env", "flags", "path_prepend"]}
  ],
  "default": null
}
```

关键约束：
- **`summary` 是 profile 作者写的一行人话**，不是机器拼的——让 agent 不读全文就能判断「是不是我要的」。
- **不返回 env 值**（可能是秘密的间接泄漏面，见 §4.3）；只返回 key 名。
- 带 `hash`：agent 把 hash 记进自己的工作记录，下一轮引用时若 harness 发现 hash 不符可直接拒绝（§3.3）。
- 带 `default: null`：**没有默认 profile**。默认有 profile = 隐藏状态（§4）。

### 2.3 引用方式：`--profile <name>` 唯一入口

```
shell --profile web-tests run test.nu
shell --profile web-tests --explain run test.nu        # 看生效情况（§3）
shell profile show web-tests --format json             # 按需读全文
```

- **不做**「当前目录有 `.shellprofile` 就自动加载」——那是 rc 文件换了个名字。
- **不做**环境变量 `SHELL_PROFILE=web-tests` 作为隐式入口——环境变量本身就是 agent 以为「在裸环境」却带 profile 的最大来源（§4.1）。如果非要有，`--explain` 必须把它的来源标为 `env:SHELL_PROFILE` 并在 stdout 头部留痕。
- 名字解析顺序固定：`--profile` 显式 > 会话句柄绑定的 profile（`--session` 创建时可指定，§3.2）> 无。

### 2.4 「知道有哪些 profile」的 token 预算

| 策略 | 每会话 token | 适用 |
|---|---|---|
| 从不发现（任务指令里直接给名字） | 0 | **推荐默认**：task prompt 写 `--profile web-tests`，agent 不需要知道还有什么 |
| 开场一次 `profile list` | ≈ 80–300 | agent 需要自主选择时 |
| `profile show <name>` | ≈ 70–150 | 只在 `--explain` 显示覆盖冲突、需要看原文时 |

**【裁决】** harness 侧的 system prompt 应当只写一句「可用 profile 用 `shell profile list --format json` 查询」，**不要**把 profile 清单内联进 system prompt——profile 清单是会变的，内联会让 system prompt 这个最该稳定的前缀失去缓存。

---

## 3. 与 C-A2 可重放 / C-A6 显式会话 / `--explain` `--trace` 的交互

### 3.1 原则：profile 是「可重放的输入」，不是「运行时的状态」

C-A2 要求 `--explain` 输出「有效 argv、cwd、env diff」。加了 profile 之后，这三样都可能是 profile **算出来**的。所以：

> **`--explain` 必须输出「合并后的有效值」+「每个值的来源」+「来源的版本哈希」。**
> 三者缺一，重放者就只能「猜」当时的 profile 长什么样。

### 3.2 `--explain` 的输出契约（profile 生效时）

```json
{
  "schema": "shell.explain.v1",
  "profile": {
    "name": "web-tests",
    "hash": "sha256:9f3a…c2",           // 内容哈希，非文件路径
    "source": "file:.shell/profiles/web-tests.toml",  // 或 "session:build1"
    "chain": ["base-node@sha256:71b0…", "web-tests@sha256:9f3a…"]   // extends 链，展开顺序
  },
  "effective": {
    "argv": ["test", "--limit", "50", "--format", "json"],
    "cwd": "E:/nocodingworks/packages/web",
    "env_diff": {                       // 相对「裸环境基线」的 diff，不是全量 env
      "set":      {"NODE_ENV": "production", "CI": "1", "LOG_LEVEL": "warn"},
      "prepend":  {"PATH": ["C:/tools/bin"]},
      "unset":    []
    }
  },
  "overrides": [                         // 显式参数覆盖了 profile 默认值——每次都必须列出
    {"param": "--limit", "profile_value": "50", "cli_value": "100", "winner": "cli"}
  ],
  "secrets_redacted": ["env:API_KEY"]     // 只报名字，不报值（C-X5）
}
```

四个硬要求：
1. **`env_diff` 而不是 `env`**：输出全量 env 既浪费 token 又泄漏宿主信息。基线 = 「无 profile 时的 env」，diff 分 `set / prepend / unset` 三类，因为 `PATH` 这类**顺序敏感**的变量不能用 `set` 表达。
2. **`hash` 是内容哈希**：同一文件被修改后 hash 变化；重放时 `--replay` 可校验「当时的 profile 和现在的是不是同一个」。这直接复用 v3 §3.5 的确定性 replay log 设计——replay log 里记 profile hash 而不是 profile 内容，省 token 且防篡改。
3. **`overrides` 无条件列出**：这是 §6.3 静默错误的主要出口。
4. **`--trace` 是 `--explain` 的运行时版**：`--explain` 是「将要生效的」（plan），`--trace` 是「实际生效的」（apply），两者格式相同、必须一致——dry-run 与真实执行共享校验路径（C-A4）。trace 记录追加进 C-X6 审计链。

### 3.3 与 C-A6 `--session` 的关系

| 问题 | 裁决 | 理由 |
|---|---|---|
| profile 能否修改会话句柄？ | **否**。profile 是只读输入；`--session` 是可变状态 | 把两者分开，profile 永远可以 `check`，会话永远可以 `session inspect` |
| 会话能否「绑定」一个 profile？ | 可以：`session create --name build1 --profile web-tests`。之后 `--session build1` 调用隐含该 profile，但 `--explain` 必须显示 `profile.source = "session:build1"` | 避免 100 次调用每次写 `--profile`（再省 7 tok/调用）；但来源留痕 |
| 会话里 `export` 后 profile 的 env 值会怎样？ | 会话内的 `with-env` 是**调用级**的叠加层，profile 是会话级底座；`session inspect` 显示两层 | 三层清晰：profile（底座）→ session env（会话）→ call `with-env`（调用） |
| profile hash 与会话快照 | 快照记录创建时的 profile hash；恢复时若文件 hash 变了 → 结构化错误 `E_PROFILE_HASH_MISMATCH` + fix（「按原 hash 继续 / 用新 profile 重建」） | 这是 C-A2 可重放在 profile 时代的直接推论 |

### 3.4 重放的最小充分条件

有了上面三条，重放一条命令只需要：`(argv, cwd, env_diff, profile_hash)` 四元组。profile 内容本身**不需要**进 replay log——这是 profile 比「每次都写 with-env」在可重放性上反而**更强**的地方：with-env 把 env 值散落在 100 条命令里，profile 把它们收敛到一个 hash。

---

## 4. 隐藏状态的风险：别把 rc 从后门放回来

### 4.1 与 t3 实测的对照

R3 §2.4 实测：`niu -c` → `alias_count=0`，`type ll` not found；`niu -ic` → `alias_count=33`。README 称「Deterministic non-interactive behavior」。v3 §3.5 据此裁决「默认无状态」。

| 维度 | rc / 别名（t3 消灭的对象） | profile（本提案） | 必须满足的额外条件 |
|---|---|---|---|
| 加载时机 | 隐式（登录 shell / 交互 shell） | 显式（`--profile` / `--session` 绑定） | **不做任何自动加载** |
| 内容 | 任意可执行代码 | 声明式数据（TOML/NUON），无控制流 | **不允许 shell 片段**（`alias x='rm -rf'` 这种） |
| 可见性 | `alias` 要查才知道 | `--explain` 每次输出 | **stdout 头部必须留痕**（§4.2） |
| 可复现 | 依赖文件当时内容 | 内容哈希 | hash 进 replay log |
| 跨平台 | rc 里可能写 `ls --color` 等平台特有 | cwd 用 typed path、PATH 用 `prepend` 列表由运行时按平台拼接 | **禁止在 profile 里写平台原生 PATH 分隔符**（C-P4） |

**【裁决】** profile 与 rc 的本质区别只有一条：**profile 是数据，不是代码；是显式引用，不是隐式加载**。一旦 profile 允许「启动时执行一段脚本」（很多工具的 `activate` 钩子都这么干），它就退化成 rc，t3 的确定性优势归零。这条应作为 **profile 的 L2 级不变量**写进规格。

### 4.2 「profile 已生效」必须在输出中可见

问题场景（agent 以为在裸环境）：

```
agent:  我现在检查一下 PATH 里有没有 node
agent → shell: command -v node
shell: /c/tools/bin/node        ← 其实是 profile web-tests 的 path_prepend 给的
agent:  好，宿主环境里有 node                    ← 错误结论，且会写进工作记录
```

三层可见性方案（成本递增，按需启用）：

| 层 | 机制 | token 成本 | 适用 |
|---|---|---|---|
| **L-A 输出头（默认开）** | 非 TTY 机器输出时，结果 envelope 加 `"profile": "web-tests@9f3a"`（≈ 6 tok） | 6 tok / 调用 | 默认。agent 读到就是提醒；harness 层可折叠 |
| **L-B 结构化 envelope** | `--format json` 时 `{"profile": {...}, "result": ...}` | 15–30 tok | 需要机器审计 |
| **L-C 显式查询** | `shell profile current` | 一次 ≈ 60 tok | agent 主动确认 |

**L-A 是硬要求**：它是 §4.1 场景里唯一的「你正在带 profile 跑」的信号。6 tok 换一个错误结论的风险，划算。对 humans，shell prompt 渲染 `[web-tests]` 前缀（交互层，不进 agent 路径）。

### 4.3 秘密处理（与 t6 对齐）

profile 文件是**版本化**的——这意味着它会被提交进仓库。因此：

- **profile 里禁止出现秘密值**。env 只能写「引用」：`env: { API_KEY: secret("ci/api-key") }`，运行时由 C-X5 的具名能力注入；`--explain` 输出 `secrets_redacted: ["env:API_KEY"]`。
- `check profile <file>` 做 secret 模式扫描（复用 v3 对 idempotency key 的扫描规则）：高熵串、`sk-`/`ghp_` 前缀、`=` 后长 base64 → error + fix「改用 secret() 引用」。
- profile hash 对**脱敏后的规范形式**计算，这样同一逻辑 profile 换了 secret 引用的实际值 hash 不变，可重放性不受秘密轮换影响。

---

## 5. 与工具 schema 的关系：profile ≠ 工具默认值，但共用同一套 schema 机制

### 5.1 两个「默认值」层次

| 层 | 例子 | 来源 | 何时确定 | 可变性 |
|---|---|---|---|---|
| **T1 工具 schema 默认值** | `--limit` 默认 100；`--format` 非 TTY 默认 json | 命令签名（C-D4） | 发布时冻结 | 静态契约，`describe` 可查 |
| **T2 profile 默认值** | `flags: { limit: 50, format: json }` | profile 文件 | 会话引用时 | 会话期可变（换 profile 即变） |
| **T3 调用显式参数** | `--limit 100` | agent 本次写 | 本次调用 | — |

优先级：**T3 > T2 > T1**，且 T2 只能覆盖 **T1 中标记为 `profile_overridable: true` 的参数**。

### 5.2 「profile_overridable」是 schema 的新字段

为什么需要：不是所有默认值都该被 profile 改。例如 `--dry-run` 的默认值（危险操作默认预演，C-A4）、`--commit` 的默认值、能力相关的 `--trusted`——这些若 profile 能静默改成 `dry_run: false`，就等于 profile 成了绕过安全闸门的后门（违反 C-A4/C-X7）。

`describe <cmd> --format json` 输出增加：

```json
"params": [
  {"name": "--limit", "type": "int", "default": 100, "profile_overridable": true},
  {"name": "--dry-run", "type": "flag", "default": "auto(L3+)", "profile_overridable": false}
]
```

这样 t4 的「命令自描述」与 profile 直接配合：agent 读 `describe` 就知道哪些参数 profile 能管、哪些必须显式写；`check profile` 也能静态验证「profile 试图覆盖 `--dry-run`」是错误（§6.3）。

### 5.3 与 R4 §5 输出预算的关系

profile 是 `--limit`/`--budget` 的天然载体——「本会话所有数据命令 `--limit 50`」正是 W3 样板的来源。但 W6（回显元数据）不能由 profile 解决，因为它是 harness 层的输出；建议 harness 侧对 `[cwd: resolvedFrom=…]` 这类每调用都变、但 profile 时代已经恒定的回显做**去重折叠**（第二次起只回 `[cwd: same]`），这与 profile 是互补的两项改进。

---

## 6. 失败模式与检测规则

全部规则都应在 **`check`（零副作用）阶段**执行，错误结构遵循 C-A1 `{code, message, fix[], span}`。L2 = 静默错误零容忍；L3 = 错误必须可修复。

### 6.1 悬空引用（profile 引用不存在的变量/命令/profile）

| 模式 | 例子 | 危险 | 检测规则 | 错误码与 fix |
|---|---|---|---|---|
| env 引用未定义变量 | `env: { PATH2: "$HOME/bin" }`（HOME 不在基线 env） | 展开为空 → `PATH2=""`，静默 | 值字符串中 `$NAME` 引用的 NAME 必须 ∈ 基线 env ∪ 同 profile 更早声明的 key；否则 error | `E_PROFILE_UNDEF_REF` → fix: 「改为 `${env:HOME}`（显式引用宿主 env）或先声明 HOME」 |
| path_prepend 指向不存在目录 | `path_prepend: ["C:/tools/bin"]` | 该目录不存在 → 静默无效，agent 以为有工具 | `check` 阶段 **warning**（不是 error：目录可能在其他机器存在），`--strict` 升 error；`--explain` 标 `missing: true` | `W_PROFILE_PATH_MISSING` → fix: 「创建目录或从 profile 移除」 |
| extends 不存在的 profile | `extends = "base-nod"`（拼写错） | 启动失败，但错误信息若只说「profile not found」不可修复 | `profile list` 索引做编辑距离 ≤ 2 的候选 | `E_PROFILE_NOT_FOUND` → fix: 「did you mean base-node?」 |
| 引用的 typed path 非法 | `cwd: p"E:/x:<bad>"` | Windows 非法字符 | 复用 Path 双表示校验（C-P2） | `E_PATH_INVALID` |

### 6.2 循环引用

| 模式 | 例子 | 危险 | 检测规则 |
|---|---|---|---|
| extends 循环 | `a extends b`，`b extends a` | 无限展开 / 启动挂死 | `check` 阶段对 extends 图做 DFS，遇回边 → `E_PROFILE_EXTENDS_CYCLE`，fix 列出环路径 `a → b → a` |
| env 自引用 | `env: { PATH: "$PATH:/x" }` | 语义歧义：`$PATH` 指 profile 内的 PATH 还是基线的？ | **规则**：profile 内 env 值只允许引用**基线 env**（显式写 `${env:NAME}`）和**同 profile 先声明的 key**；禁止自引用。`$PATH` 裸写 → error `E_PROFILE_SELF_REF`，fix: 「PATH 请用 `prepend: ["…"]`，不要用 set」 |
| PATH 顺序循环 | profile A prepend X，B prepend Y，A extends B | 无环，但顺序由 chain 决定 | 不算错误；`--explain.env_diff.prepend.PATH` 必须按最终顺序列出，`chain` 字段说明来源 |

### 6.3 被 profile 覆盖的参数引发静默错误（最危险的一类）

| 模式 | 例子 | 危险 | 检测规则 |
|---|---|---|---|
| 覆盖安全相关默认值 | profile 写 `flags: { "dry-run": false }` | 绕过 C-A4 预演闸门 | schema 中 `profile_overridable: false` 的参数出现在 profile → **error** `E_PROFILE_PARAM_LOCKED`，fix: 「--dry-run 不可由 profile 设置」 |
| 覆盖后 agent 不知情 | profile `limit: 5`，agent 调 `list` 以为看到全部 | 违反 R4 §5 截断协议精神（看到了 5 条却无 truncated 提示） | 输出侧仍按 C-A3 返回 `total/truncated`；**且** `--explain.overrides` 为空时也要在 envelope 里带 `profile_applied.flags: ["limit"]`——让 agent 知道「limit 是 profile 定的」 |
| 显式参数与 profile 冲突但语义不同 | profile `format: json`，agent 写 `--format human` | 本身合法（T3 > T2） | 不是错误；`--explain.overrides` 列出 `winner: cli`。**但如果该参数是 `repeatable` 且 profile 与 cli 同时出现（如 `--include a` + profile `--include b`）→ 定义为「合并」而非「覆盖」，并在 overrides 里标 `merge: [...]`**，否则 agent 以为只有自己的 a |
| profile 的 cwd 与 agent 写的相对路径冲突 | profile `cwd: packages/web`，agent 命令里写 `cd .. && ls` | v3 §3.5 规定脚本内 `cd` 只影响本脚本；但 agent 可能以为 `..` 是相对 workspace 根 | `check` 对「profile 生效 + 脚本含顶层 `cd`」给 warning `W_CD_UNDER_PROFILE`，fix: 「当前 cwd 由 profile web-tests 设为 packages/web；`..` 将解析为 packages/。如需 workspace 根请用绝对 path」 |
| profile 与 session 不一致 | 会话 build1 绑定 profile A，调用时又写 `--profile B` | 哪个生效？ | **error** `E_PROFILE_CONFLICT`，fix: 「会话已绑定 A；用 `session rebind --profile B` 或不带 --profile」——不做静默优先级 |

### 6.4 检测规则汇总（进 `check profile` 与 `check <script>`）

| 规则 | 阶段 | 级别 |
|---|---|---|
| R-P1 值字符串中 `$NAME` 引用必须可解析（基线 ∪ 先声明 key） | `check profile` | error |
| R-P2 env 不允许自引用；PATH 类只允许 `prepend` | `check profile` | error |
| R-P3 extends 图无环 | `check profile` | error |
| R-P4 secret 模式扫描（高熵 / 已知前缀） | `check profile` | error |
| R-P5 `profile_overridable: false` 的参数不得出现在 profile.flags | `check profile` | error |
| R-P6 path_prepend 目录存在性 | `check profile` | warning（`--strict` → error） |
| R-P7 typed path / cwd 语法合法 | `check profile` | error |
| R-P8 profile 的 cwd + 脚本顶层 `cd` | `check <script>`（需 profile 上下文） | warning |
| R-P9 `--profile` 与 session 绑定冲突 | 调用时 | error |
| R-P10 replay 时 profile hash 与记录不符 | `--replay` | error（可按 flag 放行并审计） |

**【裁决】** 这 10 条是 profile 进 MVP 的**前置条件**——没有 R-P1~R-P5，profile 就是 L2 违规源；有了它们，profile 比「每次手写 with-env」**更**安全，因为手写的 100 份样板无法被统一 `check`。

---

## 7. 规格建议（供 v4 整合）

1. **profile = 声明式数据文件**（TOML/NUON），字段：`name / summary / extends / cwd / env / flags / path_prepend`；**不允许可执行片段、不允许自动加载**。
2. **引用**：`--profile <name>` 唯一入口；`session create --profile` 可绑定；无默认 profile。
3. **发现**：`profile list --format json` 返回 name/hash/extends/summary/keys（无值）；system prompt 只写一句查询提示，不内联清单。
4. **`--explain`/`--trace`** 增加 `profile{name,hash,source,chain}` + `effective.env_diff{set,prepend,unset}` + `overrides[]` + `secrets_redacted[]`；hash 进 replay log 与审计链。
5. **可见性**：非 TTY 输出 envelope 默认带 `"profile": "<name>@<hash8>"`（≈ 6 tok）。
6. **schema**：`describe` 的 params 增加 `profile_overridable: bool`；安全闸门参数（`--dry-run`/`--commit`/`--trusted`）固定为 `false`。
7. **`check profile`** 实现 R-P1~R-P7；`check <script>` 在 profile 上下文下实现 R-P8。
8. **跨平台**：profile 中路径一律 typed path；PATH 操作只用 `prepend` 列表，由运行时按平台拼接分隔符（C-P4）。
9. **验收补充**（挂到 v3 §7）：
   - 11b：profile 含 `flags: {"dry-run": false}` → `check profile` 返回 `E_PROFILE_PARAM_LOCKED`。
   - 20b：`--replay <log>` 时 profile 文件被改 → `E_PROFILE_HASH_MISMATCH`；未改 → 结果与原执行一致。
   - 9b：`--profile X` 的非 TTY 输出含 `profile` 字段且值与 `--explain.profile.hash` 一致。

---

## 8. 与 v3 裁决的对齐核对表

| v3 裁决 | 本提案是否冲突 | 对齐方式 |
|---|---|---|
| §3.5 默认无状态 + `--session` 显式句柄 | 否 | profile 是只读输入，session 是可变状态，两者正交；session 可绑定 profile 但 `--explain` 留痕 |
| C-A2 确定性可重放 | 否，且**强化** | 四元组 `(argv, cwd, env_diff, profile_hash)` 即可重放；hash 进 replay log |
| C-A6 显式会话模型 | 否 | 无默认 profile、无自动加载；profile 不修改会话 |
| C-X1 能力鉴权 | 需补一条 | profile 不得预置 `with-cap` 类能力；能力只能由调用方/会话显式给（否则 profile 成了扩权后门，与 v3 §5.3「typeclass 实例诱导自我扩权」同类） |
| C-X5 秘密 / t6 | 否 | secret 只能引用不能存值；`check` 扫描；hash 对脱敏形式计算 |
| C-A4 dry-run 共享校验路径 | 否 | `--explain`（plan）与 `--trace`（apply）格式相同、必须一致 |
| t3 Niubash rc 不加载 | 否，前提是 §4.1 不变量 | profile 是数据不是代码、显式引用不是隐式加载 |
| C-P4 PATH 按平台分隔符 | 否 | 禁止 profile 写原生分隔符，只用 `prepend` 列表 |

---

## 9. 开放问题（本报告不裁决）

1. **profile 的作用域层级**：user 级（`~/.shell/profiles`）vs 项目级（`.shell/profiles`）vs 调用级内联——同名优先级如何定？建议只做项目级 + 显式路径（`--profile ./x.toml`），user 级推 v2（user 级 = 另一种 rc）。
2. **profile 能否引用 profile 内部相对路径**（`cwd: ./packages/web` 相对 profile 文件位置）——方便但引入「文件位置」这个隐藏输入；建议 v1 只允许绝对 typed path 或相对 workspace 根。
3. **hash 算法与规范化形式**：sha256 对规范 TOML（key 排序、去注释）计算；规范形式的定义需要与 NUON 序列化格式（v3 §5.2-3）一起定。
4. **agent 自动选 profile**：是否允许 agent 在 `profile list` 后自主选择？本报告只定义了接口，未定义授权——这应归入 C-X7 审批疲劳治理（低风险自动放行、高风险显式确认）。

---

## 附：估算脚本与复现

§1.3 的数字由以下公式复现（Node 26，本机运行）：

```
tok(s)   = ceil(len(s) / rate(s))          rate ∈ {4.0 散文, 3.0 flag/JSON, 2.8 shell 变量, 2.2 Windows 路径}
per_call = 20 + 15 + 18 + 12 + 15 + 9 = 89
naive(N) = per_call × N
compound(N) = per_call × N(N+1)/2          （第 k 轮重发前 k−1 轮样板）
cached(N)  ≈ compound(N) × 0.1 + naive(N)  （前缀缓存命中部分按 10% 等效计费）
```

| N | naive | compound | cached-equiv |
|---|---|---|---|
| 20 | 1 780 | 18 690 | 3 649 |
| 50 | 4 450 | 113 475 | 15 798 |
| 100 | 8 900 | 449 450 | 53 845 |
> 速率是经验校准值而非特定 tokenizer 的精确输出；数量级与相对比较（复利 vs 朴素、profile vs 手写）是可靠的，绝对值请以目标模型的 tokenizer 实测为准。
