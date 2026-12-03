# Agent 工效学：以 LLM Agent 为一等用户的 Shell 接口需求

> 作者：agent-ergonomics-expert-v2（Agent 工效学 / LLM 接口设计专家）
> 立场：**LLM agent 已经是 shell 的主要用户之一**。接口设计的默认用户画像不再只是"坐在终端前的人"，而是"每次调用都从零上下文开始、靠文本观察世界、对 token 计费敏感、会把命令拼进 JSON 的自动程序"。
> 硬性约束：跨平台（Windows / macOS / Linux）。本文所有建议都在此约束下成立。

---

## 0. 核心论断：Shell 是 Agent 的「工具 API」，不是「人机对话界面」

传统 shell 的设计假设是：一个**有状态、有上下文、能看屏幕、会自己纠错**的人类在交互式 REPL 里敲命令。LLM agent 恰恰相反：

| 维度 | 人类用户 | LLM agent 用户 |
|---|---|---|
| 上下文 | 连续、记得刚才干了什么 | 每次工具调用几乎从零开始，靠回显的文本重建状态 |
| 观察通道 | 屏幕（表格、颜色、布局） | 纯文本 token 流，颜色/布局是噪声 |
| 纠错方式 | 看报错、改命令、重试 | 把报错再喂给模型，让它生成修复命令 |
| 成本敏感度 | 无 | 每个输入/输出 token 都计费、都占上下文窗口 |
| 并发 | 一个终端一个会话 | 多个 agent 同时调用，共享文件系统 |
| 确定性期望 | "差不多就行" | 同一输入必须得到同一输出，否则无法重放/测试 |

由此推导出一条总原则：

> **把 shell 当成一套"结构化、可自描述、可预测、低噪声"的工具 API 来设计；人读渲染只是这台 API 的一个视图，而不是唯一真相。**

下面逐条展开需求，每条给出「为什么 → 好设计 → 坏设计 → 跨平台注意」。

---

## 1. 结构化输出与人读渲染双通道（P0）

### 为什么
Agent 消费的是文本，但它需要对文本做**程序化解析**。当输出是为人排版的字符串（`ls -l`、带表头的表格、带 ANSI 颜色的进度条）时，agent 只能靠正则去猜字段——这正是脆弱性的源头。Nushell 的做法值得借鉴：管道里流动的是**带类型的值**（record / table / list / duration / filesize），`to json`、`to csv`、`to nuon` 只是值的序列化视图。

### 好设计
- 每个命令内建一个**机器视图开关**，输出严格、稳定、有 schema 的结构化数据：
  ```bash
  # 约定：--format json 或统一的全局输出模式
  mytool list --format json
  # => {"schema":"mylist.v1","items":[{"name":"a.txt","size_bytes":10}],"next_cursor":null}

  # Nushell 现状：结构化值直接序列化
  ls | select name size | to json
  ```
- 人读视图与机器视图**来自同一个值**，只是渲染器不同；不存在"人看到 A、机器看到 B"的分裂。
- 结构化输出里带 `schema` 版本号和分页游标，便于 agent 稳定地取下一页。
- 关闭非数据噪声：默认不输出 ANSI 颜色、进度条、banner；检测到非 TTY 时自动切换为纯 machine 输出。

### 坏设计
```bash
# 坏：字段靠空格对齐，agent 只能 split() 硬猜
$ ls -l
-rw-r--r-- 1 patvic  staff  4096 Nov 30 23:36 a.txt

# 坏：颜色/动画混进数据，token 里全是 \x1b[...m
$ git status   # 彩色 + emoji + 提示文案混在一起

# 坏：表里嵌表、逗号在值里，人看着漂亮，正则解析必错
```

### 跨平台注意
结构化视图必须使用**平台无关的类型**（字节数用整数、时间用 ISO-8601/RFC3339、路径用规范化字符串），不要把 Windows 的 `dir` 日期格式、Unix 的权限位直接当数据字段。Nushell 已证明这套模型能跨三平台统一（`to csv` 遇到 duration/filesize/date 会警告并建议 `into int` 转成稳定数值）。

---

## 2. 错误信息必须包含可执行的修复建议（P0）

### 为什么
Agent 的纠错循环是：**观察错误 → 生成修复命令 → 重试**。如果错误只有 `command not found` 或更糟——静默成功但结果错误——agent 要么瞎猜，要么把错误一路传播下去。错误是 agent 的**主要学习信号**，必须是结构化的、可行动的。

### 好设计
Nushell 的错误格式是教科级的：精确 span + 原因 + `help:` 修复建议。

