# Agent 时代 Shell 的语言学与语义设计原则（PLT 视角）

> 作者：plt-semanticist-v2（编程语言理论 / 语法语义设计）
> 日期：2026-11-30
> 立场：本报告从 PLT（Programming Language Theory）角度回答"agent 时代的 shell 应是什么样的语言"。
> 硬性约束：必须跨平台（Windows / macOS / Linux）。
>
> **证据约定**：标注【事实】的陈述可由本文末尾列出的官方一手资料核对；标注【判断】的是本报告的设计评价（观点），不冒充事实。所有引用的官方文档链接以 Markdown 行内链接给出。

---

## 0. 执行摘要（先看结论）

**核心论点**：agent 时代 shell 的第一性原理不是"更好用的交互式命令行"，而是**"可被机器可靠生成、静态验证、结构化消费的进程编排语言"**。人类用户可以容忍（甚至喜欢）上下文相关的简写、隐式转换和丰富特例；LLM 不行——LLM 每次生成都重新"猜"语义，隐式状态（IFS、作用域、选项、当前目录、模式判定）和隐式转换是幻觉与注入 Bug 的温床。

由此得到一句话规格建议：

> **静态可解析 + 结构化值管道 + 无隐式展开 + 错误即值 + 显式副作用 + 命名空间模块 + 受限元编程，且三平台语义一致。**

本报告给出 **12 条设计原则**（§3），每条按"主张 / 理由 / 反方观点 / 代价"四段展开；§2 先对 7 类现有实现做语义选择与评价；§4 讨论 agent 特有的验收视角与优先级排序。

与 Nushell、Elvish、Oils/YSH、PowerShell、xonsh 逐一对照后的总判断【判断】：**没有现成实现同时满足全部要求**，但**Nushell 的结构化管道 + 静态解析**和 **Elvish 的错误即值 + 显式展开**是两个最接近的基因；建议的新语言应取 Nushell 的值模型、Elvish 的异常/展开语义、fish 的"设置时切分"直觉，并显式拒绝 xonsh 的上下文相关模式判定与 zsh 的展开标志迷宫。

---

## 1. 分析框架：为什么"agent 时代"改变了语言设计的评价函数

传统 shell 设计的隐含用户是**终端前的人 + 键盘**。其优化目标（来自 1970 年代至今的演化）是：

- 打字少（缩写、简写、隐式默认值）；
- 交互反馈快（history expansion、别名、补全）；
- 与既有工具链字节兼容（一切皆文本流）。

