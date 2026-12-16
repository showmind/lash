# 19 · 重定向与 sink 语法（O-01 裁决）

> 状态：**建议定案**（待评审 → ADR 0001）
> 范围：只解决 **O-01**（`docs/GRAMMAR.md` §10）——lash 支持的 sink 写法是什么、`>` 的 fix[] 写什么。
> 不解决：source 侧（`open` / `<`）的完整设计、v2 的 `to`/`from` 生态、外部命令边界协议的字节/结构化转换细节。
> 依据：`docs/GRAMMAR.md`（MVP 语法规格草案）、`docs/research/FINAL-REPORT-v3.md`（C-S8 / C-D1 / C-S5 / C-S4 / C-S10 / C-P2 / C-P6 / C-A3 / C-A4 / C-A5 / C-X1 / C-X4 / C-X5 / C-X6）、`docs/research/PROFILE-SPEC-v2.md` §10.1、`docs/research/RESOURCE-CONFIG-SPEC.md` §1.4。
> 一手外部来源见 §A 末尾链接表。

---

## 0. 结论速览

| 问题 | 裁决 |
|---|---|
| 支持的 sink 语法 | **`\| save p'path'`** —— `save` 是普通命令，**零新 token、零新产生式** |
| `save` 进不进 MVP | **进**。它是内建命令签名（+1 行签名表），不是语法；且 v3 已两处 fix 文案引用 `save` |
| `>` / `>>` / `2>` / `2>&1` / `<` / `&>` | 全部解析期 `E_REDIRECT_UNSUPPORTED`，`data.kind` 区分意图，fix[] 给可执行写法 |
| stderr | lash 里 **stderr 不是字节流，是结构化诊断值**。`2> err.txt` 的 fix 是 `try/catch` + `save`；**不做 `save --stderr`** |
| 覆盖已有文件 | **默认拒绝**（`E_SAVE_EXISTS`），`--force` 才覆盖。静默覆盖**是** L2 违反（MVP 无 undo journal） |
| 追加 | `--append`（非原子、`idempotent: false`、与 `--retry` 互斥） |
| 半截文件 | **同目录临时文件 + fsync + 原子 rename**（create/`--force`）；`--append` 除外且必须响亮报告已追加字节 |
| 落盘格式 | **不看扩展名**。`--format json\|human`（复用 C-D7 双通道），默认 `json` 固定不随 TTY；`binary` 输入恒原样 |
| 能力鉴权 | `fs.write` 对**三个节点分别裁决**：目标 canonical path、临时文件路径、rename。**原子写把「文件写权限」升级为「父目录写权限」** |

---

## A. 盘点：五个 shell 的 sink 写法

### A.1 Nushell

**`save`（结构化落盘，管道末端）**

- `"hello" | save output.txt`；`save --append <path>`；`save --raw <path>`（按原始字节）；`save --stderr <path>`（**仅在 `-r` 下可用**）；`-f/--force`（覆盖 + 补建缺失父目录）。
- 一手实现事实（`crates/nu-command/src/filesystem/save.rs`，main 分支）：
  - `input_output_types: any -> nothing`
  - `prepare_path()`：`if !(force || append) && path.exists()` ⇒ `GenericError("Destination file already exists", …).with_help("you can use -f, --force to force overwriting the destination")` —— **Nu 当前默认拒绝覆盖**，`--append` 绕过该检查。
  - `open_file()` 用 `std::fs::File::create(path)` **就地截断写，没有临时文件、没有原子 rename** ⇒ 上游中途失败会留下半截目标文件。
  - `find_converter()`：**按文件扩展名**查找 `to <ext>` 转换器（`to json` / `to toml` / `to dotenv`）；找不到时 `cant_serialize_to_file` 报 `UnsupportedInput` 并给 fix：`cannot save {from_type} to this file: no \`to\` converter matches the file's extension. Serialize it first, e.g. \`... | to json | save <file>\``。
  - `check_saving_to_source_file()`：管道输入与输出同一文件 ⇒ 报错（防 `open x | save x` 自截断）。
  - `--force` 时 `create_dir_all(parent)` 补建父目录。
- **`o>` / `e>` 家族（文件重定向，字节通道）**：`o> file`（= `out>`）、`o>> file`、`e> file`（= `err>`）、`e>> file`、`o+e> file`、`o+e>| next`、`e>| next`、`o>| next`。
- **`>` 的静默行为（lash 必须避免的那一条）**：Nu 里 `>` 是比较运算符，但在**命令参数位置**它是普通词。官方文档原文：

  > The Bash form doesn't raise an error, because in a command's arguments `>` is an ordinary word. `echo "hello" > output.txt` passes three arguments to `echo`, which returns them as a list, and no file is written.

  即 `echo "hello" > output.txt` 返回 `["hello", ">", "output.txt"]`，**不报错、不写文件**。这正是 v3 验收 19 与 GRAMMAR §6.2 首行要消灭的静默错误。
- **Nu 对其它 bash 运算符是解析期报错并点名替代**（值得 lash 借鉴的是「报错带替代」这一点，而不是它的符号集）：
  `&&` → `nu::parser::shell_andand`；`||` → `nu::parser::shell_oror`；`2>` → `nu::parser::shell_err`（替代 `e> file`）；`2>&1` → `nu::parser::shell_outerr`（替代 `o+e> file`）。
- pipefail 默认开启：外部命令非零退出即使不在末位也使管道失败。
- Nu 自己的对照表（Coming from Bash）：`> <path>` → `out> <path>` / `o> <path>` **或** `| save <path>`；`>> <path>` → `out>>` / `o>>` **或** `| save --append <path>`；`cmd1 | tee log.txt | cmd2` → `cmd1 | tee { save log.txt } | cmd2`。

### A.2 PowerShell

- **重定向运算符**（`about_Redirection`）：`n>`（默认 `1>` = Success 流）、`n>>`（追加）、`n>&1`（把指定流重定向到 Success 流）、`*>`（全部流到文件）。**只能把其它流重定向到 Success 流**（与 Unix 不同）。流编号 1 Success / 2 Error / 3 Warning / 4 Verbose / 5 Debug / 6 Information；Progress 流不可重定向。
- 顺序敏感（与 bash 同）：`dir C:\, fakepath 2>&1 > .\dir.log` —— 先把 Error 并进 Success，再把合并后的 Success 写文件。
- **原生命令的字节保真**：PowerShell 7.4 起，重定向原生命令 **stdout** 时保留字节流，不再解释/格式化（此前会走格式化系统）。
- **`Out-File`**：`>` 在功能上等价于「无额外参数的 `Out-File`」。参数：`-FilePath`、`-InputObject`、`-Encoding`（**默认 `utf8NoBOM`**）、`-Append`、`-Force`、`-NoClobber`、`-Width`（**默认随宿主控制台宽度，PowerShell 控制台为 80 列；超出字符被截断而非换行**）、`-NoNewline`。文档原文：**"By default, if a file exists in the specified path, `Out-File` overwrites the file without warning."**（`-NoClobber` 才是保护）；**"`Out-File` saves data to a file but it doesn't produce any output objects to the pipeline."**
  - 这是 lash 必须正面回应的两个坑：① **默认静默覆盖**；② **落盘内容随终端宽度变化**（80 列截断）——同一脚本在 TTY 与非 TTY 下写出不同字节。
- **`Tee-Object`**：写文件后**继续送入管道**（lash 的 `tee` 等价需求）。
- **`Set-Content`**：另一条写文件路径（Windows PowerShell 下默认编码与 `Out-File` 不同）。

### A.3 Bash

- 重定向是**在命令执行前**由 shell 打开目标的（`The shell opens redirection targets before the command runs`），因此目标不可写时命令根本不会运行。
- 运算符：`<`（stdin）、`>`（stdout，**存在则截断**）、`>>`（追加）、`2>`、`2>>`、`>&2`、`n>&m`（复制 fd）、`&> file` / `&>> file`（bash 扩展，非 POSIX `sh`，等价 `> file 2>&1` / `>> file 2>&1`）、`>|`（绕过 `noclobber`）、`<<EOF`（heredoc）、`<<<`（here-string）。
- **`2>&1` 的顺序陷阱**：`cmd >file 2>&1`（两路都进 file）与 `cmd 2>&1 >file`（stderr 仍在终端）语义不同 —— 因为 `2>&1` 复制的是**此刻** fd 1 的指向。
- **管道**：`|`；`|&` 是 `2>&1 |` 的简写。**pipefail 默认关闭**（`set -o pipefail` 才开）—— 与 lash C-S5 相反。
- **`tee`**（GNU coreutils 9.12）：`tee [-a] [-i] [-p [--output-error=mode]] [file]...`，把 stdin 同时复制到 stdout 与各文件；**目标已存在则覆盖，除非 `-a`**；`-p` 控制输出出错时是否继续。
- **`noclobber`**：`set -o noclobber` 是**可选**保护（默认覆盖）。