```
Error: nu::parser::extra_token_after_closing_delimiter
  × Invalid characters after closing delimiter
  ╭─[repl_entry #1:1:4]
1 │ 'a'b
  ·    ┬
  ·    ╰── invalid characters
  ╰────
  help: Remove these characters, or check that a delimiter closed too early above.
```

规格建议：错误应包含
1. `code`：稳定的机器可读错误码（如 `E_PATH_NOT_FOUND`），而非仅有人类文案；
2. `message`：一句话说明发生了什么；
3. `fix`：至少一条**可直接执行的修复动作**（给出正确的命令/参数），或指向 `--help` 的锚点；
4. `span`：出错的命令/参数位置（agent 可定位到具体 token）；
5. 机器视图下同样输出为结构化对象：`{"error":{"code":...,"fix":[...]}}`。

### 坏设计（真实世界的血泪）
```bash
# 坏之最：静默错误——退出码 0，但结果完全错误
$ echo $env:PATH      # 在 Bash 里输出 ":PATH"，什么都没报错
                      # agent 以为拿到了 PATH，实际拿到垃圾
# Niubash 环境里这是真实陷阱：$env:NAME 会把空变量 $env 展开 + 字面 ":NAME"

# 坏：只有一句 "no such file or directory"，没有告诉 agent 用哪个路径
$ cat unknown.txt
cat: unknown.txt: No such file or directory   # 无 fix、无候选路径、无 code

# 坏：把内部堆栈打给 agent，淹没真正的修复信息
Traceback (most recent call last):
  File "...", line 412, in <module>
  ... 60 lines ...
```

### 跨平台注意
错误信息本身也要**灌输正确的跨平台写法**。当用户/agent 从 PowerShell 习惯写出 `$env:NAME`、`Get-ChildItem` 时，错误信息应直接给出 Bash 拼写（`$NAME`、`ls`），而不是让 agent 继续在方言里打转。这类"方言翻译提示"是跨三平台 shell 最有价值的修复建议之一。

---

## 3. 命令自描述：内省 / schema / 机器版 help（P0）

### 为什么
Agent 面对陌生命令时不能"看文档"，只能**调用命令问它自己**。所以 help 必须是机器可读的 API，而不是给人看的散文。

### 好设计
- 统一的自描述入口，返回结构化 schema（参数名、类型、必填、默认值、副作用、示例）：
  ```bash
  mytool describe deploy --format json
  # => {"name":"deploy","params":[{"name":"--env","type":"enum","values":["dev","prod"],"required":true}],
  #     "side_effects":["writes:remote"],"idempotent":true,"examples":[...]}
  ```
- `--help` 同时提供人读版与 `--help --format json` 机器版。
- 内建 `schema` 命令族（类似 Nushell 的 `help commands`、`describe`），让 agent 能 discover 可用命令与值类型。
- 每个命令声明自己的**能力标签**（只读 / 写文件 / 联网 / 需提权），供 agent 做决策。

### 坏设计
```bash
# 坏：help 是一段没有结构、没有示例的文字
$ tool --help
Usage: tool [OPTIONS] COMMAND [ARGS]...
# agent 无法知道 --env 接受哪些值、默认值是什么

# 坏：参数名和人读名不一致，agent 只能靠猜
```

---

## 4. 确定性与可重放：无隐藏 rc 状态（P0）

### 为什么
Agent 需要**重放**一次执行（调试、测试、审计）。如果命令的行为依赖不可见的 `~/.bashrc`、别名、插件、当前目录的历史状态，同一条命令在不同时刻会给出不同结果，复现与回归测试无从谈起。

我们自己的运行环境就是活教材：Niubash 每次调用都是**全新进程**，`cd`、`export`、函数、别名、`~/.niubashrc` 全部不加载。这带来两个后果：
- **优点**：确定性天然有保障——每次调用就是该文件、该环境变量下的纯函数；
- **缺点**：agent 若把 `cd /tmp` 和 `ls` 分成两次调用，第二次根本不在 `/tmp`。

### 好设计
- **默认无隐藏状态**：不自动 source 用户 rc；别名、主题、插件属于交互层，不进入 agent 调用路径。
- 需要状态时**显式声明**：用 `with-env`、`--cwd`、显式 `PATH=... cmd`，或一次性把命令写成自包含脚本。
  ```bash
  # 好：状态写在命令里，可重放
  mytool --cwd /repo build --env NODE_ENV=prod
  ```