【事实】GNU Bash 手册把 shell 定义成"宏处理器（macro processor）+ 命令解释器"，其执行流程明确包含：读取输入 → 按引用规则拆成单词与操作符（此处做别名展开）→ 解析成命令 → **执行多种展开（其中"单词分割"与"文件名展开"是独立步骤）** → 重定向 → 执行 → 收集退出码（[Bash Reference Manual, §3.1.1](https://www.gnu.org/software/bash/manual/bash.html#Shell-Operation)）。这套流程是为人手输入优化的历史产物。

agent 时代的用户是**生成代码的 LLM + 沙箱执行器**。评价函数变为：

| 维度 | 人类用户时代 | agent 时代 | 对语言设计的要求 |
|---|---|---|---|
| 谁写语法 | 人（可记忆大量特例） | LLM（每次重新推断） | 低歧义、少特例、正交 |
| 状态来源 | 人知道自己的 cwd/IFS/选项 | 状态在多次工具调用间漂移 | 语义局部化、显式化、无隐藏状态 |
| 数据消费 | 人眼看文本 | 程序解析输出 | 结构化值优先，文本为退化情形 |
| 错误处理 | 人看 stderr 自行恢复 | agent 必须自动恢复 | 错误是一等值、可模式匹配、可静态检查 |
| 副作用 | 人负责判断 | 自主执行，需护栏 | 副作用显式标注、可 dry-run、可审计 |
| 验证时机 | 运行出错再说 | 生成后应先验证 | 解析/求值分离，支持"先检查后执行" |
| 可移植性 | 常假定 Unix | 三平台硬约束 | 语义层统一，而非移植层打补丁 |

【判断】这张表是后文所有原则的论据来源：**当"生成可靠性"取代"打字效率"成为首要目标，很多 POSIX 时代的"便利特性"会从优点变成负债。**

---

## 2. 现有实现的语义选择对比与评价

### 2.1 总览矩阵

【事实】下表各行基于官方文档核对；"评价"列是【判断】。

| 语言 | 值模型 | 展开/引用语义 | 错误模型 | 解析时机 | 模块化 | 跨平台 | 本报告评价（一句话） |
|---|---|---|---|---|---|---|---|
| **bash 5.3** | 一切皆字符串（数组是字符串列表） | 多阶段展开：参数→命令→算术→**词分割**→**glob**→引号移除；4 种引用机制 | 8 位退出码 + 非结构化 stderr；`pipefail` 默认关闭 | 逐行读、边解析边执行（含别名展开） | `source` 文本包含，无命名空间 | 有 Windows port 但语义 POSIX 偏向 | 生态最强、语义最危险；agent 生成 bash 的 bug 率与语料量同样惊人 |
| **zsh** | 字符串 + 数组/关联数组 | 展开顺序更长：**history expansion 在双引号内也生效**；默认**不做词分割**（`SH_WORD_SPLIT` 可开），有 `${=spec}`/`${~spec}` 开关与大量参数展开标志 | 同 bash + glob qualifier | 交互特性深度嵌入解析 | 函数/autoload，无真正模块系统 | 类 Unix 为主 | 表达能力巅峰、可预测性谷底；展开标志与 glob 限定符近似"文本宏"，agent 难以可靠生成 |
| **fish 4.9.3** | 变量即列表（**set 时切分**，非展开时） | 双引号内变量恒为**一个参数**（多元素用空格/path 用冒号连接）；glob 无匹配则命令不执行（failglob 式）；`and`/`or` 惰性 | `$status` + stderr | `end` 终止的统一块语法 | autoload 函数 + universal variables | 类 Unix 为主（有实验性 Windows 支持） | 语义比 bash 干净得多，"设置时切分"是关键创新；但仍是文本流模型 |
| **Nushell** | 结构化：int/float/string/bool/datetime/duration/filesize/range/binary/list/**record**/**table**/closure/cell-path/block/null/any/semver | **无词分割**；`>` 是比较运算符而非重定向（重定向用 `save`/`o>`）；外部命令用 `^` 前缀 | 类型化错误、自定义错误命令 | **两阶段：先解析整个源码，再求值**；明确不支持 `eval` | modules + overlays | 三平台一等（内建 `http get`、原生 JSON、跨平台 `ls` 等） | 值模型与静态解析最贴近 agent 需求；代价是丢失动态生成代码能力与部分 POSIX 习惯 |
| **Elvish** | string/number（精确整数/有理数 vs IEEE754 浮点）/list/map/nil/bool/**exception 即值**/file/function | **双引号不插值**，靠并置（compounding）拼接；显式 `@` 展开列表；wildcard 有 modifier（`nomatch-ok`/`match-hidden`/`type:`） | **异常是一等值**：`?()` 捕获为 pseudo-map，带 `reason.type`（fail/flow/pipeline/external-cmd/*） | 代码单元执行前**静态检查变量**（不存在即 compilation error） | namespace + `use` 模块，含循环依赖处理 | 主要类 Unix（Go 实现，可移植性尚可） | "错误即值 + 静态名字检查"是 agent 友好的典范；多值表达式语义强大但增加学习/生成难度 |
| **Oils（OSH + YSH）** | OSH 兼容 shell；YSH 引入 Dict/List 等结构值与 `=` 表达式 | OSH 严格化（未定义变量直接 fatal：`echo "hello $oops" → fatal: Undefined variable 'oops'`）；YSH 提供结构化读取（`json read < x.json; = _reply (Dict) {...}`） | OSH 严格错误；YSH 有结构化错误处理 | 解释执行，偏严格 | YSH 有模块机制 | 类 Unix 为主 | 战略最务实："兼容升级路径"而非革命；可作为新语言的分阶段采用模板 |
| **PowerShell 7.x** | .NET 对象为管道一等公民 | 变量可含任意对象；`$null` 与 AutomationNull（空枚举）语义分裂 | 异常 + 错误流（非终止/终止错误并存） | 解释执行 | 模块 + 作用域链（父作用域变量会"bleed"） | 三平台一等 | 对象管道思想正确；但 `$null` 语义陷阱（见 §2.3）是反面教材 |
| **xonsh** | 完整 Python 对象 | `$()` 捕获 stdout 为字符串；`!()` 返回 `CommandPipeline`（returncode/pid/stdout/stderr）；`$PATH` 是 EnvPath 列表；字符串前缀 r/f/p | Python 异常 + `XonshCalledProcessError` | **模式判定依赖运行时名字是否定义** | Python 模块生态 | 三平台（含 Android） | 复用 Python 生态是巨大优势；但"定义变量就改变解析模式"是 agent 可靠性的噩梦 |

### 2.2 关键语义分歧点逐项点评

#### （1）字符串一切 vs 结构化类型

【事实】Nushell 官方文档明确：传统 shell "用文本通信"，而 Nu "扩展为其他类型的数据"，并给出完整类型表与类型标注（如 `let x: int = 42`、`record<x: float, y: float>`），还说明 **table 内部就是 list of records**（[Types of Data](https://www.nushell.sh/book/types_of_data.html)）。
【事实】PowerShell 管道传递 .NET 对象而非文本；Elvish 有真正的 list/map/number 类型；YSH 有 Dict 与 `json read`（[oils.pub](https://oils.pub/)）。
【判断】这是 agent 时代**最重要的分水岭**。LLM 生成的 `curl ... | jq '.[] | {login, contributions}'` 依赖两个外部工具的 flags 与 JSON 路径语法；而 `http get ... | select login contributions` 的类型在解析期即可校验。对 agent 而言，"少一次 regex 解析"就是少一类幻觉。

#### （2）词分割、glob 与变量展开

【事实】Bash 手册把 Word Splitting（§3.5.7）与 Filename Expansion（§3.5.8）列为**独立展开阶段**；`[[ ... ]]` 内的词则**不**做词分割与文件名展开（[Bash Manual](https://www.gnu.org/software/bash/manual/bash.html)）。
【事实】zsh 的展开顺序文档显示：history expansion 在双引号内也生效（单引号内不生效），参数展开有 `${=spec}`（强制按 IFS 分割）和 `${~spec}`（把结果当 pattern）等开关，还有一长串参数展开标志（`f` 按换行切、`z` 按 shell 解析切、`q` 加引号、`P` 间接引用……）（[zsh Expansion](https://zsh.sourceforge.io/Doc/Release/Expansion.html)）。
【事实】fish 的变量是列表，**在 `set` 时切分**，双引号内变量恒为一个参数；glob 无匹配默认导致命令不执行（[fish language](https://fishshell.com/docs/current/language.html)）。
【事实】Nushell 无词分割；Elvish 双引号不插值、用并置拼接，glob 无匹配默认抛错（[Nushell Thinking in Nu](https://www.nushell.sh/book/thinking_in_nu.html)、[Elvish Language specification](https://elv.sh/ref/language.html)）。
【判断】**词分割是 shell 最大的语义原罪**：它让 `$var` 的"参数个数"依赖于变量内容与 IFS，是命令注入与"空变量导致参数消失"类 bug 的根源，也是 LLM 最难稳定生成的那类代码。fish 的"设置时切分"和 Nu/Elvish 的"展开不改变值个数"是正确方向。

#### （3）错误模型：退出码 vs 错误即值

【事实】Bash 退出码被限制为 8 位（最大 255），pipeline 的退出码默认是最后一个命令的（除非开 `pipefail`）（[Bash Manual](https://www.gnu.org/software/bash/manual/bash.html)）。
【事实】Elvish 把异常实现为 pseudo-map：`?(fail foo)[reason]` 得到 `[&content=foo &type=fail]`，外部命令失败的类型为 `external-cmd/exited` 且带 `exit-status`/`pid`/`cmd-name` 字段；`$ok` 表示无异常（[Elvish spec §4.8](https://elv.sh/ref/language.html)）。
【事实】PowerShell 中 `$null` 有惊人的上下文依赖：`$null * 5` 为 `$null`，但 `5 * $null` 为 `0`（**顺序决定结果**）；`$null -eq $value` 与 `$value -ne $null` 可以同时为假（当 `$value = @($null)`）；访问 `$null.Some.Fake.Property` 返回 `$null` 但调用方法会抛异常（[Microsoft Learn: Everything about $null](https://learn.microsoft.com/en-us/powershell/scripting/learn/deep-dives/everything-about-null?view=powershell-7.4)）。
【判断】"退出码 + stderr"对 agent 是**信息地狱**：stderr 是非结构化文本，退出码丢失上下文。Elvish 的"异常即带字段的值"是正确原型；PowerShell 的 `$null` 混乱则说明**隐式转换 + 多态比较**会制造无法静态推理的陷阱。

#### （4）解析/求值分离与元编程

【事实】Nushell 文档明确：解析整个源码（阶段 1）后再求值整个源码（阶段 2），因此**不支持 `eval`**，`source` 的文件必须在使用前已存在，变量路径必须是 parse-time 常量；换来的收益是准确报错、语义分析、IDE、类型系统、模块系统、补全、高亮、调试/性能分析（[Thinking in Nu — Think of Nushell as a Compiled Language](https://www.nushell.sh/book/thinking_in_nu.html)）。
【事实】Elvish 在执行前静态解析并报告"variable $x not found"为 compilation error（[Elvish spec §5.2](https://elv.sh/ref/language.html)）。
【判断】对 agent 而言，"生成后先静态检查再执行"是必须能力（可在工具调用之间插入 `check` 步骤）。但完全放弃动态代码生成也有代价——许多 shell 工作流依赖"生成脚本再 source"。**建议：默认静态，逃生口显式标注并受 capability 限制。**

#### （5）xonsh 的模式歧义——反面教材

【事实】xonsh 教程原文：对于只含一个表达式语句的行，若所有名字在当前变量中都找不到，xonsh 才尝试按子进程命令解析；示例演示 `ls -l` 在定义 `ls = 44; l = 2` 后变成算术式返回 `42`，删除变量后又变回列目录；官方称判定"以最安全的方式进行，出错则倾向 Python 模式"（[xonsh Tutorial — Python-mode vs Subprocess-mode](https://xon.sh/tutorial.html)）。
【判断】这是**"语义依赖运行时状态"**的典型：同一段文本在不同会话状态下含义不同。人类尚且困惑，LLM 更无法从代码文本推断行为。新语言必须保证**语法含义只由源码 + 显式导入决定**，不得由"某个名字是否已定义"决定。

---

## 3. 设计原则清单（12 条，每条含主张 / 理由 / 反方观点 / 代价）

### 原则 1：结构化值是一等公民，字符串只是众多值类型之一

- **主张**：管道传递类型化值（bool/int/float/string/list/record/table/duration/path/…），外部进程的字节流只是需要显式 `to text` / `from json` 转换的一种边界情况。记录与表格必须内建，而非库类型。
- **理由**：【事实】Nu 把 table 实现为 list of records 并内建完整类型系统与类型标注（[来源](https://www.nushell.sh/book/types_of_data.html)）；PowerShell、Elvish、YSH 亦走结构化路线。【判断】agent 消费结构化输出不需要 regex/文本解析，显著降低"把人类格式文本误当数据"的幻觉；也便于静态类型检查生成结果。
- **反方观点**：Unix "一切皆文本"让 `grep|sed|awk` 可任意组合，任意外部工具天然可接入；结构化管道必须为每个工具写适配器，历史上多次尝试（如 PowerShell）都没能取代文本工具链。
- **代价**：需要详尽的边界转换协议（外部命令 stdout 如何解析成值：自动 JSON 探测？schema 声明？）；类型系统变复杂；跨平台命令行为差异会被结构化放大（例如 `ls` 输出格式在三平台的差异需内建命令抹平）。

### 原则 2：渐进类型系统：默认推断、可选标注、结构类型、无静态类型税

- **主张**：采用渐进类型（gradual typing）：不写标注也能跑（`any` 兜底），但可在函数签名/变量声明处写类型；record 采用结构类型（按字段名/类型匹配，而非名义类型）；提供 `describe` / `check` 类内省命令。
- **理由**：【事实】Nu 的类型标注 `let x: int = 42` 与 `record<x: float, y: float>`、类型别名、`describe`（[来源](https://www.nushell.sh/book/types_of_data.html)）已验证该模式可用。【判断】agent 生成代码时，类型标注是"给自己的断言"，能在执行前被校验器检查，等价于免费的单元测试。
- **反方观点**：完全动态（bash/YSH 的 Dict 风格）写小脚本更快；渐进类型的"any 边界"仍可能藏 bug；类型错误提示若写得差，反而增加 agent 的调试轮次。
- **代价**：实现成本高（类型推断 + 结构子类型 + 错误信息质量）；需为外部世界定义 `any` 与窄化规则；类型系统越复杂，LLM 越可能生成不合法标注——必须把常用类型控制在极小的核心集。

### 原则 3：取消隐式词分割与隐式 glob：展开不得改变值的个数

- **主张**：`$x` 恒等于一个值；要把字符串拆成多值必须调用显式函数（`split`）；glob 必须是显式语法（如 `glob(...)` 或专用符号），且未匹配时的行为（报错 vs 空列表）由调用点显式指定，不得由 IFS 或 shell 选项决定。
- **理由**：【事实】bash 的词分割/glob 是独立展开阶段（[来源](https://www.gnu.org/software/bash/manual/bash.html#Shell-Operation)）；fish 通过"set 时切分"消除它；Nu/Elvish 无词分割；Elvish glob 默认无匹配即抛错并可用 `[nomatch-ok]` 修饰（[来源](https://elv.sh/ref/language.html)）。【判断】LLM 在生成 `"$var"` vs `$var` vs `${var[@]}` 时极易混淆；无隐式分割让生成代码"所见即所得"。
- **反方观点**：`for f in $files` 这类 POSIX 惯用法很顺手；取消后每次拆分都要写显式调用，人类用户可能抱怨啰嗦。
- **代价**：破坏与 POSIX 脚本的语义兼容（可靠兼容层/迁移工具缓解）；需要设计紧凑的内建拆分/glob 语法以补偿冗长。

### 原则 4：引用与展开局部、显式、单调；禁止上下文相关的语义切换

- **主张**：一套引用规则走遍语言；插值只在明确的插值字符串（如 `$"..."`、`f"..."`）内发生；变量展开结果的类型/个数不随内容变化；**不得出现"名字是否定义"影响语法解析的情况**；history expansion 等交互特性不进入脚本语义。
- **理由**：【事实】zsh 中 history expansion 在双引号内仍生效、需 `'...'` 或 `\!` 抑制（[来源](https://zsh.sourceforge.io/Doc/Release/Expansion.html)）；xonsh 的定义变量改变解析模式（[来源](https://xon.sh/tutorial.html)）；Elvish 双引号不插值、需并置拼接（[来源](https://elv.sh/ref/language.html)）。【判断】"局部性"让 LLM 只看当前 token 流就能推断语义，是降低生成错误率的关键。
- **反方观点**：上下文敏感语法是自然语言式便利（省略、按语境解释），成熟用户已形成肌肉记忆；完全显式会让交互式输入变慢。
- **代价**：需要良好的插值语法与字符串模板补偿人机工效；要放弃 history expansion 等传统交互便利（可放到 REPL 层，明确不属于语言语义）。

### 原则 5：解析与求值两阶段分离，提供"先验证后执行"

- **主张**：语言实现必须先完整解析（含类型/名字静态检查）再求值；提供 `check <file>` 子命令；模块路径与 `include` 目标在解析期确定；默认不提供通用 `eval`。
- **理由**：【事实】Nu 的两阶段设计直接带来准确报错、IDE、补全、类型系统与模块系统（[来源](https://www.nushell.sh/book/thinking_in_nu.html)）；Elvish 的未定义变量在执行前即 compilation error（[来源](https://elv.sh/ref/language.html)）。【判断】agent 工作流是"生成 → 校验 → 执行 → 观察 → 修复"，静态检查是可插入的低成本质量闸门。
- **反方观点**：shell 的传统用法包括"拼出脚本再 source"、动态加载插件、`eval` 生成代码；完全禁止会损失表达力（Nu 已证实这个限制真实存在）。
- **代价**：需要设计受限的动态执行逃生口（如 `eval-const` 只接受 parse-time 常量，或 capability-gated 的 `eval`）；所有依赖文件必须在解析期可得，影响某些动态工作流。

### 原则 6：纯函数式求值核心 + 受控副作用（effect 显式）

- **主张**：表达式语言本身引用透明（纯函数、不可变值、闭包）；所有 I/O、进程创建、文件写、网络请求通过显式命令/函数进行，最好在其签名上标注 effect（如 `fn f: IO ...`）；提供 `dry-run` / effect budget（本次执行最多写 N 个文件）等 agent 侧护栏接口。
- **理由**：【事实】Nu 中 `echo` 返回值、`print` 才产生显示副作用、`save` 才写文件，变量默认不可变、环境有作用域（[来源](https://www.nushell.sh/book/thinking_in_nu.html)）；Elvish 的函数通过值通道输出、异常捕获是纯表达式（[来源](https://elv.sh/ref/language.html)）。【判断】agent 自主运行时，"这段代码会做什么"必须能从签名看出，不能靠通读函数体推断；纯核心也便于做优化与重放。
- **反方观点**：shell 的本质就是编排副作用进程；强制纯核心增加心智负担，且 effect 类型系统是重型机制（见 Haskell/Eff/Koka）。
- **代价**：effect 标注与检查器的实现成本；需要把外部命令都映射成"有 IO effect 的函数"，可能引入样板代码；纯核心可能鼓励过度抽象。

### 原则 7：错误即值 + 结构化诊断，拒绝"退出码 + stderr"作为唯一错误通道

- **主张**：每个失败的命令产生可匹配的错误值（带 kind/source/reason/context 字段），支持 `try/catch`、错误传播默认值语义（类似 `?` 运算符）与静态"错误处理遗漏"警告；退出码仅作为与外部进程互操作的边界表示。
- **理由**：【事实】Elvish 把异常做成 pseudo-map，`?(cmd)` 返回带 `reason.type` 的值（[来源](https://elv.sh/ref/language.html)）；Nu 有 typed errors 与自定义错误命令的文档章节（[Nushell book 目录](https://www.nushell.sh/book/thinking_in_nu.html)）；bash 只有 8 位退出码且 pipeline 默认只看最后一个命令，需显式开 `pipefail`（[来源](https://www.gnu.org/software/bash/manual/bash.html)）。【判断】agent 需要"读错误 → 改代码 → 重试"闭环，结构化错误是自动修复的前提。
- **反方观点**：错误即值可能导致错误被随手忽略（Go 社区长期争论）；异常语法更短；大量错误类型会拖慢小脚本编写。
- **代价**：必须设计精简的核心错误分类（建议不超过一打 kind）；需要静态检查防止静默吞错；外部命令的错误需自动包装成统一结构。

### 原则 8：命名空间与显式导入模块，禁止隐式全局状态

- **主张**：变量/函数默认词法作用域；跨文件复用只能经 `import`/`use`；模块有显式导出表与相对路径解析；环境变量与语言变量分属不同命名空间（如 Elvish 的 `$E:PATH`）；禁止父作用域变量"泄漏"进函数。
- **理由**：【事实】bash 的 `source` 是文本包含，无命名空间；PowerShell 文档中父作用域变量会 bleed 进函数，导致 `$result` 未被赋值时读到旧值（[来源](https://learn.microsoft.com/en-us/powershell/scripting/learn/deep-dives/everything-about-null?view=powershell-7.4)）；Elvish 有 namespace + `use` 与循环依赖处理，Nushell 有 modules + overlays，fish 有 autoload（[来源](https://elv.sh/ref/language.html)）。【判断】agent 在多工具调用之间执行代码片段，隐式全局状态是跨调用污染的主要通道；显式导入让依赖关系可静态分析。
- **反方观点**：shell 脚本多为几十行的短程序，模块系统显得笨重；`source` 的简单性也是优点。
- **代价**：需要包/路径解析规范与三平台一致的模块发现机制；短脚本要写 import 头，略增样板代码。

### 原则 9：语法正交、低歧义、少特例——把"LLM 生成友好"作为一等设计目标

- **主张**：一个符号一个含义（例如比较运算符与重定向运算符不得同形）；保留字在所有位置一致识别；控制流用统一的 `end`/`}` 风格；禁止选项开关改变语法；所有交互-only 特性（history expansion、别名）不进入语言文法。提供一个机器可读的正式文法与 100+ 个 golden 测试样例供生成模型参考。
- **理由**：【事实】Nu 中 `>` 始终是比较运算符、解析错误会提示 Nushell 替代写法（[来源](https://www.nushell.sh/book/thinking_in_nu.html)）；fish 用统一 `end` 终止块、把行为变更放到显式 feature flag 后（[来源](https://fishshell.com/docs/current/language.html)）；反例是 zsh 的参数展开标志与 xonsh 的模式判定（[来源](https://zsh.sourceforge.io/Doc/Release/Expansion.html)、[来源](https://xon.sh/tutorial.html)）。【判断】LLM 的生成质量与语法熵负相关；正交语法让"从样例泛化"更可靠。
- **反方观点**：完全正交会失去简写（如 `&&`、`$|` 等糖）；与 POSIX 不兼容意味着没有现成语料可直接迁移，模型需要 few-shot 示例。
- **代价**：必须提供迁移工具/兼容模式与高质量 few-shot 文档；放弃部分人机工效；需要长期维护正式文法与一致性测试。

### 原则 10：元编程受限、卫生、可静态展开；无约束 `eval` 不入核心

- **主张**：核心语言不提供字符串 `eval`；元编程只保留编译期常量折叠、类型别名、宏/模板等**在解析期完全展开**的机制，且宏必须卫生（hygienic，不意外捕获用户变量）；任何动态代码执行必须显式标注并经 capability 授权。
- **理由**：【事实】Nu 明确因静态解析而不支持 `eval`（[来源](https://www.nushell.sh/book/thinking_in_nu.html)）；zsh 的 `${(e)}`（二次求值）、`${(P)}`（间接变量）、glob qualifier 内的替换构成事实上的"字符串到代码"通道（[来源](https://zsh.sourceforge.io/Doc/Release/Expansion.html)）；Elvish 有 eval 但其局部命名空间是静态检查的（[来源](https://elv.sh/ref/language.html)）。【判断】agent 生成的代码若包含字符串求值，等于把注入面从"数据"扩大到"代码"，是安全与可靠性的双重灾难。
- **反方观点**：宏是 DSL 扩展的杀手锏（Racket/Rust/xonsh 的 xontrib）；没有元编程能力，语言难以演化出领域方言。
- **代价**：扩展能力受限；需要用"编译期函数 + 类型别名 + 插件协议"替代宏；插件生态建设成本更高。

### 原则 11：跨平台是语义约束，而非事后移植层

- **主张**：路径、环境变量名映射、进程启动/退出、信号、文本编码（UTF-8 强制）、时间/时长/文件大小单位、glob 分隔符等必须在**语言语义层**定义三平台统一行为；平台差异只允许通过显式 `platform` 模块或 capability 暴露。
- **理由**：【事实】Nu 提供跨平台内建命令（`http get`、原生 JSON、`save`、跨平台 `ls`，官方明说无需 `curl`/`jq`）（[Thinking in Nu](https://www.nushell.sh/book/thinking_in_nu.html)）；PowerShell 三平台一等；xonsh 文档标题即声明支持 Linux/macOS/Windows/Android（[来源](https://xon.sh/tutorial.html)）；bash 虽有 Windows port，但手册的展开语义与工具生态仍以 POSIX 为中心。【判断】"同一段 agent 生成脚本在三平台行为一致"是可靠性的硬前提；把差异推给平台适配层会导致 agent 在 CI 与本机看到不同结果。
- **反方观点**：统一抽象会遮蔽平台原生能力（Windows 注册表、macOS plist、POSIX fd 语义）；过度抽象可能"最小公分母"化，丢失强大特性。
- **代价**：必须自建跨平台内建库（路径、进程、JSON、HTTP、文件元数据），工程量大；需定义清晰的 escape hatch 让高级用户访问平台能力。

### 原则 12：为 agent 提供"可执行契约"：确定性输出、机器可读诊断、副作用预算

- **主张**：语言/runtime 提供三个 agent 专用接口：① `check`（静态验证，零副作用）；② 结构化的诊断/错误 JSON 输出（含源码位置与修复建议）；③ 副作用声明与预算（本次执行允许的文件写/网络/进程数上限，超限即中止并给出结构化错误）。
- **理由**：【判断】这是前 11 条原则的"最后一公里"：即使语言再干净，agent 仍需要**在执行前验证、在执行中限权、在失败后得到可消费的错误**。Nu 的静态解析（check 的基础）、Elvish 的结构化异常（诊断的基础）、原则 6 的 effect 标注（预算的基础）已经分别提供了三块拼图，但它们从未被明确打包成"面向 agent 的契约"。
- **反方观点**：这些是运行时/工具链职责，不该塞进语言规范；副作用预算可能被误当作安全沙箱（它不是，真正的隔离仍需 OS 层）。
- **代价**：runtime 需额外实现验证器与限流钩子；需要定义诊断格式规范；文档需明确"预算 ≠ 安全边界"。

---

## 4. Agent 时代的特殊验收视角

### 4.1 为什么"LLM 生成友好"可以形式化

【判断】"生成友好"可拆成三个可测量的语言属性：

1. **局部确定性（local determinism）**：任一 token 的含义只依赖其语法上下文，不依赖运行时状态（原则 4、5、8）。
2. **语法熵低（low grammatical entropy）**：产生合法程序的条件概率高；正交语法 + 少特例直接降低分支数（原则 9）。
3. **错误可恢复（recoverability）**：错误携带足够结构化信息让模型在下一轮修正（原则 7、12）。

建议的验收方法：用同一批任务（100+ 个真实脚本）让 LLM 用目标语言与 bash 各生成一遍，对比"首次执行通过率""修复轮次""静态检查拦截率"。这是可操作的 eval，而非主观感受。

### 4.2 优先级排序建议

【判断】若资源有限，建议按以下顺序落地：

| 优先级 | 原则 | 理由 |
|---|---|---|
| P0 | 1、3、4、9 | 值模型 + 无隐式展开 + 语法正交：决定生成正确率的地基，后期最难改 |
| P1 | 5、7、12 | 静态检查 + 结构化错误 + agent 契约：形成"生成→校验→执行→修复"闭环 |
| P2 | 2、6、8 | 类型、effect、模块：中型工程，提升可维护性与安全性 |
| P3 | 10、11 | 元编程限制与跨平台库：生态与长期演进（但跨平台必须从架构第一天考虑，不能真的排到最后） |

### 4.3 与传统 shell 的兼容策略

【判断】建议借鉴 Oils 的双层策略（【事实】Oils 官网自述为"从 bash 到更好语言和运行时的升级路径"，OSH 跑旧脚本、YSH 是新语言，二者在同一 2MB 二进制中，[来源](https://oils.pub/)）：

- **兼容层**（类 OSH）：严格化 bash 子集（未定义变量即报错、默认 `pipefail`、默认 `failglob`），用于迁移存量脚本；
- **主语言**（类 YSH/Nu）：完整实现上述 12 条原则；
- 两者共享值模型与运行时，但**明确区分语义模式**，绝不让模式判定像 xonsh 那样依赖运行时名字。

---

## 5. 结论

【判断】agent 时代的 shell 不应是"更好用的 bash"，而应是**"面向机器生成的可验证进程编排语言"**。本报告的核心主张是：**结构化值 + 无隐式展开 + 静态可解析 + 错误即值 + 显式副作用 + 命名空间模块 + 受限元编程 + 三平台统一语义**。七个现有实现各占了其中一块，但无一全集；Nushell 证明结构化与静态解析可行，Elvish 证明错误即值与显式展开可行，fish 证明"设置时切分"可行，PowerShell 与 xonsh 用惨痛细节展示了隐式转换与上下文相关语法的代价。建议新语言站在这些肩膀上，把"LLM 一次生成正确"作为第一设计目标，并在此基础上保留一条严格的兼容迁移路径。

---

## 参考来源（官方一手资料）

1. GNU Bash Reference Manual (v5.3) — <https://www.gnu.org/software/bash/manual/bash.html>（Shell Operation §3.1.1、Quoting §3.1.2、Shell Expansions §3.5、Pipelines §3.2.3、Exit Status §3.7.5）
2. Zsh Manual, Chapter 14: Expansion — <https://zsh.sourceforge.io/Doc/Release/Expansion.html>
3. fish-shell 4.9.3 documentation: The fish language — <https://fishshell.com/docs/current/language.html>
4. Nushell Book: Thinking in Nu — <https://www.nushell.sh/book/thinking_in_nu.html>
5. Nushell Book: Types of Data — <https://www.nushell.sh/book/types_of_data.html>
6. Elvish Shell: Language specification — <https://elv.sh/ref/language.html>
7. Oils 官网（OSH/YSH 定位、严格未定义变量、JSON/Dict 示例） — <https://oils.pub/>
8. Microsoft Learn: Everything you wanted to know about $null — <https://learn.microsoft.com/en-us/powershell/scripting/learn/deep-dives/everything-about-null?view=powershell-7.4>
9. xonsh 0.25.0 Tutorial（Python-mode vs Subprocess-mode、$()、!()、$PATH） — <https://xon.sh/tutorial.html>