### A.4 fish

- `<SOURCE`、`<?SOURCE`（读不到则退回 `/dev/null`）、`>DEST`、`2>DEST`、`>>DEST`、`2>>DEST`、**`>?DEST` / `2>?DEST`（noclobber：不覆盖已存在文件）**、`&>` / `&>>`（两路同去）、`&|` 与 `|&`（两路同进管道）、`N>DEST` / `N>>DEST`（任意 fd）、`>&2`、`>&-`（关闭 fd）。
- 目标可以是文件名、`&N`（复制到另一 fd）、`&-`（关闭）。
- **管道与重定向的求值顺序**：先建管道，再**从左到右**求值重定向 —— 与 bash 的顺序陷阱同源。
- 限制：把 builtin / function / block 重定向到 2 以上的 fd 是错误（外部命令允许）。
- 历史教训：旧版 fish 允许 `^DEST` 表示 stderr 重定向，**因「让另一个字符变特殊」而被弃用并移除** —— 佐证「新增符号承载重定向」是可逆性差的设计。

### A.5 Elvish

- 重定向三段式：**目标端口**（数字或 `stdin`/`stdout`/`stderr`）+ **运算符** + **源**。
  - 运算符与默认端口：`<`（读，默认 0）、`>`（写，默认 1）、`>>`（追加，默认 1）、`<>`（读写，默认 1）。
  - 目标端口必须**紧贴**运算符（中间有空白就被解析成参数）。
  - 源可以是文件名、file 对象、map（`<` 取 `r` 字段、`>` 取 `w` 字段）、`&src`（复制端口）、`&-`（关闭端口）。
- **关键语义（lash 应借鉴的边界）**：文件重定向**不支持值通道** —— `put foo > file` 抛 `Exception: port has no value output`（因为 `>` 把值通道换成了「写入即抛异常」的通道）。即 Elvish 明确区分「字节端口」与「值通道」，而 lash 管道只传值（C-D1）——所以 lash **根本不需要**重定向运算符：写文件是「把值交给一个命令」，不是「把端口接到文件」。
- 重定向可出现在命令任意位置（除开头），按出现顺序应用；`f >log 2>&1` 的顺序语义与 bash 一致。

### A.6 一手来源

| 来源 | 链接 |
|---|---|
| Nushell · Thinking in Nu（`>` 静默 + 替代表） | https://www.nushell.sh/book/thinking_in_nu.html |
| Nushell · Coming from Bash（对照表） | https://www.nushell.sh/book/coming_from_bash.html |
| Nushell · Pipelines（stderr 四种处置 / pipefail 默认） | https://www.nushell.sh/lang-guide/chapters/pipelines.html |
| Nushell · `save` 命令文档 | https://www.nushell.sh/commands/docs/save.html |
| Nushell · `save.rs` 实现（默认拒绝覆盖 / 就地截断 / 扩展名推断） | https://github.com/nushell/nushell/blob/main/crates/nu-command/src/filesystem/save.rs |
| PowerShell · about_Redirection | https://learn.microsoft.com/en-us/powershell/module/microsoft.powershell.core/about/about_redirection?view=powershell-7.6 |
| PowerShell · Out-File（默认覆盖 / `-NoClobber` / `-Width` 80 列截断 / `utf8NoBOM`） | https://learn.microsoft.com/en-us/powershell/module/microsoft.powershell.utility/out-file?view=powershell-7.6 |
| Bash · bash(1) REDIRECTION | https://man7.org/linux/man-pages/man1/bash.1.html |
| Bash · Bash Reference Manual §3.6 Redirections | https://www.gnu.org/software/bash/manual/bash.html#Redirections |
| GNU coreutils · tee invocation | https://www.gnu.org/software/coreutils/manual/html_node/tee-invocation.html |
| fish · `doc_src/language.rst`（Input/Output Redirection / noclobber `>?`） | https://github.com/fish-shell/fish-shell/blob/master/doc_src/language.rst |
| Elvish · `website/ref/language.md`（Redirection / 值通道不支持） | https://github.com/elves/elvish/blob/master/website/ref/language.md |

---

## B. 候选方案

**语法熵的度量**（按 v3 C-S8 的操作定义）：同一语义的可写法数量；同时列出新增 token 数与新增产生式数。

### B.1 方案 1：`save` —— 纯命令式 sink（**推荐**）

**EBNF：零新增产生式。** `save` 走既有 `command-call`（GRAMMAR §3.2）：

```ebnf
command-call  = head-ident , { arg } , { flag-arg } ;   (* 不变 *)
head-ident    = ident ;                                  (* 不变；save 是普通 ident *)
arg           = bare-word | short-flag | opaque-word | literal | var-ref | paren-expr | closure ;
flag-arg      = flag , [ "=" , arg | arg ] ;             (* 不变 *)
```

签名（`describe save --format json` 的规范形态）：

```json
{
  "name": "save",
  "summary": "把管道输入写入一个 path —— lash 唯一的 sink",
  "params": [
    { "name": "path", "type": "path", "position": 0, "required": true,
      "note": "必须是 path 值：p'...' / path(...) / $var:path。string 会报 E_SAVE_PATH_NOT_TYPED" }
  ],
  "input": "any",
  "output": "nothing",
  "effects": ["fs.write"],
  "idempotent": true,
  "idempotent_overrides": { "--append": false },
  "flags": [
    { "name": "--append", "arity": 0, "default": false, "profile_overridable": false },
    { "name": "--force",  "arity": 0, "default": false, "profile_overridable": false },
    { "name": "--format", "arity": 1, "values": ["json", "human"], "default": "json",
      "profile_overridable": false },
    { "name": "--cwd",      "arity": 1, "profile_overridable": false },
    { "name": "--timeout",  "arity": 1, "profile_overridable": true },
    { "name": "--retry",    "arity": 1, "profile_overridable": true },
    { "name": "--retry-on", "arity": 1, "profile_overridable": true },
    { "name": "--retry-backoff", "arity": 1, "profile_overridable": false },
    { "name": "--budget",   "arity": 1, "profile_overridable": true },
    { "name": "--dry-run",  "arity": 0, "profile_overridable": false }
  ],
  "not_applicable": ["--limit", "--kill-after", "--assume-idempotent", "--commit"],
  "requires": {
    "fs.write": ["<target canonical path>", "<parent>/.<name>.<call-id>.lash-tmp", "rename(<temp> → <target>)"]
  },
  "atomicity": { "create": "temp + fsync + atomic rename", "force": "temp + fsync + atomic rename",
                 "append": "in-place, non-atomic" }
}
```

示例：

```lash
echo hi | save p'out.txt'                       # 创建；目标已存在 → E_SAVE_EXISTS
echo hi | save p'out.txt' --force               # 覆盖（原子替换）
echo hi | save p'log.txt' --append              # 追加（非原子、idempotent: false）
ls | save p'out.json'                           # table → 单个 JSON 文档（--format json 默认）
ls | save p'out.txt' --format human             # 人类可读渲染（宽度固定，不随终端）
try { risky } catch {|e| $e | save p'err.json' }   # 结构化诊断落盘
```

错误码（完整表见 §D.3）：`E_SAVE_PATH_NOT_TYPED` · `E_SAVE_EXISTS` · `E_SAVE_FLAG_CONFLICT` · `E_SAVE_APPEND_JSON` · `E_SAVE_FORMAT_ON_BINARY` · `E_SAVE_TARGET_IS_DIR` · `E_SAVE_TARGET_IS_SYMLINK` · `E_SAVE_SAME_FILE` · `E_SAVE_PARENT_MISSING` · `E_SINK_NOT_LAST` · `E_SAVE_RAW_UNSUPPORTED` · `E_CAPABILITY_DENIED`（tag `PermissionDenied`）。