- 提供 `--explain` / `--trace`：输出本次执行的"有效输入"（cwd、env diff、解析后的 argv），让 agent 记录可复现的调用快照。
- 避免时间/随机源污染：需要时间戳时支持 `--at <iso8601>`，需要随机时支持 `--seed`。

### 坏设计
```bash
# 坏：依赖交互式别名 ll，agent 调用时别名不存在 → command not found
$ ll -la

# 坏：两步调用隐含"上一步 cd 过"的状态，第二次调用状态丢失
call1: cd /repo/subdir
call2: grep -r "foo" .        # 实际在错误目录执行
```

### 跨平台注意
路径分隔符、大小写敏感性（Windows 不敏感 / Unix 敏感）、行尾（CRLF vs LF）都要在语言层规范化，否则"同一脚本跨平台结果不同"。Niubash 主动统一为 LF + UTF-8 是正确方向。

---

## 5. Token 经济：简洁语法 + 输出预算 / 截断协议（P1）

### 为什么
Agent 的上下文窗口是稀缺资源，输出 token 直接计费。`ls -R` 一个巨型目录、`find /`、无限制的 `grep` 都可能瞬间灌满上下文，把真正重要的信息挤出去，甚至导致 agent 失忆。

### 好设计
- **输出预算协议**：所有可能产生大量输出的命令支持 `--limit N` / `--head N` / `--budget <tokens>`，并在截断时**明确告知**：
  ```json
  {"items":[...],"truncated":true,"returned":100,"total":48213,"hint":"use --cursor 100 or narrow with --filter"}
  ```
  关键：截断必须带 `total` 和 `hint`，让 agent 知道"还有多少、怎么取"。
- **默认精简**：非 TTY 下默认短输出；表格只在 TTY 下渲染。
- 简洁语法降低生成成本：少一层引号、少一个转义，就少一组 token。Nushell 的 raw string（`r#'...'#`）与单引号免转义字符串，直接消除了"引号地狱"里大量转义 token。
  ```nu
  # 好：raw string 无需为 Windows 路径写 \\\\ 
  ^'C:\Program Files\exiftool.exe'
  ```
- 提供 `--quiet` / `--json-short`：只返回 agent 决策所需的最小字段集。

### 坏设计
```bash
# 坏：无预算，一次返回 5 万行，上下文爆炸
$ grep -r "TODO" /              # 没有默认上限

# 坏：截断却不告知，agent 以为看到了全部
$ tool list | head -20          # 没有 "总共 N 条" 的提示

# 坏：引号地狱——生成这些 token 既贵又易错
$ cmd "C:\\Program Files\\My App\\tool.exe" 'it'\''s \"quoted\"'
```

### 跨平台注意
路径里的 `\` 与空格是三平台共同痛点；提供**免转义的路径类型**（如 Nushell 的 `path` 类型、raw string）比让 agent 手动拼转义串更省 token 也更可靠。

---

## 6. Dry-run / Plan-then-Apply（P0，安全关键）

### 为什么
Agent 会犯错，而且错误命令一旦执行就是真实副作用（删文件、改配置、发请求）。给 agent 一条**零副作用的预演通道**，是防止不可逆损坏的关键闸门。

### 好设计
- 所有有副作用的命令支持 `--dry-run`：只输出"将会做什么"的结构化计划，不执行。
  ```bash
  mytool deploy --env prod --dry-run --format json
  # => {"plan":[{"action":"upload","file":"app.zip"},{"action":"restart","service":"api"}],
  #     "reversible":false,"requires_confirmation":true}
  ```
- **Plan-then-Apply** 两段式：`plan` 产出计划对象（含哈希/ID），`apply <plan_id>` 执行该精确计划；执行前校验计划未过期、未被篡改。
- dry-run 走**与真实执行相同的解析/校验路径**，保证"预演过的"和"真正执行的"一致；否则预演没有意义。
- 危险操作默认进入 dry-run，需显式 `--commit` 才真正执行（fail-safe）。

### 坏设计
```bash
# 坏：没有预演，一条 rm -rf 直接把 workspace 清空
$ rm -rf "${UNSET_VAR}/build"   # 变量为空 → 删错路径（真实事故模式）

