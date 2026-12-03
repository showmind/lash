# Niubash 实测评估与 POSIX 兼容路线的 agent 痛点

> 作者：niubash-compat-analyst-v2（shell-lang-design-council 成员）
> 版本：初稿，2026-11-30
> 探针环境：`E:\nocodingworks`，Niubash 1.5.0 / rubash git 29bbf52481c3 / WinuxCmd 1.2.1，主机 Windows 10 (19045/26300) x86_64
>
> **标注约定**：`【实测】`＝本机 `niu -c` 或 `niu script.sh` 真实执行所得；`【文档】`＝本机 Niubash 安装目录 `README.md` 声明（未逐条复现）；`【推断】`＝基于实测/常见工程经验的论证，非本机验证。

---

## 0. 一句话结论

Niubash 走的是一条**「保留旧语言（Bash 5.3 语义）＋ 原生工具链（WinuxCmd）＋ 翻译/诊断层（preflight + hint）＋ 非交互确定性」**的兼容过渡路线。实测证明它把"agent 在 Windows 上写 Bash 却跑不动"这一类痛点解决得相当彻底；但它**没有、也无法消除 shell 语言本身的固有缺陷**（静默空变量、文本管道脆弱、引号地狱、rc/别名不确定性）——这些是"兼容旧语言"必须继承的原罪。**因此它是优秀的过渡策略与 agent 运行时，却不是 agent 时代 shell 语言的终点答案。**

---

## 1. 实测环境与方法

### 1.1 身份与架构指纹【实测】

```
$ echo "$BASH_VERSION"       -> 5.3.20(1)-release
$ echo "$SHELL"              -> C:/Users/patvice/AppData/Local/Programs/Niubash/niu.exe
$ uname -a                   -> MSYS_NT-10.0-26300 LAB3 10.0-26300 ... x86_64 Msys
$ type niu                   -> niu is .../Niubash/niu.exe
$ type bash / sh             -> .../winuxcmd/usr/bin/{bash,sh}.exe （同一引擎的 shim）
$ niu --version
  Niubash 1.5.0 — bash-compatible shell for Windows, Linux, macOS, and Android
    rubash   git 29bbf52481c3
    winuxcmd WinuxCmd 1.2.1
```

**解读**：`uname` 报告 `MSYS_NT` 只是 WinuxCmd 的工具自报字符串，**并非**运行在 MSYS2/Cygwin 上。README【文档】明确：引擎是 Rust 原生重写的 rubash（Bash 5.3 语义），工具是 WinuxCmd 原生 Windows 二进制，无 POSIX 模拟 DLL、无 `/mnt/c`、无 WSL。本机路径实证也支持这一点（见 §3）。

### 1.2 工具链清单（实测，与 harness 内置指南有出入，需注意）

| 工具 | 实测结果 | 说明 |
|---|---|---|
| `ls` `grep` `find` `git` `awk` `rg` | 在 `winuxcmd/usr/bin/` 下真实 `.exe`【实测】 | **【实测纠正】本机 `awk`、`rg` 实际存在**（`echo 'a b' \| awk '{print $2}'` → `b`；`rg hello` 命中），与 harness 指南"awk/rg 未安装"的说法不符。README【文档】也证实 bundled gawk/ripgrep/fd 许可目录存在。 |
| `sed` | `sed is a shell emulation of .../sed.exe`【实测】 | `sed --version` → `sed (WinuxCmd) 1.2.1`。是 shell 包装而非纯外部二进制。 |
| `jq` | 缺失（exit 1）【实测】 | 与指南一致，JSON 需 `python -c` / `node -e`。 |
| `wget` `bc` `make` `vim` `curl` | 本机均 `FOUND`【实测】 | 与指南"未安装"清单部分不符（指南基于另一镜像）。**教训：可移植脚本不能假设工具矩阵，必须 `command -v` 探测。** |
| `perl` | 缺失【实测】 | 与指南一致。 |

---

## 2. 实测线一：兼容旧语言 + 翻译层 + 诊断增强

### 2.1 路径三写法【实测】