**语法熵代价**：新增 token **0** · 新增产生式 **0** · 新增命令 1 · 新增 flag 2（`--append` / `--force`；`--format` 复用 C-D7）。「写文件」这一语义的可写法数 = **1**。`p'...'` 已在 §2.4 存在，不新增。

### B.2 方案 2：`to file p'path'` / `write p'path'`

```ebnf
(* 若选 to file：需把 head-ident 改成多词命令名 —— 这是文法改动 *)
head-ident    = ident , { ident } ;            (* 新增：多词命令名 *)
```

```lash
echo hi | to file p'out.txt'
echo hi | write p'out.txt'
```

- 错误码：与方案 1 相同。
- **代价 ①（硬）**：`to file` 是两词命令名，而 GRAMMAR §3.2 的 `head-ident = ident` 是**单 ident**。要么改文法支持多词命令名（新增产生式 + 与「裸词参数」的前瞻歧义），要么 `to file` 根本写不出来。
- **代价 ②**：`to`/`from` 全格式生态是 **v2**（GRAMMAR §9）。引入 `to file` 等于提前把 v2 家族拉进 MVP，且立刻产生歧义：`ls | to file p'x.json'` 是什么格式？`to file` 与 `to json` 谁先谁后？
- **代价 ③**：`write` 与 effect 标签 `fs.write` 同名易混（effect 名与命令名撞车，agent 读 `describe` 时要额外一跳）。
- **代价 ④**：`save` 已被 v3 **两处** fix 文案引用（C-S10「改 `print`/`save`」、C-S6 理由栏「Nu 用 `echo` 返回值、`print` 显示、`save` 写盘」），选 `save` 零回灌；选别名必须回灌 v3。
- **语法熵**：可写法数 **2–3**（`save` / `to file` / `write`）。**拒绝**：不增加任何能力，只增加名字。

### B.3 方案 3：`o>` / `e>` 家族（Nu 式）

```ebnf
stage         = expr , { redir } ;                     (* 新增产生式 *)
redir         = ( "o" | "e" | "o+e" | "o" , "+" , "e" ) ,
                ( ">" | ">>" | ">|" ) , expr ;
(* 词法层必须新增复合 token：o>  o>>  e>  e>>  o+e>  o+e>>  e>|  o+e>| *)
```

```lash
echo hi o> out.txt
echo hi o>> out.txt
risky e> err.txt
risky o+e> all.txt
risky o+e>| next
```

- 错误码：`E_REDIRECT_OPERATOR_UNSUPPORTED`（若拒绝）。
- **代价 ①（决定性）**：**运算符没有签名**。而 GRAMMAR §5.3/§5.4/§5.6 把 effect 标签、幂等性声明、`profile_overridable`、`describe` 自省**全部挂在命令签名上**；C-X1 的鉴权粒度是「IR 中每个外部调用/写/网络节点」。sink 写成运算符 ⇒ `fs.write` 标签、原子性、`--dry-run`、`--append` 的幂等性、`E_SAVE_EXISTS` 的保护**全部无处安放**。这不是熵的问题，是**击穿既有机制**。
- **代价 ②**：`o` / `e` 是合法裸词（§1.4 word-start 含 ALPHA）。于是 `o` 既是标识符/命令名，又是重定向前缀 —— `echo $o > f`（比较）与 `echo hi o> f`（重定向）共享 `o>` 字符序列，**正是 C-S8 要消灭的同形异义**。Nu 靠「`o` 紧贴 `>`」的词法规则勉强成立，lash 照抄等于承认「一个符号一个含义」有例外。
- **代价 ③**：fish 的前车之鉴 —— 旧版用 `^DEST` 表示 stderr 重定向，**因「让另一个字符变特殊」被弃用并移除**。
- **代价 ④**：LLM 语料里 `o>`/`e>` 频率极低（bash 语料是 `>`/`2>`），引入它不提高生成成功率。
- **语法熵**：新增复合 token **8** 个形状 · 新增产生式 1–2 条 · 「写文件」可写法数 **≥3**（`save` / `o>` / `o+e>`）。**拒绝（永久）**。

### B.4 方案 4：完全不支持 sink（MVP 无文件写出）

- EBNF：无。错误码：`E_REDIRECT_UNSUPPORTED`。
- **`>` 的 fix 写什么？** —— 写不出可执行的 fix。只能写「lash 不支持写文件」，或「用外部命令 `tee`」。两者都不成立：
  1. 「不支持」不是 fix ⇒ **L3 违反**（§4.5 要求 `fix[]` 至少一条可直接执行）。
  2. 指向外部 `tee` 不可靠：lash 管道传**类型化值**不传字节（C-D1），外部 `tee` 是字节管道 ⇒ 类型边界不匹配；且外部命令只被 `proc.spawn` 裁决，**写文件这个动作绕开了能力系统的 `fs.write`** ⇒ **C-X1 安全模型击穿**。
- 附带伤害：v3 C-S10 的 fix 文案（`print`/`save`）与 GRAMMAR §7 P-31（`ls | save p'out.txt'`）全部悬空；C-P6「核心语义零外部依赖」被破坏（写文件是核心语义）；编排语言没有 sink = agent 不能产出任何 artifact（报告、配置、日志）。
- **语法熵**：0 —— 但这是唯一**真正击穿 L3 与 C-X1** 的选项。**拒绝**。

### B.5 方案 5（本文件的方案）= 方案 1 + 五条配套规则

方案 1 的写法本身是对的，但**裸的 `| save p'path'` 会引入四个新的静默错误**。方案 5 = 方案 1 + 把这些静默错误逐个关掉，**全部不新增语法**：

| 规则 | 内容 | 关掉哪个静默错误 |
|---|---|---|
| **R1** | `save` 输出 `nothing`，**必须是管道末段**；后接 `\|` ⇒ `E_SINK_NOT_LAST` | `nothing` 静默流入下游（下游拿到「无值」却继续跑） |
| **R2** | create/`--force` 一律**同目录临时文件 + fsync + 原子 rename**；`--append` 是唯一非原子模式且失败必须报告 `appended_bytes` | 半截目标文件 = 静默损坏 |
| **R3** | 落盘格式**不由扩展名推断**；`--format json\|human` 显式，默认 `json` 固定不随 TTY；`binary` 恒原样且显式 `--format` 报错 | 靠后缀猜格式 / 落盘字节随终端宽度变（PowerShell 80 列坑） |
| **R4** | 路径参数**必须是 `path` 类型**；`save out.txt`（裸词 string）⇒ `E_SAVE_PATH_NOT_TYPED` | 对 native 字符串做鉴权（C-P2 规则 5 明令禁止） |
| **R5** | 解析期判定规则：`>`/`<` 出现在 **command-call 的 arg 序列位置** ⇒ `E_REDIRECT_UNSUPPORTED`（`data.kind` 区分 stdout/append/fd/merge/stdin）；出现在**表达式操作数位置** ⇒ 比较运算符。**不新增 token**（`>>` 用 2-token 前瞻，`2>&1` 用 4-token 前瞻） | GRAMMAR 现有 §7 N-01/02/03 给了码却**没给触发规则** ⇒ 实现期无判据，可能把 arg 位置的 `>` 报成通用语法错误（丢掉迁移提示） |

**语法熵**：与方案 1 相同（0 新 token / 0 新产生式 / 可写法数 1）。R1–R5 全是**检查规则与运行时语义**，不是文法。

---

## C. 十个硬问题

### C.1 `save` 是否进 MVP？签名是什么？违反「薄」吗？

**进。** 三条硬证据：

1. **v3 自己已经引用了 `save` 两次**：C-S10 的 fix 文案「`fix` 建议赋值 `_` 或改 `print`/`save`」；C-S6 理由栏「Nu 用 `echo` 返回值、`print` 显示、`save` 写盘」。`save` 缺席不是「薄」，是 **v3 的 fix 悬空**。
2. **GRAMMAR §7 P-31** 已把 `ls | save p'out.txt'` 列为合法样例（标「暂定」）。
3. **C-P6**「核心语义零外部依赖（内置 JSON/路径/文本/HTTP）」—— 写文件是核心语义；方案 4 把它推给外部 `tee` 同时击穿 C-P6 与 C-X1。

**是否违反「薄」？不违反。** 「薄」的判据是**语法熵**（C-S8：同一语义的可写法数）。`save` 是签名表里的一行，**新增 token 0、新增产生式 0**。三关逐条过：