# 坏：--dry-run 输出和真实执行逻辑不一致，预演说 OK，执行时报错
```

### 跨平台注意
"删除"在三平台语义不同（回收站 vs 直接删除、文件锁占用）。dry-run 计划应明确列出将采用的平台特定动作，让 agent/人类审核。

---

## 7. 幂等与副作用声明（P0）

### 为什么
Agent 的重试是常态（超时、网络抖动、错误恢复）。**非幂等命令 + 自动重试 = 重复扣款/重复创建资源**。所以命令必须声明幂等性，并让 agent 能安全重试。

### 好设计
- 每个命令在 schema 里声明 `idempotent: true|false` 与 `side_effects` 列表（见第 3 节）。
- 写操作支持 **idempotency key**：
  ```bash
  mytool charge --amount 10 --idempotency-key order-123 --format json
  # 重复调用同一 key 返回同一结果，不会二次扣款
  ```
- 命令设计为"期望状态"风格（声明式）而非"增量动作"风格：`set-config key=value` 幂等，`append-config key=value` 不幂等。
- 重试安全的读取命令不产生任何副作用，可放心自动重试。

### 坏设计
```bash
# 坏：每次调用都新建一条记录，agent 重试一次就多一份
$ create_user --name alice      # 无 idempotency key，重试 = 重复用户

# 坏：命令没声明副作用，agent 误以为可安全重试
```

---

## 8. 会话状态显式化：新进程 vs 持久 REPL 的取舍（P1）

### 为什么
这是 agent shell 设计中最核心的架构权衡，必须给出明确结论。

| 方案 | 优点 | 缺点 |
|---|---|---|
| **每次调用新进程**（Niubash 现状） | 天然确定性、无跨调用污染、隔离好、易重放 | 无法承载 `cd`/`export`/函数的跨调用状态；每条命令冷启动 |
| **持久 REPL** | 状态连续、启动快、适合交互 | 隐藏状态导致不可重放；一个 agent 的错误污染后续所有调用；并发共享会串线 |

### 建议结论
> **默认每次调用新进程（无状态），把"状态"作为一等对象显式管理；仅在显式请求时启用会话。**

具体机制：
- 用**显式会话句柄**承载需要的状态：`--session <id>`，会话的 cwd、env、变量都是可见、可查询、可销毁的。
  ```bash
  mytool session create --name build1
  mytool --session build1 cd /repo
  mytool --session build1 run tests      # 状态只在该会话内
  mytool session inspect build1 --format json   # 状态透明可查
  mytool session destroy build1
  ```
- 会话状态**可导出/导入**（快照），使"带状态的调用"也能重放。
- 不提供隐式全局 state：`cd` 不应改变后续独立调用的隐式 cwd。
- token 经济：新进程冷启动成本可接受时优先确定性；对延迟敏感的场景允许复用会话，但必须在输出里声明"本次调用的会话 ID 与状态版本"。

### 坏设计
```bash
# 坏：隐式持久状态，agent 无法知道当前 cwd/env 是什么
call1: cd /repo && export FOO=1
call2: echo $FOO        # 有时在、有时不在，取决于实现
```

---

## 9. 多 Agent 并发下的隔离（P1）

### 为什么
多个 agent（甚至同一 agent 的多个子任务）会同时操作文件系统与 shell 会话。缺乏隔离会导致：临时文件互相覆盖、工作目录互相 `cd`、环境变量串线、资源竞争。

### 好设计
- **每个调用/会话默认独立沙箱视图**：临时目录按调用 ID 隔离（`$TMPDIR/<call-id>/`），由运行时自动清理。
- 工作区写入用**显式路径 + 锁/版本**：提供 `with-lock <resource> do ...`，对共享文件的写操作加文件锁。
- 会话句柄按 agent/任务命名空间隔离：`agentA/build1` 与 `agentB/build1` 互不干扰。
- 共享资源访问声明在 schema 中（`writes: ["/repo/src/**"]`），调度器可据此检测冲突并串行化。
- 输出里带 `call_id` / `session_id`，便于追踪是哪次调用造成的副作用。

### 坏设计
```bash
# 坏：所有 agent 共用 /tmp/build.log，并发写导致内容交错
$ echo "building..." >> /tmp/build.log