```
$ echo $HOME                     -> C:/Users/patvice
$ [ -f /c/Windows/win.ini ]      -> OK       （/c/ 盘符挂载写法）
$ [ -f "C:/Windows/win.ini" ]    -> OK       （原生正斜杠写法）
$ [ -f 'C:\Windows\win.ini' ]    -> OK       （原生反斜杠写法，单引号）
$ cd /c && pwd                   -> /c/
$ ls "/c/Program Files"          -> OK       （带空格需引号）
$ cd / && pwd && ls              -> /  bin dev etc opt tmp... usr var
```

三种拼写指向同一文件系统，`/` 是 Niubash 自己的 Unix 根（WinuxCmd 树），不是 `C:\`。传给原生程序时参数会转换：`node -e '...' /c/Windows/win.ini` 收到 `C:\Windows\win.ini`【实测】（Python 因本机是 Windows Store 别名占位符而失败，属本机环境问题，非 shell 问题）。

**【实测纠正】** harness 指南声称"`cd /c` 在 `( … )` 子 shell 内失败"，但本机实测 `(cd /c && pwd)` → `/c/`、`(cd C:/ && pwd)` → `/c/`，均成功。说明该陷阱在 1.5.0 已修复或从未在本机构型出现；**这正说明 agent 不能依赖过时的"陷阱清单"记忆，必须以当前实测为准**。

### 2.2 preflight 拒绝 PowerShell/CMD 习惯并给出 Bash 改写提示【实测， harness 层】

以下是**命令还在交给 niu 之前**，由 harness 的方言检查器（dialectLint）直接拒绝的，均返回明确改写指引：

| 输入片段 | 拒绝类型 | 给出的改写提示 |
|---|---|---|
| `echo $env:PATH` | `powershell-env` | `$env:NAME` 在 Bash 中会静默打印 `:NAME`；改写为 `$NAME` / `export NAME=value` |
| `echo hi > $null` | `powershell-null-redirect` | 用 `>/dev/null` 或 `nul` |
| `ls -Recurse` | `powershell-flag` | 短标志 `ls -R`；单破折号被逐字母解析 |
| 行尾反引号 `` ` `` | `powershell-backtick-continuation` | Bash 用 `\` 续行 |

提示文本还会告诉 agent："若片段是数据（字符串/JSON/ heredoc）请加引号，或用 `dialectLint: false` 关闭检查"——即**区分"语法错误"与"合法数据"**的逃生舱。

### 2.3 niu 自身的诊断行为【实测】

把错误命令写进脚本文件（heredoc 体绕过 harness 的字符串级 lint）再用 `niu script.sh` 执行，观察**纯 niu** 的行为：

```
Get-ChildItem            -> "...: Get-ChildItem: command not found"   exit 127（无友好 hint）
frobnicate --foo         -> "niu: line 1: frobnicate: command not found" exit 127
unzip foo.zip            -> "niu: line 1: unzip: command not found"    exit 127（无自动替换为 tar 的 hint）
echo $env:PATH           -> ":PATH"   exit 0  ← 静默错误！niu 本身不拦截
echo hi > $null          -> "$null: ambiguous redirect" exit 1
x = 1                    -> "x: command not found"（空格赋值是语法错误）
```

**关键发现**：**"Niubash hint"是 harness 这个调用层提供的，不是 niu 二进制自身的。** niu 本体对拼写错误只给标准 bash 式 `command not found`，对 `$env:NAME` 这类静默陷阱**不加干预**（实测仍输出 `:PATH`）。所以"诊断增强"是**宿主/工具层**对兼容路线的补强，而非语言能力——这对设计下一代 shell 很重要：**诊断应该内建进语言/运行时，而不是靠外层 linter 打补丁**。

### 2.4 退出码与非交互确定性【实测】

```
(exit 3)                              -> $? = 3         精确透传
printf 'a\n' | grep zzz               -> $? = 1         grep 无匹配
set -o pipefail; ... | grep zzz | cat -> $? = 1         pipefail 生效
true / false                          -> 0 / 1
```

**非交互 rc/插件不加载**【实测】：

```
niu -c '...'        -> alias_count=0，type ll not found
niu -ic '...'       -> alias_count=33
```

`~/.niubashrc` 内容【实测】是 setup wizard 生成的"交互式 rc"，里面**没有任何自动执行**，只有注释掉的 `niu plugin ...` 说明；README【文档】也明确 Windows 只读 `~/.niubashrc` 一个启动文件，Linux/macOS 登录 shell 才读 GNU profile 链，`~/.bashrc` 从不直接 source。

**对 agent 的价值**：`niu -c` 无 banner、无 rc 副作用、别名数稳定为 0、退出码精确——这正是 agent 工具循环要求的"无状态漂移、可预测 I/O"。README【文档】称此为"Deterministic non-interactive behavior"，与实测一致。

---

## 3. 实测线二：传统 shell 在 agent 场景的失败模式清单

> 下列每条都标注证据等级。即使某些在 Niubash 上被 harness 缓解，其**语言层根源**仍在，换任何 Bash 兼容 shell 都会重现。

### F1. 静默空变量（最危险）【实测 + 推断】

- 【实测】niu 本体中 `echo $env:PATH` → `:PATH`，exit 0。Bash 把 `$env` 当空变量展开，留下字面 `:PATH`，**没有任何报错**。
- 【推断】agent 若把秘密/路径写进 `$env:XXX`，会静默得到错误值，后续命令带着空参数继续跑，错误延迟暴露。这是"静默错误"类失败中最隐蔽的一种——工具层不报错，agent 无反馈。
- 缓解现状：harness preflight 拦截 `$env:`【实测】；但这是**外层补丁**，换一个不集成该 linter 的宿主立刻失效。

### F2. 引号/转义地狱【实测 + 推断】

- 【实测】单引号保留反斜杠：`p='C:\Users\...'` → 原样输出；双引号下 `\` 多数也字面保留（`"C:\Users\..."` 原样），但规则微妙（`"\$"`、`"\""` 等语义不同）。
- 【实测】原生程序参数转换：`node` 收到转换后的 `C:\Windows\win.ini`，而引号内的参数**不被重写**（README【文档】承诺 quoted arguments never rewritten）。
- 【推断】多层嵌套（agent prompt → JSON 字符串 → shell 字符串 → 命令）中，每层都按不同规则解释引号，agent 极易引入"多一层转义"或"少一层转义"的 bug；Hermes 集成曾因"字面引号泄漏进外部命令参数"出错（README【文档】issue #124）。

### F3. 平台方言分裂（PowerShell vs bash vs cmd）【实测】

- 【实测】harness preflight 一次性拦下 4 类 PowerShell 习惯（`$env:`、`> $null`、`-Recurse`、反引号续行），每类都需专门规则。
- 【实测】CMD 方言 `del/copy/type/%VAR%` 等在 Bash 下要么 `command not found`，要么语义不同。
- 【推断】LLM 训练语料里三种方言混杂，跨平台 agent 必须"猜"当前平台该说哪种话；Niubash 的翻译/拒绝层把"猜错"从静默错误变成显式错误，但**规则数量和例外无穷**（比如 `-Force`、-ErrorAction、WMI/CIM cmdlet…），维护成本高。

### F4. 别名 / rc / 插件不确定性【实测】

- 【实测】同一台机器，`niu -c` 别名 0 个，`niu -ic` 别名 33 个。
- 【实测】rc 文件内容随用户/向导状态变化（本机是被向导重写过的简化版，注释说"内置插件栈已退役"）。
- 【推断】agent 若在交互 shell 里测试通过（依赖 `ll`、`gst` 等别名或 oh-my-bash 插件函数），放到 `niu -c` 的干净环境就会失败；反之亦然。跨平台还叠加 macOS/Linux 的 `.bashrc`/`.bash_profile`/`.zshrc` 链差异。

### F5. 退出码语义混乱【实测 + 推断】

- 【实测】Niubash 本身退出码透传精确：`(exit 3)`→3、`grep` 无匹配→1、`pipefail`→1。
- 【推断】但**跨程序约定不统一**：`grep` 1=无匹配（不是错误）、`curl` 用 6/7/28 表示不同网络错误、`git` 用 1/128 混用、`diff` 1=有差异。agent 很难从单一整数判断"该不该重试"。
- 【推断】管道末尾命令的退出码会"吃掉"前面命令的失败（无 `pipefail` 时），agent 可能误判成功。Niubash 支持 `pipefail`，但需要 agent 主动开启。

### F6. 文本管道脆弱性【实测 + 推断】

- 【实测】Bash 管道传的是字节流：`printf 'a\nb\n' | grep ... | wc -l` 依赖换行约定；Niubash 写 LF、UTF-8，Unix 工具间管道稳定。
- 【推断】一旦数据含空格/换行/引号/非 ASCII（如文件名、JSON），`for f in $(...)`、`xargs` 不加 `-0` 就会拆分错误。这是 shell"万物皆文本"设计的根本缺陷——Nushell 等结构化 shell 正是针对此点。
- 【实测】无 `jq`，JSON 必须经 `python -c`/`node -e` 外部进程，管道在 shell↔语言运行时之间来回切换，成本和脆弱性都上升。

### F7.（新增）工具矩阵漂移【实测】

- 【实测】harness 内置指南说 `awk`/`rg`/`wget`/`bc`/`make`/`vim` 不可用，但本机实际 `awk`/`rg` 存在、`wget`/`bc`/`make`/`vim` 也存在、`jq`/`perl` 确实没有。
- 【推断】agent 若硬编码"某工具不存在，用替代品"的假设，在不同 Niubash 镜像/平台（Windows vs Linux vs macOS 用系统工具）上会做出错误决策。**可移植的正确做法只有 `command -v` 运行时探测**——这本身又是一次额外工具调用。

---

## 4. 兼容性作为过渡策略的论证

### 4.1 为什么"兼容旧语言"是正确的过渡【实测 + 推断】

1. **训练语料红利**【推断 + 文档】：LLM 海量代码/命令是 Bash。Niubash【文档】直言"Models are trained on Bash"。让 agent 说它本来就会的语言，比教它一门新语言省 Token、少出错。
2. **生态复用**【文档】：GNU 83 套上游测试字节级比对、306 例差分语料 304/306、6336 个真实 shell 资产回放——兼容性被机械化验证而非口头承诺。这不是"差不多"，是可量化的过渡基础。
3. **Windows 落地价值已被实测证明**【实测】：三种路径写法、空格路径、原生程序参数转换、`/dev/null`、pipefail、精确退出码——agent 在 Windows 上写标准 Bash 能真的跑通。
4. **非交互确定性**【实测】：0 别名、无 banner、无 rc 副作用，直接满足 agent 工具循环的"纯函数式"执行需求。

### 4.2 为什么它"只是过渡"而非终点【推断，锚定实测】

| 兼容路线的固有代价 | 本报告证据 |
|---|---|
| 继承 Bash 的语法原罪（静默空变量、引号、赋值空格） | F1/F2，niu 本体实测仍 `:PATH`、`x = 1` 报错 |
| 诊断靠外层 linter，非语言内建 | §2.3：hint 来自 harness，niu 自身无 hint |
| 平台行为仍漂移（工具矩阵、rc 链） | F4/F7 实测 |
| 文本管道无法表达结构化数据 | F6，JSON 需外部运行时 |
| 方言规则无限扩张 | F3，preflight 已需 4+ 类专门规则 |

**结论**：兼容路线解决了"今天让 agent 在三大平台都能跑 Bash"，但没有解决"让 shell 成为 agent 可靠的原语"。后者需要语言层重新设计（结构化数据、显式错误、确定性执行、类型化退出码等）——那是本专家团其他成员的课题；本报告的建议是：**把 Niubash 当作 agent 的兼容运行时底座与迁移桥，同时在新 shell 规格中把上述痛点列为必须消除的验收项。**

---

## 5. 给"agent 时代 shell 语言"的规格建议（本方向立场）【推断】

1. **静默错误零容忍**：未定义变量、空参数、拼写错误一律默认报错（可显式 opt-out），不继承 Bash 的 `:NAME` 行为。
2. **诊断内建**：错误提示应来自运行时/语言，包含"你写了什么方言 → 等价正确写法"，并区分数据与语法（如同 harness preflight 的逃生舱），而不是依赖宿主 linter。
3. **确定性执行模型**：非交互即无 rc/别名/插件副作用（保持 Niubash `niu -c` 的现状，并将其写进语言规范）。
4. **结构化管道优先**：管道传值/表而非纯文本；若保留文本管道，必须有一等公民的 JSON/CSV 解析与 `xargs -0` 式安全分隔。
5. **统一退出语义**：区分"无匹配/空结果"与"真错误"，提供结构化的失败对象而非单一整数。
6. **跨平台单一方言**：Windows/macOS/Linux 同一语法、同一路径抽象（可保留 Niubash 的三写法兼容作为输入层，但内部统一）。
7. **工具可发现性内建**：`command -v` 式探测应是语言原语，且发布方需提供稳定的工具矩阵契约，避免 F7 漂移。

---

## 6. 证据台账（全部可复现）

| 编号 | 命令 / 操作 | 结果 | 类型 |
|---|---|---|---|
| E1 | `echo $BASH_VERSION` | `5.3.20(1)-release` | 实测 |
| E2 | `echo $SHELL` | `.../Niubash/niu.exe` | 实测 |
| E3 | `uname -a` | `MSYS_NT-10.0-26300 ... x86_64 Msys` | 实测 |
| E4 | `niu --version` | 1.5.0 / rubash 29bbf52481c3 / WinuxCmd 1.2.1 | 实测 |
| E5 | `command -v awk rg jq` | awk/rg 有，jq 无 | 实测 |
| E6 | `[ -f /c/Windows/win.ini ]`、`C:/…`、`C:\…` | 三者均 OK | 实测 |
| E7 | `(cd /c && pwd)` | `/c/`（指南所称陷阱未复现） | 实测 |
| E8 | `node -e ... /c/Windows/win.ini` | 收到 `C:\Windows\win.ini` | 实测 |
| E9 | `echo $env:PATH`（harness 直接调用） | preflight 拒绝，给 `$NAME` 提示 | 实测 |
| E10 | `echo hi > $null`（harness 直接调用） | preflight 拒绝，给 `/dev/null` 提示 | 实测 |
| E11 | `ls -Recurse`（harness 直接调用） | preflight 拒绝，给 `ls -R` 提示 | 实测 |
| E12 | `niu script.sh` 内 `Get-ChildItem` | `command not found` exit 127，无 hint | 实测 |
| E13 | `niu script.sh` 内 `echo $env:PATH` | `:PATH` exit 0（niu 不拦截） | 实测 |
| E14 | `niu script.sh` 内 `echo hi > $null` | `ambiguous redirect` exit 1 | 实测 |
| E15 | `(exit 3)` / `grep` 无匹配 / `pipefail` | 3 / 1 / 1 | 实测 |
| E16 | `niu -c` vs `niu -ic` alias 数 | 0 vs 33 | 实测 |
| E17 | `cat ~/.niubashrc` | 向导生成、无自动执行、插件注释 | 实测 |
| E18 | `diff <(echo a) <(echo b)` | 正常输出差异 exit 1（进程替换部分可用） | 实测 |
| E19 | README 兼容性/agent 声明 | 83 套 GNU 测试、304/306、6336 资产、确定性非交互 | 文档 |

> 探针脚本留在 `shell-language-council/probe_*.sh`，供复现；正式交付以本报告为准。

---

## 7. 与其他成员讨论的衔接点

- 给 **Nushell / 结构化 shell 方向**：F6/F5 是我方实证的"文本管道 + 退出码"痛点，可作为结构性管道设计的反面论据。
- 给 **跨平台规格方向**：§2.1 三写法与 §4 论证说明"兼容输入层 + 统一内部抽象"是可行的折中；F7 提醒必须定义稳定工具矩阵契约。
- 给 **总体报告**：建议把 Niubash 定位为"过渡运行时 / 兼容底座"，把本报告 §5 的七条作为新语言规格的验收清单。