| 关 | 结论 |
|---|---|
| ① 不击穿 L1/L2/L3 | L1：`save` 是普通命令，arg 位置解析与其它命令同一文法，无上下文分支；求值策略由 flag 显式决定（默认流式，`--retry>0` 物化），无隐藏启发式。L2：R1–R5 逐条关掉新引入的静默错误（见 §D.4）。L3：每个新错误码都带可执行 fix（§D.3）。 |
| ② `check` 仍 p95<100ms | 新增的 check 规则全是 O(1) 局部判定：路径参数类型是 `path`、`--force`+`--append` 冲突、`--append`+`--format json` 冲突、sink 非末段。签名表 +1 行。**不引入跨函数推断、不引入新类型规则**（`path` 已在 seed 集）。预算影响 < 1ms。 |
| ③ LLM 生成成功率不降 | `>` 必报错是既定验收 19，与 `save` 无关；`save` 让它的 fix **从「不支持」变成可执行的一行** ⇒ 修复轮次下降。`save` 是 Nu 语料高频词。唯一新增摩擦是 `save out.txt`（裸词路径）⇒ `E_SAVE_PATH_NOT_TYPED`，代价一轮修复、fix 唯一（`save p'out.txt'`），换来 C-P2 规则 5 可落地。 |

**签名**（参数 / flags / 输入 / 输出 / effect / 幂等 / `profile_overridable`）见 §B.1 的 `describe` JSON。要点：

- **输入 `any`**（值或流）；**输出 `nothing`**（管道终结者）。
- **effect `fs.write`**（`--dry-run` 时为 `fs.read`，只读探测）。
- **`idempotent: true`**，`--append` 使其 `false`（flag 级覆盖，见 C.9）。
- **`profile_overridable`**：对齐 PROFILE-SPEC-v2 §10.1 与 RESOURCE-CONFIG-SPEC §A5 —— `--timeout`/`--retry`/`--retry-on`/`--budget` 为 `true`；`--retry-backoff` 为 `false`（RESOURCE-CONFIG 固定）；`--format` 固定 `false`（PROFILE-SPEC 已锁）；**`--append`/`--force`/`--cwd`/`--dry-run` 固定 `false`** —— 理由：它们改变**字节落点或数据是否被销毁**，profile 替 agent 做这个决定等于把安全闸门交给配置。**建议把 `--force` 补进 PROFILE-SPEC-v2 §10.1 的固定 `false` 清单**（与 `--dry-run`/`--commit`/`--trusted` 同级）。
- **不适用的 flag**（签名子集，§3.2「flag arity 由签名决定」已允许）：`--limit`（sink 无输出可截断）、`--kill-after`（无子进程）、`--assume-idempotent`（内建命令 `idempotent` 已知）、`--commit`（`save` 不属 L3+）。
- **`--newline` 不进 MVP**：恒写 LF。理由：`auto` 会让同一脚本在三端写出不同字节，违反验收 4（三端读写一致）。需要 CRLF 的场景留 v2，且一旦引入必须 `profile_overridable: false`。

> **⚠ 连带发现（规格缺口）**：`save` 的输出类型是 `nothing`，而 GRAMMAR §2.5 的 seed 集（`string/int/bool/path/record/error/any`）**没有 `null`/`nothing`**；同时 §7 N-19 的 fix 已经引用了 `print`（`let _ = 42` 或 `print 42`）—— 说明「无值输出通道」事实上已被假定存在但未入规格。后果：① `save`/`print` 的签名写不出来；② `cmd | save p'x' | next` 的类型不匹配在 check 期发现不了，会退化成 `any` = **静默**。**建议把 `null`（或 `nothing`）补进 §2.5 seed 集**（见 §D.5 修订建议 2）。

### C.2 stderr 处置：`2> err.txt` 的 fix 写什么？

**lash 里「把 stderr 存文件」这个需求不存在原语对应物，因为 stderr 不是字节流。** 分解需求：

| bash 里 `2> err.txt` 的真实意图 | lash 里的语义 | 写法 |
|---|---|---|
| 失败信息**留档** | 诊断是**值**（`Err{code,message,fix[],span,data}`，C-S4），落盘 = 把值交给 `save` | `try { cmd } catch {\|e\| $e \| save p'err.json' }` |
| 只要成功输出落盘，stderr 别刷屏 | 失败默认短路（C-S5），诊断走结构化通道，非 TTY 默认 machine | `cmd \| save p'out.txt'` |
| 成功输出与失败诊断**都**落盘 | `cmd > out 2> err` 的等价物 | `try { cmd \| save p'out.txt' } catch {\|e\| $e \| save p'err.json' }` |
| 外部命令的**原始 stderr 文本** | 外部命令失败被自动包成 `{exit_code,stdout,stderr} → {code,message,fix,span,data}`（v3 行 383），原始文本在 **`$e.data.stderr`** | `try { cmd } catch {\|e\| $e.data.stderr \| save p'err.txt' }` |

**`2> err.txt` 的 fix[]**：见 §D.2（N-02 修订）。

**不做 `save --stderr <path>`**（Nu 有，且只对 `-r` 有效）。理由：它把「第二条字节输出通道」重新引回语言，直接击穿 C-S4（错误即值）与 C-S5（失败默认短路）。**永久不做**。

**边界（诚实标注）**：外部命令**成功但 stderr 非空**（warning）时，stderr 文本不得静默丢弃（L2）—— 它作为结构化诊断（warning 级）出现在诊断通道，不进值；需要留档时用全局 `--trace`（结构化执行轨迹）。这意味着「成功路径的 stderr 存文件」在 MVP 没有 sink 级写法，这是**有意的**：不把第二路字节流引回语言。

**错误值落盘的安全约束**：`$e | save` 落盘前按 C-X5 做与 `--trace` 相同的秘密 redact（秘密字段替换为 `<redacted>`），并在 `data.redacted: true` 标注 —— 落盘内容可能被 agent 贴进对话，不能成为秘密泄漏面。

### C.3 追加 vs 覆盖：`>>` 的 fix 写什么？

**`>>` 的 fix**：`echo hi | save p'out.txt' --append`（§D.2 N-04）。

`--append` 的语义边界（全部必须写进 `describe save`）：

- 目标不存在 ⇒ **创建**（与 bash `>>` 一致）。
- **非原子**：append 无法用 rename 达成原子性（不能原子地「追加」）。失败时已追加的字节**不回滚**，但错误值必须携带 `data.appended_bytes` 与 `data.path`，让 agent 知道文件被改了多少 —— **响亮 > 假装原子**。
- **`idempotent: false`** ⇒ `--append --retry N` ⇒ `E_RETRY_NON_IDEMPOTENT`，fix「去掉 `--retry`」或「改用覆盖写」。
- `--append` + `--format json` ⇒ `E_SAVE_APPEND_JSON`（单个 JSON 文档不可追加；fix 用 `--format human` 或去掉 `--append`）。
- `--append` + `--force` ⇒ `E_SAVE_FLAG_CONFLICT`（`--force` 的定义是「允许覆盖已存在目标」，append 不覆盖 ⇒ 同时给出是矛盾，不静默取其一）。

### C.4 覆盖已有文件要不要默认保护？静默覆盖算不算 L2 违反？

**默认拒绝（`E_SAVE_EXISTS`），`--force` 才覆盖。**

**静默覆盖是 L2 违反。** 判据：L2 的对象是「agent 会误判发生了什么」。`save p'out.txt'` 静默销毁一个 10MB 的同名文件时，agent 拿到的结果与「写了个新文件」**完全一样**，而旧数据已不可恢复 —— 后果不可见，即「静默做错事」。

三条支撑：

1. **MVP 没有后悔药**：C-X4 把「回收站 / undo journal / 哈希链审计」推 v2，`save` 的覆盖在 MVP **不可逆**。在无 undo 的前提下默认允许覆盖，等于把不可逆数据丢失设为默认行为。
2. **与能力系统同构**：C-X1「默认拒绝」是 lash 的整体姿态；覆盖是破坏性动作，默认拒绝才一致。
3. **意图文本化**：`--force` 出现在源码里 = 破坏性意图在文本上可见、可审计（provenance 记录 `forced: true`）—— 这正是 `--commit` 的语义，**不再叠加 `--commit`**（两个 flag 表达同一件事 = 熵 +1）。