# 坏：共享会话，agent A 的 cd 影响 agent B
```

### 跨平台注意
文件锁 API 在三平台差异大（Unix `flock` vs Windows 文件句柄锁）；应由 shell 运行时统一抽象，agent 只看到统一的 `with-lock` 语义。

---

## 10. 需求优先级排序

排序依据：**(a) 是否阻断 agent 的基本正确性；(b) 是否防止不可逆损害；(c) 是否影响 token/上下文可行性；(d) 是否影响可维护与并发规模。**

| 优先级 | 需求 | 理由 | 最低交付形态（MVP） |
|---|---|---|---|
| **P0-1** | 机器可读结构化输出 + 双通道（§1） | 没有它，agent 只能正则猜字段，一切上层可靠性无从谈起 | `--format json` + 关闭非 TTY 噪声 |
| **P0-2** | 可行动的错误信息（§2） | 错误是 agent 的主要纠错信号；静默错误（`$env:NAME`）会直接产出错误结果 | 稳定 error code + `fix` 字段 + 方言翻译提示 |
| **P0-3** | 命令自描述 / schema / 机器 help（§3） | agent 必须能自己 discover 接口，否则无法调用陌生命令 | `describe <cmd> --format json` |
| **P0-4** | 确定性与可重放（§4） | 不可重放就无法测试、无法审计、无法可靠重试 | 默认无 rc、显式 `--cwd`/`with-env`、执行 trace |
| **P0-5** | dry-run / plan-then-apply（§6） | 防止 agent 错误造成不可逆损害，是安全底线 | 所有写命令支持 `--dry-run`，危险操作默认预演 |
| **P0-6** | 幂等与副作用声明（§7） | 自动重试是常态，非幂等 = 重复副作用 | schema 声明 `idempotent` + 写操作 idempotency key |
| **P1-7** | 会话状态显式化（§8） | 影响正确性，但新进程模型已部分规避；属架构决策 | 默认无状态 + 显式 `--session` 句柄 |
| **P1-8** | Token 经济 / 输出预算（§5） | 决定 agent 能否在有限上下文里完成长任务 | `--limit`/`--budget` + 截断时给 `total`/`hint` |
| **P1-9** | 多 agent 并发隔离（§9） | 单 agent 场景不受影响，但规模化必需 | 调用级临时目录隔离 + `with-lock` |
| **P2-10** | 统一跨平台类型与路径语义 | 提升一致性、减少方言 bug，但可增量推进 | 规范化 path/duration/filesize/datetime 类型 |

> 落地顺序建议：先做 P0-1~P0-4（让 agent "看得懂、问得到、可复现"），立刻接 P0-5~P0-6（安全闸门），再补 P1 的会话/预算/隔离。P0 任一项缺失都会让 agent 在真实任务中出现高频率、不可恢复的失败。

---

## 11. 特性规格建议汇总（供规格文档采纳）

作为本专家团最终规格的候选条目，建议纳入：

1. **`--format json|human` 全局输出模式**：结构化值与渲染器分离；非 TTY 默认 json。
2. **结构化错误协议**：`{code, message, fix[], span, data}`；shell 自带方言修复建议库。
3. **`describe <cmd> --format json` 自描述**：参数 schema + 副作用 + 幂等性 + 示例。
4. **显式状态模型**：默认无隐藏 rc；`--cwd`、`with-env`、`--session <id>` 承载显式状态；会话可快照/重放。
5. **执行 trace / `--explain`**：输出有效 argv、cwd、env diff，支持 `--seed` / `--at`。
6. **`--dry-run` + plan/apply 两段式**：预演与真实执行共享校验路径；危险操作默认预演。
7. **idempotency key + 期望状态命令风格**：写操作可安全重试。
8. **输出预算协议**：`--limit`/`--budget`，截断返回 `total` 与 `hint`。
9. **免转义的字符串/路径类型**：raw string、typed `path`（借鉴 Nushell），消灭引号地狱并省 token。
10. **并发隔离原语**：调用级沙箱 temp、`with-lock`、会话命名空间。
11. **统一的跨平台类型系统**：path / duration / filesize / datetime 规范化，屏蔽 `dir` vs `ls` 差异。

---

## 12. 参考与证据来源

- Nushell 官方文档 — Working with Strings（多种免转义字符串、`^cmd` 执行外部命令）：[https://www.nushell.sh/book/working_with_strings.html](https://www.nushell.sh/book/working_with_strings.html)
- Nushell 官方文档 — Data Formats（结构化值 → JSON/CSV/MessagePack、类型转换警告）：[https://www.nushell.sh/book/data_formats.html](https://www.nushell.sh/book/data_formats.html)
- Nushell 官方文档 — Stdout, Stderr, and Exit Codes（`complete` 返回 `{stdout, stderr, exit_code}` 记录、pipefail、`LAST_EXIT_CODE`、跨平台 null device）：[https://www.nushell.sh/book/stdout_stderr_exit_codes.html](https://www.nushell.sh/book/stdout_stderr_exit_codes.html)
- Niubash 1.5.0 环境实测（本会话内置指南）：`$env:NAME` 静默错误、每次调用新进程、`~niubashrc` 不加载、跨平台路径/行尾统一、命令失败不默认中止等真实陷阱。
- clig.dev（命令行界面最佳实践）：本次网络抓取失败，未作为证据使用，仅作背景参考。