**代价（明确记账）**：agent 迭代「写—改—重跑」时，每次重跑多一轮 `E_SAVE_EXISTS` → `--force`。fix 是一 token、错误在**打开阶段**就失败（见下），不是跑完才失败。

**`E_SAVE_EXISTS` 的 `data`**：`{ path, canonical, existing_bytes, existing_mtime }`；**fix[]**：`save p'out.txt' --force`（覆盖）/ `save p'out.txt' --append`（追加）/ 换路径。

**默认必须是语言级不变量**：v2 加 undo journal 后**也不能翻默认值** —— 否则 `save` 的行为随版本变 = L1 违反。v2 只能让 `--force` 更安全（覆盖前进 undo journal）。

**能力系统是真正的防线**：agent 意外覆盖 `~/.ssh/authorized_keys` 这类问题在鉴权层就被挡掉（`fs.write` 默认拒绝、按路径前缀授权，验收 12），不靠 `--force` 的缺席。

### C.5 二进制输出：`save --raw`？类型化值落盘格式怎么定？

**`save --raw` 不进 MVP。** 理由：lash 有 `binary` 值类型（C-F5），「原样字节」已经由**输入类型**显式表达；再给一个 `--raw` flag 是同一语义两种写法（熵 +1）。Nu 需要 `--raw` 是因为它要绕过「按扩展名找 `to <ext>` 转换器」的隐式推断 —— lash 不做那个推断，所以不需要这个逃生口。

`save --raw p'x'` 的诊断：`E_SAVE_RAW_UNSUPPORTED`（**方言特判**，因为 LLM 会大量生成 Nu 式的 `save --raw`；通用机制 `E_UNKNOWN_FLAG` + 编辑距离会给出 `--retry` 之类无意义候选），fix `save p'x' --format json` 或「`binary` 输入无需 flag」。

**类型化值落盘格式：显式 `--format`，默认 `json`，不看扩展名。**

| 输入类型 | 落盘规则 |
|---|---|
| `binary` | 原样字节。**显式给 `--format` ⇒ `E_SAVE_FORMAT_ON_BINARY`**（不静默忽略：agent 要求的格式没生效就是静默错误） |
| `string` | UTF-8 原样字节，**不补换行**（bash 的 `echo` 隐式补 `\n`，lash 不做隐式添加；需要换行写 `"hi\n"`） |
| `record` / `list` / `table` / 标量 | `--format json`（默认）⇒ **单个 JSON 文档**（table → 对象数组）；`--format human` ⇒ 人类可读渲染，**宽度固定为无限**（不随终端宽度 —— 正面回应 PowerShell `Out-File` 的 80 列截断坑） |

- **为什么复用 `--format json|human`**：`--format` 已是 C-D7 双通道、已是每命令 flag（§5.1）、PROFILE-SPEC-v2 已把它固定为 `profile_overridable: false`。`save` **不新增任何格式词汇**。
- **默认固定 `json`，不随 TTY 变**：C-D7 的「非 TTY 默认 machine」是给**终端显示**用的；落盘不是显示，TTY 不该影响文件字节。
- **为什么不由扩展名推断**：Nu 的 `find_converter` 按后缀挑 `to json`/`to toml`（找不到才报 `cant_serialize_to_file`）。这是「文件名决定内容格式」的隐式约定，LLM 写错后缀就会写出与预期不同的格式 —— 与 v3 M11「删除自动 JSON 探测」同一类问题。lash：**格式只由 `--format` 与输入类型决定**。
- `csv` / `jsonl` / `nuon` / 自有无损格式：**v2**（`to`/`from` 全生态，GRAMMAR §9）。

### C.6 能力鉴权：路径参数如何被鉴权？与 C-P2 规则 5 如何衔接？

**鉴权对象恒为 `path` 值，不是字符串。** 这是 R4 的理由：位置参数类型是 `path`（`p'...'` / `path(...)` / `$var:path`）；`save out.txt`（裸词 = `string`）⇒ `E_SAVE_PATH_NOT_TYPED`，fix `save p'out.txt'`。若允许 `string`，鉴权就必须先猜「这个字符串是不是路径」= 隐式转换 = L1 违反 + C-P2 规则 5 明令禁止的「对 native 字符串鉴权」。

**流程（与 C-P2 规则 5 衔接）**：

1. 参数求值 → `path` 值（双表示：`root + components[]`）。
2. PAL 规范化：解 `..`、按 `platform.case_sensitive(path)` 能力查询做大小写归一（C-P5）、解 symlink。
3. **两段鉴权**（本文件的补充）：① 未解 symlink 的逻辑路径；② 解 symlink 后的 canonical 路径；两段都通过才放行。
   > v3 C-P2 规则 5 说「已解 symlink」，但**没说 symlink 解析本身要鉴权、也没说中间态要鉴权**。不补这一条，`workspace:/src/link → ~/.ssh/authorized_keys` 就是绕过口。建议回灌 v3。
4. 两阶段 deny 优先（C-X1）：所有 deny 规则全求值、任一命中即拒绝；其余按声明顺序首匹配（同位置 ask 优先 allow）。
5. 通过后 `native()` 序列化 → 交给 OS。

**`save` 的 `fs.write` 鉴权节点是三个，不是…一个**：

| 节点 | 路径 | 为什么 |
|---|---|---|
| 目标 | `<target canonical>` | 真正的写入对象 |
| **临时文件** | `<parent>/.<name>.<call-id>.lash-tmp` | 原子写要创建它 |
| **rename** | `rename(<temp> → <target>)` | 替换动作本身 |

**⚠ 本节最重要的发现：原子写把「文件写权限」升级为「父目录写权限」。** 只授予单文件 `fs.write workspace:/src/out.txt` 的策略**不足以**运行 `save`（临时文件与 rename 都需要父目录的写权限）。策略作者必须知道这一点：

- **临时文件路径必须单独鉴权，不能假定 glob 覆盖**：`fs.write workspace:/src/*.txt` **不匹配** `out.txt.lash-tmp-x`。三个节点各自作为独立 IR 写节点裁决（C-X1 的粒度正是「IR 中每个写节点」）。
- 被拒时的 `data.denied` 必须列出**具体节点**：`[{effect:"fs.write", node:"temp", path:"workspace:/src/.out.txt.7f3a.lash-tmp"}]`，fix「授权父目录 `fs.write workspace:/src/**`（`save` 的原子写需要父目录写权限）」。
- 验收 5b（`/c/src/x` / `C:\src\x` / `workspace:/src/x` 三写法判定一致）不受影响 —— 规范化仍在鉴权之前。

**`--dry-run` 的 effect 是 `fs.read`**（只读探测），因此预演在只读策略下也能跑。

**审计与秘密**：provenance 记录 effects、policy decision、approver、`forced` 标记（C-X6）；`--trace`/`--explain` 只记 path + bytes + sha256，**不记写入内容**（C-X5）。

### C.7 流式半截文件：上游失败时已写了一半的文件怎么办？（最难的问题）

**问题**：pipe 到 `save` 时上游失败（C-S5 fail-fast），已写了一半的文件 = **静默损坏** —— 目标路径上的文件看起来完整，缺数据，下游/下一次读取无法分辨。

**解法：同目录临时文件 + fsync + 原子 rename（create 与 `--force` 一律如此）。**

```
1. stage 初始化期（消费上游第一个值之前）：目标路径检查 + 三节点鉴权 + 父目录存在性
2. 写 <parent>/.<name>.<call-id>.lash-tmp
3. 上游 Err / 取消 / 预算越界 ⇒ 删临时文件，目标文件原样（从未被触碰）
4. 全部写完 ⇒ flush + fsync ⇒ rename(temp → target)
5. rename 失败（Windows 目标被占用等）⇒ Err(IoError) + data.temp_path；不静默退化为就地写
```

**为什么这个机制值得进 MVP —— 一个机制解三个问题**：

1. **消灭半截目标文件**：目标路径上要么是旧内容、要么是完整新内容，不存在中间态。
2. **让 `--force` 的覆盖在失败时退化为「未发生」**：这是 C.4 敢把 `--force` 作为唯一破坏性开关的**前提** —— 覆盖只在**成功**时才真正销毁旧内容。
3. **顺带修好「读写同一路径」这个经典陷阱**：bash 的 `sort f > f` 会先截断自己正在读的文件；temp+rename 下 `open p'f' | ... | save p'f' --force` 是安全的（读旧 → 写 temp → rename）。

**代价与边界（全部必须写进规格）**：

| 代价 | 处置 |
|---|---|
| **能力面升级**（文件 → 父目录） | 见 C.6：三节点单独鉴权；写进 GRAMMAR §5.3 |
| **目标是 symlink** | rename 会**替换 symlink 本身**而非它指向的文件 = 静默语义改变 ⇒ **默认拒绝** `E_SAVE_TARGET_IS_SYMLINK`，fix 给出解析后的真实路径 |
| **Windows 目标被占用** | `MoveFileExW(MOVEFILE_REPLACE_EXISTING)` 遇共享冲突失败 ⇒ `Err(IoError)` + `data.reason:"target-in-use"`，fix「关闭占用进程后重试」。**比 bash 的就地写更好**：bash 会直接写进被占用的文件 |
| **ACL / 权限位 / 硬链接不保留** | rename 后文件属性由目录默认决定。**已知代价**，写进 `--force` 的语义文档；需要保留则先 `cp` 备份。v2 可复制原 ACL |
| **磁盘双份占用** | 临时文件与目标同目录同卷 ⇒ rename 原子；跨卷 rename 非原子，故**临时文件必须同目录** |
| **`--append` 无法原子** | 追加是唯一非原子模式；失败时**不回滚**，但错误值必须带 `data.appended_bytes` + `data.partial: true`，fix 给出恢复路径（`--force` 重写整份 / 接受并说明）。**不假装原子 = 不违反 L2；假装原子才违反** |
| **临时文件清理失败** | 原始错误保持为主错误（不掩盖根因，L3），`data.cleanup:"failed"` + `data.temp_path`，fix「`rm <temp_path>`」 |

**与 C-S5 / RESOURCE-CONFIG 的衔接**：staging 把副作用的**可观察性**推迟到提交点（rename）。RESOURCE-CONFIG-SPEC §1.4.1 B2「不回滚已发生的下游副作用」需要限定为「**已提交**的副作用」—— 未提交的 staging 副作用必须回滚（删临时文件）。建议回灌。

**早失败**：`save` 的目标路径检查（存在性、鉴权、父目录）必须在**消费上游第一个值之前**完成，否则 `expensive-cmd | save p'out.txt'` 会白跑整条上游。

**空输入 ≠ 无操作**：输入为空列表/空字符串时，覆盖模式仍**创建/截断**目标为 0 字节（bash `> f` 语义），plan 与审计记录 `bytes: 0`。把空值当成「什么都不做」是静默。

### C.8 `--dry-run` 对 `save` 的语义

**做**（只读探测，零写副作用）：

1. 路径类型检查、flag 冲突检查（与真实执行**共享同一校验路径**，C-A4）。
2. **能力策略判定**（纯计算）—— 必须出现在 plan 里。预演通过而真跑被拒 = **预演撒谎**。
3. 父目录是否存在（`stat`）、目标是否存在/类型（`stat`）。
4. **报告「将覆盖 X」**：`{action:"create"|"overwrite"|"append", path, canonical, existing_bytes?, existing_mtime?, effects:["fs.write"], policy:"allow"|"deny", temp_path?, atomic:true|false}`。
5. 输入类型 vs `--format` 的序列化可行性。

**不做**：创建父目录、创建临时文件、rename、fsync、任何试写。

**诚实性（关键）**：`writable: "unknown"` —— **可写性不能靠 stat 可靠判断**（ACL、只读属性、文件锁、磁盘满）。预演只给三类确定性结论（已存在 / 父目录缺失 / 策略拒绝），可写性由 apply 时的 OS 裁决。**不把「未执行」伪装成「已验证」**。

**不哈希旧内容**：报 `existing_bytes` + `existing_mtime` 即可；算 sha256 要读整个旧文件（大文件 = 预演产生大量读副作用，与「预演轻量」冲突）。v2 可加 `--verify`。

**作用域（GRAMMAR 必须澄清）**：`--dry-run` 是**每命令** flag（§5.1），所以 `expensive | save p'x' --dry-run` **只预演 `save`，上游照常执行**。要预演整条管道需给每个 stage 加 `--dry-run`；全局 `--dry-run` 留 v2。**这条必须写进 GRAMMAR**，否则 agent 会误以为「加了 `--dry-run` 整条管道就安全」。

### C.9 幂等性：`save` 的 `idempotent` 是什么？覆盖同一内容算幂等吗？与 `--retry` 的关系

**幂等性定义在终态上，不在「是否发生 IO」上**（C-A5 的期望状态命令风格）。因此：

- **`save`（create）`idempotent: true`**：重复执行的**文件系统终态相同**（第二次得 `E_SAVE_EXISTS`，但状态与第一次成功时一致 —— 状态幂等，返回值不幂等）。
- **`save --force` `idempotent: true`**：**「覆盖同一内容」算幂等** —— 终态 = 「path 的内容 = 序列化(input)」，重复执行终态不变，即使每次都真的写了盘。幂等 ≠ 无副作用。
- **`save --append` `idempotent: false`**（flag 级覆盖）：重复追加改变终态。

**需要一条小的规格扩展**：幂等性声明可被 **flag 级覆盖**（`describe` 输出 `idempotent_overrides: {"--append": false}`），`check` 读**有效 flag 集**判定。理由：不扩展就只能把 `save` 整体声明为 `false`（则 `--retry` 对最常见的写场景被禁，IO 错误无法重试）或整体 `true`（则 `--append --retry 3` 静默通过 = 重复追加 = 数据损坏）。**扩展的代价是一个 schema 字段 + 一条 check 规则；不扩展的代价是静默数据损坏。** 见 §D.5 修订建议 6。

**与 `--retry` 的关系**：

- `--append` + `--retry > 0` ⇒ `E_RETRY_NON_IDEMPOTENT`（§5.6 既有规则，只是幂等性来源变成 flag 级）。
- create / `--force` + `--retry`：安全，因为失败不留痕（临时文件已清理，重试重新走 temp+rename）。**`--retry > 0` 时 `save` 必须先物化输入**（否则无法重放一次性流），物化上限 = `--budget`（默认不限，与 §5.2「默认值全为不限」一致）；求值策略由 flag 显式决定 = L1 干净。
- 已知边界：第一次 rename 成功但报告失败（极端）→ 重试得 `E_SAVE_EXISTS`，状态正确、错误响亮，可接受。
- 内建命令 ⇒ `idempotent` 已知 ⇒ 不会有 `E_RETRY_IDEMPOTENCY_UNKNOWN`；`--assume-idempotent` 对 `save` 不适用。

### C.10 合并输出：`2>&1` 的等价需求在 lash 里怎么表达？

**lash 没有两条字节流可合并** —— 管道里只有类型化值，stderr 是结构化诊断而非第二路字节流。`2>&1` 的需求在 lash 里拆成三种：

| bash 意图 | lash 写法 |
|---|---|
| 失败也要继续往下走 | `try { ls } catch {\|e\| handle $e }` —— 把 `Err` 转成**值**继续走管道 |
| 成功输出与失败诊断都落盘 | `try { ls \| save p'out.json' } catch {\|e\| $e \| save p'err.json' }` |
| 成功输出与诊断写进**同一个**文件 | MVP 用上面两条 + 同一目录；或用全局 `--trace` 的结构化轨迹 |

**`ls 2>&1` 的 fix[]**：见 §D.2（N-03 修订）。注意 GRAMMAR §7 N-03 现有 fix 是「移除；stderr 已在结构化诊断中」—— **「移除」不是可执行的替代写法**，应替换为 §D.2 的三条。

**`tee` 呢**（`cmd | tee log.txt | cmd2`）？lash 不做 `tee`（v2）。`cmd | tee p'log.txt' | next` 在 lash 里是 `E_UNKNOWN_COMMAND`，fix：`let v = cmd ; $v | save p'log.txt' ; $v | next`（值不可变 + `let` 绑定已覆盖；代价是物化，受 `--budget` 约束，牺牲流式 —— 诚实标注）。

---

## D. 结论

### D.1 推荐方案

**方案 5 = 方案 1（`| save p'path'`）+ 配套规则 R1–R5。**

- `save` **进 MVP**，作为内建命令（不是语法）。
- `o>` / `e>` 家族 **永久拒绝**（运算符无签名 ⇒ effect / 幂等 / 鉴权 / `describe` 全部无处安放；且 `o`/`e` 准保留字削弱 C-S8）。
- 方案 2（`to file` / `write`）**拒绝**（多词命令名要改文法 + 提前拉进 v2 的 `to` 家族 + 与 v3 既有 fix 文案不一致）。
- 方案 4（不支持 sink）**拒绝**（唯一真正击穿 L3 与 C-X1 的选项）。

### D.2 完整 fix[] 文案

诊断形状（§4.5）：`{ code, message, fix[], span, data }`。`fix[]` 的每一项都是**可直接粘贴执行的 lash 片段**（`#` 之后是注释）。

#### N-01 · `echo hi > out.txt`（stdout 重定向）

```json
{
  "code": "E_REDIRECT_UNSUPPORTED",
  "message": "`>` 在 lash 中恒为比较运算符，从不表示重定向（一个符号一个含义，C-S8）。它出现在命令参数位置，右侧 `out.txt` 看起来是文件名 —— 如果意图是「把 `echo hi` 的结果写进 out.txt」，lash 的写法是把值管道给 `save`：`save` 默认只创建，目标已存在会报 E_SAVE_EXISTS（不静默覆盖）。",
  "fix": [
    "echo hi | save p'out.txt'",
    "echo hi | save p'out.txt' --force     # 目标已存在、确实要覆盖（原子替换；失败时旧内容完好）",
    "echo hi | save p'out.txt' --append    # 目标是日志、要保留旧内容"
  ],
  "span": "`>` 的位置",
  "data": { "kind": "stdout", "operator": ">", "detected_rhs": "out.txt", "sink": "save" }
}
```

> 解析期不知道 `out.txt` 是否已存在（不查文件系统），所以 fix 给三条而非一条。

#### N-02 · `echo hi 2> err.txt`（stderr 重定向）

```json
{
  "code": "E_REDIRECT_UNSUPPORTED",
  "message": "lash 没有 stderr 字节通道：诊断是结构化错误值 `{code,message,fix[],span,data}`，不是第二个输出流。`2>` 在 lash 中是 `int(2)` 后跟比较运算符 `>`，在参数位置不合法。若要把失败诊断留档，写的是错误值；若只要成功输出落盘，什么都不用写 —— 失败默认短路，诊断走结构化通道。",
  "fix": [
    "echo hi | save p'out.txt'                                                     # 只要成功输出落盘",
    "try { echo hi } catch {|e| $e | save p'err.json' }                            # 把结构化诊断落盘",
    "try { echo hi | save p'out.txt' } catch {|e| $e | save p'err.json' }          # 成功输出与失败诊断都落盘",
    "try { echo hi } catch {|e| $e.data.stderr | save p'err.txt' }                 # 只要外部命令的原始 stderr 文本"
  ],
  "span": "`>` 的位置",
  "data": { "kind": "fd", "fd": 2, "operator": "2>", "detected_rhs": "err.txt", "sink": "save",
            "note": "lash 不提供 save --stderr：stderr 是值不是流" }
}
```

#### N-03 · `ls 2>&1`（合并输出）

```json
{
  "code": "E_REDIRECT_UNSUPPORTED",
  "message": "lash 不合并字节流：管道里只有类型化值，stderr 是结构化诊断而非第二路字节流。`2>&1` 在 lash 中是 `int(2)` `>` `&` `int(1)`，其中 `&` 不属于本语言。",
  "fix": [
    "ls                                                                         # 成功值直接流过；失败默认短路（C-S5）",
    "try { ls } catch {|e| handle $e }                                          # 失败也要继续往下走",
    "try { ls | save p'out.json' } catch {|e| $e | save p'err.json' }           # 成功输出与失败诊断都落盘"
  ],
  "span": "`>` 的位置",
  "data": { "kind": "merge", "operator": "2>&1", "sink": "save" }
}
```

#### N-04 · `echo hi >> out.txt`（追加）

```json
{
  "code": "E_REDIRECT_UNSUPPORTED",
  "message": "`>>` 在 lash 中是两个相邻的比较运算符 `>` `>`，在参数位置不合法。lash 没有追加重定向运算符；追加是 `save` 的一个 flag。",
  "fix": [
    "echo hi | save p'out.txt' --append",
    "echo hi | save p'out.txt' --force     # 若其实是想覆盖"
  ],
  "span": "第一个 `>` 的位置",
  "data": { "kind": "append", "operator": ">>", "detected_rhs": "out.txt", "sink": "save",
            "note": "--append 非原子且 idempotent: false，不能与 --retry 同用" }
}
```

#### 其它形状（同一码，`data.kind` 区分）

| 输入形状 | `data.kind` | fix 首选 |
|---|---|---|
| `cmd < file` | `stdin` | `open p'file' \| cmd`（source 侧，见 D.5 修订 13） |
| `cmd &> file` / `cmd &>> file` | `merge` | N-03 的三条 |
| `cmd 2>> file` | `fd-append` | N-02 的第 2/4 条 |
| `cmd >\| file` | `clobber` | `cmd \| save p'file' --force` |
| `cmd <<EOF` / `<<<` | `heredoc` | 用字符串字面量或变量 |
| `Out-File` / `Set-Content` / `Tee-Object` | （`E_UNKNOWN_COMMAND` + 方言映射表） | `save` |

### D.3 新增错误码

| 码 | 期 | tag | 触发 | fix 方向 |
|---|---|---|---|---|
| `E_REDIRECT_UNSUPPORTED` | 解析期 | — | arg 位置的 `>` / `<` 及其变体（已有码，本文件补 `data.kind` 与判定规则） | §D.2 |
| `E_SAVE_PATH_NOT_TYPED` | check | `InvalidInput` | 位置参数不是 `path` 类型 | `save p'out.txt'` / `save (path $name)` |
| `E_SINK_NOT_LAST` | check | `InvalidInput` | `save` 之后还有 stage | 移到管道末尾 / `let` 绑定后分两条 |
| `E_SAVE_FLAG_CONFLICT` | check | `InvalidInput` | `--force` + `--append` | 去掉其一 |
| `E_SAVE_APPEND_JSON` | check | `InvalidInput` | `--append` + `--format json` | `--format human` 或去掉 `--append` |
| `E_SAVE_RAW_UNSUPPORTED` | check | `InvalidInput` | `save --raw`（Nu 方言） | `save p'x' --format json`；`binary` 输入无需 flag |
| `E_SAVE_EXISTS` | 运行时 | `InvalidInput` | 目标已存在且无 `--force`/`--append` | `--force` / `--append` / 换路径 |
| `E_SAVE_PARENT_MISSING` | 运行时 | `NotFound` | 父目录不存在（**不自动创建**） | 先创建目录（见 D.5 修订 13） |
| `E_SAVE_TARGET_IS_DIR` | 运行时 | `InvalidInput` | 目标是目录 | 换路径 |
| `E_SAVE_TARGET_IS_SYMLINK` | 运行时 | `InvalidInput` | 目标本身是 symlink（rename 会替换链接本身） | 写解析后的真实路径 |
| `E_SAVE_SAME_FILE` | 运行时 | `InvalidInput` | 上游 `data_source` 与目标同一 canonical path | 换路径 / 先 `let` 物化 |
| `E_SAVE_FORMAT_ON_BINARY` | 运行时 | `InvalidInput` | `binary` 输入 + 显式 `--format` | 去掉 `--format` |
| `E_CAPABILITY_DENIED` | 运行时 | `PermissionDenied` | 能力系统拒绝（**填补现有 E_* 表没有能力拒绝码的空缺**） | 授权父目录 `fs.write` / 换路径 |

不新增 tag（复用 §4.1 的 `IoError` / `PermissionDenied` / `InvalidInput` / `NotFound`）。临时文件清理失败不新增码：`IoError` + `data.cleanup:"failed"` + `data.temp_path`。

### D.4 L2 自检：本方案是否引入新的静默错误

| 新引入的风险 | 保证 |
|---|---|
| 上游中途失败留下半截目标文件 | R2：temp + fsync + 原子 rename；失败删 temp，目标原样 |
| 靠文件扩展名猜落盘格式 | R3：格式只由 `--format` 与输入类型决定；`binary` + 显式 `--format` 报错 |
| 落盘字节随终端宽度变（PowerShell 80 列坑） | R3：`--format human` 宽度固定为无限；默认 `json` 不随 TTY |
| `nothing` 静默流入下游 | R1：`E_SINK_NOT_LAST` |
| 覆盖已有文件静默丢数据 | C.4：默认拒绝，`--force` 显式 |
| rename 静默替换 symlink | `E_SAVE_TARGET_IS_SYMLINK` |
| `open x \| save x` 自截断 | temp+rename 使其安全 + `E_SAVE_SAME_FILE` 兜底 |
| `--append` 失败留下半截追加 | 错误值必带 `appended_bytes` + `partial: true`（不假装原子） |
| 空输入被当成「什么都不做」 | 空值仍创建/截断 0 字节，plan 与审计记录 `bytes: 0` |
| 预演说 OK、真跑被拒 | `--dry-run` 必须做能力策略判定并把 `policy` 写进 plan |
| 预演说可写、apply 失败 | `writable: "unknown"`，不把未执行伪装成已验证 |
| 错误值落盘泄漏秘密 | 落盘前按 C-X5 redact，`data.redacted: true` |

### D.5 GRAMMAR.md 修订建议（逐节）

| # | 节 | 修订 |
|---|---|---|
| 1 | **§1.3**（行 60–70） | 补 **R5 判定规则**：`>`/`<` 出现在 command-call 的 **arg 序列位置**（前一个 arg 已归约、不在括号/表达式上下文）⇒ `E_REDIRECT_UNSUPPORTED`；出现在**表达式操作数位置** ⇒ 比较运算符。形状表：`>`+`(bare-word\|string\|path-literal\|var-ref)` ⇒ `data.kind:"stdout"`；`>` `>` ⇒ `append`；`int` `>` ⇒ `fd`；`int` `>` `&` `int` ⇒ `merge`；`<` ⇒ `stdin`。**2/4-token 前瞻，不新增 token**（`>>` 不进 token 集） |
| 2 | **§2.5**（行 190–199） | seed 集补 **`null`**（或 `nothing`）：`save`/`print` 的输出类型需要它；否则 `cmd \| save p'x' \| next` 的类型不匹配退化成 `any` = 静默。**这是本文件发现的第二个规格缺口** |
| 3 | **§3.1**（行 205–217） | 增补「sink stage 必须是管道末段」+ `E_SINK_NOT_LAST`（check 期） |
| 4 | **§4.1** | 无新 tag（复用既有 12 个） |
| 5 | **§5.1**（行 388–395） | ① 澄清 **`--dry-run` 的作用域是该 stage，不含上游**（`expensive \| save p'x' --dry-run` 上游照跑）；② 说明每命令 flag 集是签名的子集（`save` 不接受 `--limit`/`--kill-after`/`--assume-idempotent`/`--commit`） |
| 6 | **§5.3**（行 419–427） | `fs.write` 补：**`save` 的原子写需要目标父目录的 `fs.write`（临时文件创建 + rename）；临时文件路径必须作为独立 IR 写节点单独鉴权，不能假定 glob 覆盖** |
| 7 | **§5.4** | `describe` 输出增加 `atomicity` 与 `idempotent_overrides` 字段 |
| 8 | **§5.6**（行 444–449） | 幂等性声明可被 **flag 级覆盖**；`--append` 声明 `idempotent: false` ⇒ `--append --retry N` ⇒ `E_RETRY_NON_IDEMPOTENT` |
| 9 | **§6.2**（行 467–478） | L2 表新增 4 行：半截文件（temp+rename）、猜格式（`--format` 显式）、`nothing` 流入下游（`E_SINK_NOT_LAST`）、symlink 被替换（`E_SAVE_TARGET_IS_SYMLINK`） |
| 10 | **§6.3** | O-01 的 L3 缺口改为**已闭合**，指向本文件 |
| 11 | **§7** | P-31 去掉「暂定」；新增 golden：P-44 `ls \| save p'out.json'`、P-45 `ls \| save p'out.txt' --force`、P-46 `ls \| save p'log.txt' --append`、P-47 `try { ls } catch {\|e\| $e \| save p'err.json' }`；新增反例：N-26 `ls \| save p'out.txt' \| first 5` → `E_SINK_NOT_LAST`、N-27 `save out.txt` → `E_SAVE_PATH_NOT_TYPED`、N-28 `ls \| save p'out.txt'`（已存在）→ `E_SAVE_EXISTS`、N-29 `ls \| save p'out.txt' --append --retry 3` → `E_RETRY_NON_IDEMPOTENT`、N-30 `ls \| save p'out.txt' --raw` → `E_SAVE_RAW_UNSUPPORTED`、N-31 `ls \| save p'out.txt' --append --format json` → `E_SAVE_APPEND_JSON`、N-32 `ls \| save p'link' --force`（目标是 symlink）→ `E_SAVE_TARGET_IS_SYMLINK`。golden 68 → **76** 条 |
| 12 | **§8 D-01** | 裁决从「暂定」改为**定案**：`save` 进 MVP，是唯一 sink 命令；备选 ② `o>`/`e>` 家族**永久拒绝**（理由：运算符无签名） |
| 13 | **§9** | 新增：`o>`/`e>` 家族（**永久不做**）· `save --stderr`（**永久不做**）· `tee`（v2）· `save` 回执 receipt（v2）· `--newline`（v2，须 `profile_overridable: false`）· `csv`/`jsonl` 格式（v2） |
| 14 | **§10** | O-01 标记为**已解决**并指向本文件；新增三个开放问题（见下） |
| 15 | **§13** | ADR 0001 现在可以落，附本文件为依据 |

**新增开放问题（不阻塞 `save`，但影响 fix 强度）**：

- **O-11**：`null`/`nothing` 是否进 seed 集？—— **阻塞**（决定 `save`/`print` 的签名能否表达、`E_SINK_NOT_LAST` 能否在 check 期判定）。
- **O-12**：source 侧 `open` 与可移植 `mkdir` 是否与 `save` 对称进 MVP？—— 不阻塞 `save`，但 `cmd < file` 的 fix 与 `E_SAVE_PARENT_MISSING` 的 fix 需要它们，否则是弱 L3。
- **O-13**：`echo` / `print` 是否进 MVP（内建、value-producing）？—— 不阻塞，但 §D.2 的 fix 文案假定 `echo hi` 产出可写的 string/binary；若 `echo` 是外部命令且边界协议默认按 JSON 解析，`echo hi` 会 `ParseError`，fix 需改用字面量。

### D.6 是否升 ADR

**是。** `docs/adr/0001-sink-save.md`（GRAMMAR §13 已规划 0001 = D-01）。

理由：① D-01 在 §8 已标「需 ADR ✅」；② 本裁决**永久否决**一个选项（`o>`/`e>` 家族）与**新增**一个内建命令 + 12 个错误码 + 1 条 flag 级幂等规则 + `null` 进 seed 集；③ `E_*` 码一经发布即跨版本稳定（§4.5），属于不可逆契约。

### D.7 需要回灌的上游文档

| 文档 | 位置 | 回灌内容 |
|---|---|---|
| FINAL-REPORT-v3.md | C-P2 规则 5 | 补「symlink 解析本身要鉴权；逻辑路径与解析后 canonical 路径两段都鉴权」 |
| FINAL-REPORT-v3.md | C-S10 / C-S6 | 确认 `save` 与 `print` 进 MVP（fix 文案已引用） |
| RESOURCE-CONFIG-SPEC.md | §1.4.1 B2 | 「不回滚已发生的下游副作用」限定为「**已提交**的副作用」；未提交的 staging（临时文件）必须回滚 |
| PROFILE-SPEC-v2.md | §10.1 | 固定 `false` 清单补 `--force`（安全闸门类） |
| RESOURCE-CONFIG-SPEC.md | §A5 | `save` 的 `--cwd` 固定 `false`（改变字节落点） |

---

## 附：本文件未回答的问题（明确边界）

- **source 侧**（`open` / `<` / heredoc）：不在 O-01 范围。`cmd < file` 的 fix 指向 `open`，其签名待 O-12。
- **外部命令如何产出 `binary`**：属边界协议（生产者命令的 `--format raw`），不是 `save` 的 flag。
- **`save` 的回执**（返回 `{path, bytes, sha256}` 而非 `nothing`）：v2。MVP 靠 `--trace`/审计 provenance 提供写证据。
- **v2 的 `to`/`from` 生态与 `csv`/`jsonl`/自有无损格式**：`save` 的 `--format` 值集随之扩展，`--format` 仍固定 `profile_overridable: false`。
