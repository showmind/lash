# lash MVP 语法规格（草案 v1）

> **状态**：草案，待评审。评审通过前不得据此实现 lexer/parser。
> **上游**：[FINAL-REPORT-v3.md](research/FINAL-REPORT-v3.md)（§2.1–2.4 共识、§5.1 MVP 26 条、§5.2 v2、§5.3 不做）、[PHILOSOPHY.md](../PHILOSOPHY.md)（L1/L2/L3、§5.5 语言厚度）、[RESOURCE-CONFIG-SPEC.md](research/RESOURCE-CONFIG-SPEC.md)（预算 flag 族、退出码、check 规则）、[PROFILE-SPEC-v2.md](research/PROFILE-SPEC-v2.md)（`profile_overridable`、flag 作用域）
> **范围**：只覆盖 MVP。v2 特性在 §9 明确列出，防误实现。
> **厚度**：取薄（PHILOSOPHY §5.5）。不为「完整性」引入 MVP 之外的语法面。

---

## 0. 本文档解决什么问题

v3 有 46 条共识特性，但只有零散示例，**没有形式文法**。没有文法就写 lexer/parser 必然返工——前几轮评审抓出的 Blocker 全部是「自身不变量被自己的细节击穿」，而文法是最容易藏这种矛盾的地方。

本文档交付四件事：

1. **形式文法**（§1–§5）：EBNF，覆盖 MVP 子集
2. **硬约束条款**（§6）：L1/L2/L3 与 C-S1/C-S2/C-S8 逐条说明「文法如何保证」
3. **golden 样例**（§7）：68 条（43 合法 + 25 反例），每条带期望 code 与 fix
4. **裁决与开放问题**（§8、§10）：非显然选择显式裁决；阻塞项标出

---

## 1. 词法

### 1.1 编码与空白

- 源文件必须是 **UTF-8**（无 BOM 容忍：有 BOM 则 `E_BOM` 报错，fix「另存为 UTF-8 无 BOM」）。
- 内部统一 **LF**；读入时 CRLF→LF 归一（C-P4）。**裸 CR 视为非法**（`E_BARE_CR`）。
- 空白（空格/Tab）仅作分隔符，不承载语义。行尾空白忽略。
- **换行是语句分隔符**（§3.1）。行尾无续行符。

### 1.2 词法单元

```ebnf
token        = keyword | ident | literal | operator | flag | short-flag | opaque-word | comment ;

keyword      = "let" | "var" | "try" | "catch" | "match"
             | "and" | "or" | "not" | "true" | "false"
             | "import" | "use" | "with-env" ;

ident        = ident-start , { ident-cont } ;
ident-start  = ALPHA | "_" ;
ident-cont   = ALPHA | DIGIT | "_" | "-" ;

flag         = "--" , ident ;                  (* --timeout、--retry-on … *)
short-flag   = "-" , flag-body ;               (* 定义见 §1.5；-l、-rf、-5s *)

operator     = "|" | "||" | "&" | "&&" | ";" | "(" | ")" | "[" | "]" | "{" | "}" | ","
             | "=>" | "==" | "!=" | "<=" | ">=" | "<" | ">"
             | "+" | "-" | "*" | "/" | "%"
             | "=" | "." | "?" | "$" ;

comment      = "#" , { ANY-EXCEPT-NEWLINE } , [ NEWLINE ] ;
```

**关键字保留**：`let var try catch match and or not true false import use with-env` 不可作标识符或命令名（§8 D-10）。

**`ident` 允许 `-`**：为让 `with-env`、`retry-on` 这类名字无需引号。代价：`a-b` 在表达式位置是标识符而非减法——减法必须写 `a - b`（两侧空格）或 `(a) - b`。**这是有意的**：shell 语境下 `a-b` 作为名字的频率远高于作为减法，agent 语料亦然（`ls -l`、`git commit --no-verify`）。见 §8 D-02。

### 1.3 保留为「运算符或定界符」因而**永不**是裸词的字符

以下字符**只能**是运算符或定界符，词法上不可能成为命令参数：

```
|  ;  (  )  [  ]  {  }  ,  <  >  &  *  ?  $  =  "  '
```

这是 C-S8「一个符号一个含义」的**词法级保证**：因为 `>` 被词法强制为运算符，它**在结构上不可能**被静默当成普通参数。`echo hi > file` 必然在解析期报错（§7 N-01），而不是像 Nushell 那样返回 `["hi", ">", "file"]`。

**`&` / `&&` / `||` 不属于本语言**：词法上可识别（因此能给出针对性的错误码），但解析期一律报错（§6.4、N-10 N-11）。`"` 与 `'` 是字符串定界符（§2.1），不是运算符。

### 1.4 裸词（bare word）

命令参数里的无引号词，用于 `src/main.rs`、`user@host`、`foo-bar`、`v1.2` 这类高频形态。

```ebnf
bare-word    = word-start , { word-cont } ;
word-start   = ALPHA | DIGIT | "_" | "." | "/" | "~" ;
word-cont    = ALPHA | DIGIT | "_" | "-" | "." | "/" | ":" | "@" | "%" | "~" ;
```

**`\` 不在 word-cont 中**——这是刻意的：Windows 路径 `C:\Users\x` 作为裸词会与转义语义纠缠。文法不允许它，改为强制 `p'C:\Users\x'`（§2.4）。见 §8 D-03。

**裸词不得以 `-` 开头**（那是 flag），**不得包含 `*` 或 `?`**（那是运算符；glob 必须显式，§6.2）。

**`+` 不在 word-cont 中**（与 `-` 不对称，刻意）：`a-b` 作为名字在 shell 语境高频（`foo-bar`、`retry-on`），`a+b` 不是。`a+b` 会解析失败而非静默成为裸词——加法与「名字」之间不留歧义（L2）。

**数字歧义消除**：裸词若整体匹配数字/时长/文件大小文法（§2.2），则按字面量解析；否则才是裸词。`30s` 是 duration，`30x` 是裸词。

### 1.5 单横线短 flag：一律透传

**lash 只解释 `--long` flag，单横线 `-x` 一律是不透明 argv 词，lash 从不解释**（§8 D-15）。

```ebnf
short-flag   = "-" , flag-body ;
flag-body    = ( ALPHA | "_" ) , { word-cont }           (* -l、-rf、-abc *)
             | DIGIT , { DIGIT } , word-cont , { word-cont } ;   (* -5s、-3n：数字开头但**含非数字** *)
opaque-word  = "-" ;                                    (* 单独一个 -：stdin 惯例 *)
```

**词法判定顺序（最长匹配 + 整体匹配）**：

1. 整个 token 完整匹配 `int` / `float` / `duration` / `filesize` 文法 → **字面量**（`-5` 是 `int(-5)`）
2. 以 `-` 开头但不完整匹配上述文法 → **short-flag**（`-5s`、`-l`、`-rf`）
3. 匹配 `bare-word` → 裸词
4. 否则 → 词法错误

**这条规则消灭一个静默错误**：若按「`-` + 数字 = 负数字面量」无脑最长匹配，`-5s` 会切成 `int(-5)` + 裸词 `s` 两个 token，序列化成 argv 就是 `["-5", "s"]`——**两个参数而非一个**，且不报错（L2 违反）。整体匹配规则让它成为**一个**不透明词。

`--` 单独出现是**flag 终止符**，其后全部为不透明 argv（§8 D-07）；单独一个 `-` 是不透明词（stdin 惯例）。

---

## 2. 字面量

### 2.1 字符串：三个形式，两个正交轴

| 形式 | 插值 | 转义 | 用途 |
|---|---|---|---|
| `"..."` | ✅ | ✅ | 需要插值或转义 |
| `'...'` | ❌ | ✅ | 不插值但允许转义 |
| `r'...'` | ❌ | ❌ | 原样：反斜杠即反斜杠 |

两个正交轴：**插值**（仅 `"`）与**转义**（除 `r'` 外）。见 §8 D-04。

```ebnf
string       = interp-string | plain-string | raw-string ;
interp-string = '"' , { interp-part } , '"' ;
interp-part  = STRING-CHARS | escape | interpolation ;
interpolation = "$" , ident | "${" , expr , "}" ;
plain-string = "'" , { STRING-CHARS | escape } , "'" ;
raw-string   = "r'" , { RAW-CHARS } , "'" ;     (* 不可含 "'"；无转义、无插值 *)
escape       = "\" , ( "n" | "t" | "r" | "0" | "\\" | '"' | "'" | "$" | "u{" , HEX , { HEX } , "}" ) ;
```

**转义白名单封闭**：`\n \t \r \0 \\ \" \' \$ \u{...}`。**任何其他转义序列是解析期错误** `E_UNKNOWN_ESCAPE`，fix 给出两种改法：`r'...'`（原样）或 `p'...'`（路径）。这正是 `'C:\Users\x'` 的报错路径（§7 N-18）——L2 要求响亮失败。

**插值只在 `"` 内**（C-S2）：`'...'` 与 `r'...'` 中 `$name` 是字面文本。

### 2.2 标量字面量

```ebnf
int-literal    = [ "-" ] , DIGIT , { DIGIT } ;
float-literal  = [ "-" ] , DIGIT , { DIGIT } , "." , DIGIT , { DIGIT } ;
bool-literal   = "true" | "false" ;
duration       = duration-unit , { duration-unit } ;
duration-unit  = DIGIT , { DIGIT } , ( "ns" | "us" | "ms" | "s" | "m" | "h" | "d" ) ;
filesize       = DIGIT , { DIGIT } , ( "b" | "kb" | "mb" | "gb" | "tb" | "kib" | "mib" | "gib" | "tib" ) ;
```

**duration 不接受裸整数**（RESOURCE-CONFIG §1.4.1）：`--timeout 30` → `E_DURATION_NEEDS_UNIT`，fix `--timeout 30s`。消灭「30 是秒还是毫秒」。

**filesize 十进制与二进制并存**：`kb`=1000、`kib`=1024。这是刻意的显式区分；代价是 9 个后缀（熵）。见 §10 O-05。

**float 不在 seed 静态类型集**（v3 §5.1-1）：文法接受字面量，`check` 视为 `any`，运行时 `describe` 给出 `float`。见 §10 O-03。

### 2.3 复合字面量

```ebnf
list-literal   = "[" , [ expr , { "," , expr } , [ "," ] ] , "]" ;
record-literal = "{" , [ record-field , { "," , record-field } , [ "," ] ] , "}" ;
record-field   = field-name , ":" , expr ;
field-name     = ident | string ;
```

`table ≡ list of records`（C-D1）——**没有独立的 table 字面量**，这是刻意的：一个概念一个写法。

**花括号三义与前瞻**：`{` 开头的四种结构靠**前瞻**区分，不靠上下文：

| 前瞻 | 结构 |
|---|---|
| `{` `\|` | 闭包（§3.5） |
| `{` (ident\|string) `:` | record 字面量 |
| `{` (string\|`_`) `=>` | `match` 臂（§4.4） |
| 其余 / `}` | 块（§3.7） |

`{}`（空）判为**空 record**——块不能为空，闭包必须有输入变量。这是有代价的（解析器需 2 token 前瞻，且 C-S8 的「一个符号一个含义」在 `{` 上被削弱），记录为 §8 D-14。

### 2.4 路径字面量（typed path）

```ebnf
path-literal   = "p'" , { RAW-CHARS } , "'" ;
path-ctor      = "path" , "(" , ( string | raw-string ) , ")" ;
```

- `p'...'` **无转义、无插值**，与 `r'...'` 同规则，但**静态类型为 `path`**（C-D2）。
- 存在理由：消灭 Windows 路径引号地狱（`C:\Users\me\a b.txt` 只需 `p'C:\Users\me\a b.txt'`），且比 `path("...")` 省 token。
- 语义由 PAL 解释（§9）：`p'...'` 求值为 Path 双表示值（C-P2），**词法层不做任何归一化**——归一化是 PAL 的职责，且发生在能力鉴权之前（C-P2 规则 5）。

### 2.5 类型标注（可选，渐进类型 C-D3）

```ebnf
type-annot     = ":" , type-expr ;
type-expr      = seed-type | "list" , "<" , type-expr , ">" | type-expr , "|" , type-expr ;
seed-type      = "string" | "int" | "bool" | "path" | "record" | "error" | "any" ;
```

seed 集（v3 §5.1-1）：`string / int / bool / path / record / list<T> / T|error`。
`duration / filesize / datetime / binary / float / table` 在文法中存在，但 `check` 视为 `any`（保留运行时 `describe`）。

---

## 3. 语句、管道、命令

### 3.1 语句与管道

```ebnf
program       = { statement } ;
statement     = pipeline , [ ";" ] ;          (* ";" 与换行等价 *)

pipeline      = stage , { "|" , stage } ;
stage         = expr ;
```

- **换行 = `;` = 语句分隔符**（§8 D-05：两者等价，接受 `;` 因为 agent 语料高频且语义无歧义）。
- **管道续行**：行尾为 `|` 时续到下一行。**没有 `\` 续行**（§8 D-06）——反斜杠续行与 Windows 路径是同一类灾难。
- **管道传值不传字节**（C-D1）：`| ` 两侧是值，类型由签名决定。

### 3.2 命令调用

```ebnf
command-call  = head-ident , { arg } , { flag-arg } ;
head-ident    = ident ;                        (* 首位置裸标识符 = 命令/函数调用 *)
arg           = bare-word | short-flag | opaque-word | literal | var-ref | paren-expr | closure ;
paren-expr    = "(" , expr , ")" ;
flag-arg      = flag , [ "=" , arg | arg ] ;   (* --name value 或 --name=value *)
```

- **命令与函数不区分**（学 Nu）：`ls` 与 `where` 都是首位置标识符调用。一个概念一个写法。
- **flag 必须在位置参数之后**。`--` 之后全部为不透明 argv（§8 D-07）。
- **单横线 `-x` 不是 lash flag**：永远作为不透明 argv 词传给命令（§1.5）。lash 的 flag 只有 `--long` 一种形态。
- **flag arity 由签名决定**（C-D4）：内建命令签名已知 → 无歧义。外部命令见 §10 **O-02（阻塞）**。
- **未知 flag** → `E_UNKNOWN_FLAG` + 编辑距离候选（PROFILE-SPEC-v2 §12 同规则）。

### 3.3 变量引用与环境变量

```ebnf
var-ref       = "$" , ident | "${" , expr , "}" ;
env-ref       = "$env" , "." , ident ;
```

- **语言变量** `$name`；**环境变量** `$env.NAME`——两个命名空间（C-S7）。
- **`$env:NAME`（PowerShell 写法）是解析期错误** `E_DIALECT_ENV_COLON`，fix `use $env.NAME`（§7 N-04、§10 O-02）。
- **无隐式拆分**（C-S1）：`$list` 作为单个 arg 传入时**不展开**。类型不匹配 → `E_LIST_NOT_SPLIT`，fix「用 `each` 或 `$list.0`」。

### 3.4 结构化 argv

命令调用的 argv 是**值序列**，不是字符串（v3 §5.1-22）：每个 arg 保留类型，运行时在动作边界序列化为目标进程的 argv。**这意味着「引号」不参与安全**——注入面由结构化 argv + 能力系统关闭，不由引号关闭。

### 3.5 闭包

```ebnf
closure       = "{" , "|" , ident , "|" , pipeline , "}" ;
```

- **恰好一个输入变量**，名字由书写者指定（v3 §5.1-26：输入变量固定、无 `$in` 多义）。
- **无 `$in`**：`$in` 是 Nu 六重上下文语义，lash 明确不做（§9）。
- 闭包体是一条 pipeline（可多行）。
- **可变变量不得被闭包捕获**（v3 §5.1-7）→ `E_CLOSURE_CAPTURES_VAR`，fix「改 `let` 或把可变状态移入闭包」。

### 3.6 组合子（MVP 固定五个）

`where` / `each` / `first` / `get` / `select`——v3 §5.1-26。它们是**普通命令**，不是语法关键字（§8 D-10 的例外：它们可作命令名，不可作变量名）。

```lash
ls | where size > 1mb
ls | each {|f| $f.name }
ls | first 5
ls | get name
ls | select name size
```

`reduce / group-by / sort-by / join` 留 v2（§9）。

### 3.7 `with-env` 块

```ebnf
with-env      = "with-env" , record-literal , block ;
block         = "{" , pipeline , "}" ;
```

```lash
with-env { API_URL: "https://x" } {
  curl $env.API_URL --timeout 10s
}
```

**不用 `--env` flag**：flag 无法表达「作用域」，块形式让 env 生效范围在文本上可见（C-A2 状态显式声明）。见 §8 D-08。

---

## 4. 错误即值

### 4.1 Result 与核心错误 tag

```ebnf
result-type   = "Result" , "[" , type-expr , "," , type-expr , "]" ;
```

- **tag 是字符串字面量**（v3 §5.1-5）：`match` 对 `e.tag` 做**字符串匹配**，不做构造器模式。
- 核心 tag ≤ 一打（MVP 集合，跨平台归一 C-F1）：

| tag | 含义 | 默认 `retryable` |
|---|---|---|
| `Timeout` | `--timeout` 到期 | 否 |
| `NotFound` | 资源不存在 | 否 |
| `PermissionDenied` | 能力系统拒绝 | 否 |
| `InvalidInput` | 参数/类型不合法 | 否 |
| `RateLimited` | 外部限流 | 是 |
| `TransientNetwork` | 网络瞬时错误 | 是 |
| `LockContended` | 锁竞争 | 是 |
| `IoError` | 文件系统错误 | 否 |
| `ParseError` | 外部输出解析失败 | 否 |
| `Cancelled` | 用户/父级取消 | 否 |
| `OutOfMemory` | 内存预算越界（v2） | 否 |
| `StallTimeout` | 无进展超时（v2） | 否 |

`--retry-on` 白名单**用 tag 字符串，不用退出码**（RESOURCE-CONFIG §1.4.5）。

### 4.2 `?` 错误短路糖

```ebnf
postfix       = primary , { "?" | "." , field } ;
field         = ident | int-literal ;
```

`expr?`：若 `expr` 为 `Err` 则**立即返回该 Err**（当前函数/闭包边界）；`Ok` 则解包。

```lash
let data = http get $env.API_URL --timeout 10s?
```

**MVP 同期进**（v3 §5.1-5）。这是 fail-fast 的语言层实现，不靠 agent 写 `&&`。

### 4.3 `try` / `catch`

```ebnf
try-expr      = "try" , block , "catch" , closure ;
```

```lash
try {
  risky --timeout 5s
} catch {|e|
  log $e.tag
}
```

- `catch` 接收**一个**错误值（闭包形式，与 §3.5 一致）。
- **没有 `then`**（§8 D-09）：v3 §5.1-5 允许「`then` 明示为单参管道」或「改用 `try/map/catch`」。本规格选后者——`then` 与 Promise 双参语义混淆是 LLM 高频错点，而 `try/catch` + `?` 已覆盖全部用例。

### 4.4 `match`（字符串匹配）

```ebnf
match-expr    = "match" , expr , "{" , { match-arm } , "}" ;
match-arm     = ( string | "_" ) , "=>" , expr , [ "," ] ;
```

```lash
match $e.tag {
  "Timeout"          => "retry later"
  "RateLimited"      => "backoff"
  _                  => "fail"
}
```

**MVP 强制要求 `_` 兜底臂**（缺失 → `E_MATCH_NO_DEFAULT`，fix「加 `_ => ...`」）。理由：穷举检查是 v2（v3 §5.2-14），MVP 若允许无兜底匹配，`match` 会**静默落空**——直接违反 L2。这是 v2 特性缺位时的廉价兜底。见 §8 D-11。

### 4.5 错误对象结构

所有诊断（解析期、`check`、运行时）统一形状（C-S4 / C-A1）：

```
{ code, message, fix[], span, data }
```

- `code`：稳定字符串（`E_*`），跨版本承诺（v3 §5.2-12）
- `fix[]`：**至少一条可直接执行的动作**（L3），不可为空
- `span`：源位置
- `data`：结构化附加信息

**退出码仅作外部互操作边界**（C-S4）：`0` 成功 / `1` 通用失败（含全部预算越界）/ `2` 用法错误 / `3` 策略拒绝 / `126` `127` 找不到或不可执行 / `130` 取消（仅 `UserCancel`/`ParentCancel`）。**不引入 124/137**（RESOURCE-CONFIG §1.4.0）。

---

## 5. Flag 规格

### 5.1 作用域划分

| 作用域 | flag | 理由 |
|---|---|---|
| **每命令** | `--timeout` `--kill-after` `--retry` `--retry-on` `--retry-backoff` `--assume-idempotent` `--limit` `--budget` `--cwd` `--format` `--dry-run` `--commit` | 改变该进程的执行/输出 |
| **lash 全局** | `--explain` `--trace` `--session` `--strict` `--compat` `--at` `--seed` | 描述或约束整次运行 |

见 §8 D-12。`--explain`/`--trace` 描述整次运行的有效 argv/cwd/env diff（C-A2），故为全局；`--session` 跨调用持有状态句柄（C-A6），故为全局。

### 5.2 资源预算族（MVP 部分）

完整语义见 [RESOURCE-CONFIG-SPEC.md](research/RESOURCE-CONFIG-SPEC.md) §1.4。本规格只固定**语法形态**：

```ebnf
budget-flag   = "--timeout" , duration
              | "--kill-after" , duration
              | "--retry" , int-literal
              | "--retry-on" , tag-list
              | "--retry-backoff" , duration
              | "--limit" , int-literal
              | "--budget" , filesize ;
tag-list      = tag , { "," , tag } ;
tag           = ident ;
```

**默认值全为「不限」**（`--timeout 0s`、`--retry 0`）：不设有限默认，避免交互模式莫名杀掉 `npm install`（人类体验不得牺牲）。代价由 `check` 的 `W_NO_TIMEOUT` 补偿。

**正交性约束**：`--retry-on` 无 `--retry` ⇒ `E_RETRY_ON_WITHOUT_RETRY`（RESOURCE-CONFIG §1.4.5）。

**`--retry-on` 是替代式，不是交集式**（RESOURCE-CONFIG §1.4.5，v2 修订 B3）：给出即替换默认集合，可扩大也可缩小。

### 5.3 effect 标签

命令签名带**轻量 effect 标签**（字符串 tag，非类型级 monad；v3 §5.1-7）：

```
effect ∈ { "fs.read", "fs.write", "net", "proc.spawn", "env.read", "env.write", "time", "random" }
```

effect 在**动作边界由能力系统裁决**（v3 §3.10），不由类型系统强制。语法上 effect 只出现在签名声明中，不出现在调用点。

### 5.4 `describe`（签名即 schema，C-D4）

```lash
describe ls --format json
```

输出参数名/类型/默认值/flags/输入输出类型/副作用/幂等性/effect 标签/`profile_overridable`——机器可读，agent 面对陌生命令「问命令自己」而非「看文档」。

### 5.5 确定性相关

- `--cwd <path>`：显式工作目录（**`cd` 不改变后续独立调用的隐式 cwd**，C-A6）
- `--at <datetime>` / `--seed <int>`：时间与随机源固定（全局）
- `--explain`：输出有效 argv、cwd、env diff、profile 来源与哈希
- `--trace`：结构化执行轨迹

### 5.6 幂等性（C-A5）

- 签名声明 `idempotent: true|false|unknown`
- **外部命令默认 `unknown`** ⇒ `--retry > 0` 时 `check` 报 `E_RETRY_IDEMPOTENCY_UNKNOWN`，fix 三选项：`--assume-idempotent`（记审计）/ `extern` 声明（v2）/ 先 `--dry-run`
- `idempotent: false` + `--retry > 0` ⇒ `E_RETRY_NON_IDEMPOTENT`，fix「去掉 `--retry`」
- idempotency key **不得含秘密**（`check` 做 secret 模式扫描）

### 5.7 输出预算（C-A3）

`--limit N` / `--budget <filesize>`；截断**不是错误**，但必须返回 `total`、`truncated`、`hint`。静默截断让 agent 以为看到了全部——禁止。

---

## 6. 硬约束：文法如何保证

### 6.1 L1 求值时机显式单一

| 要求 | 文法保证 |
|---|---|
| 同一表达式在任何上下文求值时机相同 | 表达式文法**无上下文相关分支**：`expr` 在管道 stage、闭包体、`let` 右侧、`match` 臂中都是同一个非终结符 |
| 禁止「名字是否已定义」改变解析 | **解析期不查符号表**。`ident` 的分类（命令/变量/关键字）只由词法与位置决定：`$x` 是变量引用，`x` 在首位置是命令调用，`x` 在 arg 位置是裸词。三者由**语法位置**区分，不由「是否已定义」区分 |
| 无 `$in` 式多义 | 闭包恰好一个显式输入变量（§3.5），语法上不存在隐式输入 |

### 6.2 L2 静默错误零容忍

| 静默风险 | 文法/检查保证 |
|---|---|
| `echo hi > file` 静默不写文件 | `>` 词法强制为运算符（§1.3），**结构上不可能**成为参数 → 解析期 `E_REDIRECT_UNSUPPORTED` |
| `ls *.txt` 隐式 glob | `*` 是运算符，arg 位置出现 `*`/`?` → `E_IMPLICIT_GLOB` |
| `$env:NAME` 静默输出 `:NAME` | `:` 后接标识符在 `$env` 之后 → `E_DIALECT_ENV_COLON` |
| 未定义变量 | `check` 阶段 `E_UNDEFINED_VAR`（解析期不报，因为解析不查符号表——这是 L1 的代价，由 `check` 补） |
| 空变量导致参数消失 | 无词分割（§3.3）：`$x` 恒是一个值，空值仍是**一个** arg |
| 未知转义静默吞掉反斜杠 | 转义白名单封闭（§2.1）→ `E_UNKNOWN_ESCAPE` |
| `match` 无兜底静默落空 | MVP 强制 `_` 臂（§4.4） |
| 非尾位置表达式被丢弃 | `check` 报 `W_UNUSED_VALUE`（`--strict` 升 error） |

### 6.3 L3 错误必须可修复

- 诊断结构强制 `fix[]` 非空（§4.5）。
- **但文法本身产生一个 L3 缺口**：`E_REDIRECT_UNSUPPORTED` 的 fix 需要一个正确的替代写法，而 v3 **从未规定 lash 的重定向/sink 语法**。本规格暂定 `| save p'...'`（§8 D-01），**但 `save` 不在 MVP 26 条内**——这是 §10 **O-01（阻塞）**。

### 6.4 C-S8 一个符号一个含义

| 符号 | 唯一含义 | 常见误用 → 错误 |
|---|---|---|
| `>` | 大于（比较） | 重定向 → `E_REDIRECT_UNSUPPORTED` |
| `*` | 乘法 | glob → `E_IMPLICIT_GLOB` |
| `?` | 错误短路（后缀） | glob 单字符 → `E_IMPLICIT_GLOB` |
| `&` | **不属于本语言** | `&&` → `E_AND_AND`；`\|\|` → `E_OR_OR` |
| `=` | 绑定（`let`/`var`）与 flag 赋值 | 比较必须用 `==` |
| `\|` | 管道 | — |
| `;` | 语句分隔（等价换行） | — |

**布尔运算符是关键字 `and` / `or` / `not`，不是 `&&` / `||`**（§8 D-13）。这是关键裁决：若 `&&` 是布尔 AND，则 `cmd a && cmd b` 会**静默**解析为「两个命令结果做布尔与」——正是 Nu 式 footgun。关键字形式让 `&&` 可以被安全地拒绝。

`&&` 的 fix：「fail-fast 是默认，直接分两行」；`||` 的 fix：「用 `try { a } catch { b }`」。

### 6.5 C-S1 无隐式拆分与隐式 glob

- 展开**不改变值个数**：`$x` 恒等于一个值。
- 拆分必须显式：`split()`。
- glob 必须显式：`glob "*.txt"`；**未匹配行为由调用点指定**：

```ebnf
glob-call     = "glob" , string , [ "--on-empty" , ( "error" | "empty-list" ) ] ;
```

默认 `--on-empty error`（L2：不静默返回空列表）。

### 6.6 C-S2 一套引用规则

- 插值**只在** `"..."` 内（§2.1）。
- `'...'` / `r'...'` / `p'...'` 中 `$` 是字面文本。
- **不存在** zsh 式展开标志（`${=spec}` / `${~spec}`）、bash 式双引号内 history expansion。
- 保留字在所有位置一致识别（§1.2）。

---

## 7. Golden 样例（68 条）

> **错误码是本规格的契约**：`E_*` 码一经发布即跨版本稳定（v3 §5.2-12）。下表中的码即本规格对它们的定义；`E_RETRY_*` 五个码的完整语义继承自 [RESOURCE-CONFIG-SPEC.md](research/RESOURCE-CONFIG-SPEC.md) §1.4.5 / §4.1，本文档只固定其在文法中的触发位置。

### 7.1 合法样例（43 条）

**管道与组合子**

| # | 输入 | 期望 |
|---|---|---|
| P-01 | `ls` | Ok(table) |
| P-02 | `ls \| where size > 1mb` | Ok(table)；`>` 为比较 |
| P-03 | `ls \| each {\|f\| $f.name }` | Ok(list\<string\>) |
| P-04 | `ls \| first 5` | Ok(table)，5 行 |
| P-05 | `ls \| get name` | Ok(list\<string\>) |
| P-06 | `ls \| select name size` | Ok(table)，2 列 |
| P-07 | `let x = 1` | 绑定不可变 |
| P-08 | `var n = 0` | 绑定可变 |
| P-09 | `var n = 0` ⏎ `$n = $n + 1` | Ok；`var` 允许重赋 |
| P-10 | `let p = p'C:\Users\me\a b.txt'` | Ok(path)；反斜杠原样 |
| P-11 | `let p = path("rel/x")` | Ok(path) |
| P-12 | `let s = r'C:\raw\back'` | Ok(string)，反斜杠原样 |
| P-13 | `let s = "hello $name"` | 插值 |
| P-14 | `let s = "sum: ${$a + $b}"` | 插值内表达式 |
| P-15 | `let s = 'no $interp'` | `$interp` 是字面文本 |
| P-16 | `let d = 30s` | Ok(duration) |
| P-17 | `let d = 1h30m` | Ok(duration)，5400s |
| P-18 | `let f = 512mb` | Ok(filesize) |
| P-19 | `let l = [1, 2, 3]` | Ok(list\<int\>) |
| P-20 | `let r = { name: "x", size: 1mb }` | Ok(record) |
| P-21 | `let b = true` | Ok(bool) |
| P-22 | `let n = -42` | Ok(int) |
| P-23 | `curl https://x --timeout 30s` | Ok；预算生效 |
| P-24 | `node build.js --timeout 2m --kill-after 5s` | Ok |
| P-25 | `curl https://x --retry 3 --retry-on timeout --assume-idempotent` | Ok |
| P-26 | `get users \| where active == true` | Ok(table) |
| P-27 | `try { risky } catch {\|e\| log $e.tag }` | Ok |
| P-28 | `match $e.tag { "Timeout" => 1, _ => 0 }` | Ok(int) |
| P-29 | `let v = http get $env.API_URL --timeout 10s?` | Err 短路 |
| P-30 | `with-env { API_URL: "https://x" } { curl $env.API_URL }` | Ok |
| P-31 | `ls \| save p'out.txt'` | Ok（**暂定**，见 O-01） |

**全局 flag、自省与分隔**：

| # | 输入 | 期望 |
|---|---|---|
| P-32 | `check script.lash` | 零副作用静态验证 |
| P-33 | `describe ls --format json` | Ok(record)，含 `profile_overridable` |
| P-34 | `ls --limit 10` | Ok，截断带 `total`/`truncated`/`hint` |
| P-35 | `ls --cwd p'sub' --dry-run` | 预演，无副作用 |
| P-36 | `ls (glob "*.txt" --on-empty error)` | Ok；未匹配 → `E_GLOB_EMPTY` |
| P-37 | `let x = 1; let y = 2` | `;` 等价换行 |
| P-38 | `ls \|` ⏎ `  where size > 0` | 行尾 `\|` 续行 |
| P-39 | `ls -l` | `-l` 作为不透明 argv 词传给 `ls`；lash 不解释 |
| P-41 | `git log -5` | `-5` 完整匹配 int 文法 → `int(-5)`，序列化回 argv 仍是 `-5` |
| P-42 | `git log -5s` | `-5s` **不**完整匹配任何数字文法 → 一个 short-flag 词 `-5s`（不是 `-5` + `s`） |
| P-43 | `cmd -- --timeout 30s` | `--` 之后的 `--timeout` 是不透明 argv，lash 不当预算 flag |
| P-40 | `import "lib.lash"` | 显式导入 |

### 7.2 反例（25 条）

| # | 输入 | 期望 code | 期望 fix |
|---|---|---|---|
| N-01 | `echo hi > out.txt` | `E_REDIRECT_UNSUPPORTED` | `echo hi \| save p'out.txt'` |
| N-02 | `echo hi 2> err.txt` | `E_REDIRECT_UNSUPPORTED` | `echo hi \| save p'err.txt'`（stderr 处置见 O-01） |
| N-03 | `ls 2>&1` | `E_REDIRECT_UNSUPPORTED` | 移除；stderr 已在结构化诊断中 |
| N-04 | `echo $env:PATH` | `E_DIALECT_ENV_COLON` | `echo $env.PATH` |
| N-05 | `echo $undefined_var` | `E_UNDEFINED_VAR` | `let undefined_var = ...` 或检查拼写 |
| N-06 | `let x = 1` ⏎ `$x = 2` | `E_IMMUTABLE_ASSIGN` | `use var x` |
| N-07 | `let x = x + 1` | `E_IMMUTABLE_REBIND` | `var x = ...` |
| N-08 | `ls $file_list`（`$file_list` 是 list） | `E_LIST_NOT_SPLIT` | `ls ($file_list \| each {\|f\| $f})` 或 `$file_list.0` |
| N-09 | `ls *.txt` | `E_IMPLICIT_GLOB` | `ls (glob "*.txt")` |
| N-10 | `cmd a && cmd b` | `E_AND_AND` | 分两行（fail-fast 是默认） |
| N-11 | `cmd a \|\| cmd b` | `E_OR_OR` | `try { cmd a } catch { cmd b }` |
| N-12 | `curl https://x --timeout 30` | `E_DURATION_NEEDS_UNIT` | `--timeout 30s` |
| N-13 | `rm -rf build --retry 1` | `E_RETRY_NON_IDEMPOTENT` | 去掉 `--retry` |
| N-14 | `curl https://x --retry 2` | `E_RETRY_IDEMPOTENCY_UNKNOWN` | `--assume-idempotent` / `extern` 声明 / 先 `--dry-run` |
| N-15 | `curl https://x --retry 1 --retry-on 22` | `E_RETRY_ON_EXIT_CODE` | 用错误 tag，如 `--retry-on timeout` |
| N-16 | `get users --retry 1 --retry-on transient_net` | `E_RETRY_ON_UNKNOWN_TAG` | 用 `describe get` 列出的 tag |
| N-17 | `get users --retry-on timeout` | `E_RETRY_ON_WITHOUT_RETRY` | 加 `--retry N` |
| N-18 | `let s = 'C:\Users\x'` | `E_UNKNOWN_ESCAPE`（`\U`） | `r'C:\Users\x'` 或 `p'C:\Users\x'` |
| N-19 | `ls` ⏎ `42` | `W_UNUSED_VALUE`（`--strict` → error） | `let _ = 42` 或 `print 42` |
| N-20 | `eval "code"` | `E_EVAL_UNSUPPORTED` | 写脚本文件后 `import`；MVP 无 eval |
| N-21 | `source other.lash` | `E_SOURCE_UNSUPPORTED` | `import "other.lash"`（v2 补全 source 语义） |
| N-22 | `alias ll='ls -l'` | `E_ALIAS_UNSUPPORTED` | 别名不进语言文法；写脚本或用函数（O-04） |
| N-23 | `match $e.tag { "Timeout" => 1 }` | `E_MATCH_NO_DEFAULT` | 加 `_ => ...` |
| N-24 | `let x = 1` ⏎ `{\|y\| $n = $n + 1 }`（捕获 `var n`） | `E_CLOSURE_CAPTURES_VAR` | 改 `let`，或把可变状态移入闭包 |
| N-25 | `ls \` ⏎ `  where size > 0` | `E_BACKSLASH_CONTINUATION` | 行尾用 `\|` 续行，或把整条写一行 |

**反例计数**：25 条（要求 ≥10 ✅）

---

## 8. 裁决记录

| # | 议题 | 裁决 | 备选 | 代价 | 需 ADR |
|---|---|---|---|---|---|
| D-01 | 重定向/sink 语法 | 暂定 `\| save p'...'`（`save` 为显式 sink 命令） | ① 不支持任何 sink（MVP 无文件写出）② 引入 `o>`/`e>` 家族（Nu 式） | `save` 不在 MVP 26 条内，**需确认**；`o>` 家族增加符号数 | ✅ |
| D-02 | `ident` 允许 `-` | 允许（`with-env`/`retry-on` 免引号） | 禁止，`-` 仅减法 | `a-b` 是标识符；减法需空格 | |
| D-03 | 裸词排除 `\` | 排除，强制 `p'...'` | 允许（Windows 路径可裸写） | `ls C:\x` 报错；但消灭转义纠缠 | |
| D-04 | 三种字符串形式 | `"` 插值+转义 / `'` 仅转义 / `r'` 皆无 | ① 只两种（`"` 与 `r'`）② 只一种 | 熵 = 3；但两轴正交且与 Python/Rust 语料一致 | ✅ |
| D-05 | `;` 等价换行 | 接受 | 拒绝 `;`（只允许换行） | 同一语义两种写法（熵 2）；但拒绝会导致 agent 高频失败 | |
| D-06 | 无 `\` 续行 | 行尾 `\|` 续行 | 允许 `\` 续行 | 多行管道需以 `\|` 结尾；但与 Windows 路径反斜杠解耦 | |
| D-07 | `--` 之后为不透明 argv | 是 | 无 `--` 概念 | 外部命令 flag 冲突的逃生口（O-02） | |
| D-08 | `with-env` 用块不用 flag | 块形式 `with-env { } { }` | `--env KEY=VAL` flag | 引入块语法；但作用域在文本上可见 | |
| D-09 | 无 `then` | 用 `try/catch` + `?` | `then` 作单参管道 | 少一个语法糖；但避开 Promise 双参混淆 | |
| D-10 | 保留字 | 11 个关键字不可作标识符；`where/each/first/get/select` 可作命令名不可作变量名 | 全部保留 / 全不保留 | 组合子名字与潜在命令名冲突需靠签名区分 | |
| D-11 | `match` 强制 `_` 臂 | 强制 | 允许无兜底（v2 穷举检查接管） | 略冗余；但 v2 穷举检查缺位时防止静默落空 | ✅ |
| D-12 | flag 作用域二分 | 每命令 vs 全局（§5.1） | 全部每命令 / 全部全局 | 两套作用域是熵；但语义边界清晰 | ✅ |
| D-13 | 布尔运算符用关键字 | `and`/`or`/`not`；`&&`/`\|\|` 报错 | `&&`/`\|\|` 作布尔 | 与 agent 语料不符；但杜绝 `cmd a && cmd b` 静默误读 | ✅ |
| D-14 | `{` 承载四种结构 | 靠 2 token 前瞻区分（§2.3 表） | ① 块改 `do { }` ② record 改 `[a: 1]` ③ 闭包改 `fn(\|x\| …)` | 前瞻增加解析复杂度；备选方案各自引入新符号。**代价已知，先记账** | |
| D-15 | 单横线短 flag 一律透传 | `-x` 是不透明 argv 词，lash 只解释 `--long` | ① 短 flag 纳入 lash 文法（`-r`/`-f` 有语义）② 完全禁止短 flag | ①会让 `ls -l` 的含义依赖 lash 内建签名，与外部命令语义打架；②与 agent 语料冲突极大（`ls -l`/`rm -rf`/`grep -r` 是本能） | ✅ |

**需升级为 ADR 的 7 条**：D-01、D-04、D-11、D-12、D-13、D-15，加 §10 O-02（外部命令 flag 冲突）。D-14 记为已知代价，不升 ADR（改动面小、可在实现期按前瞻成本再议）。

---

## 9. 不在 MVP（防误实现）

| 特性 | 期次 | 说明 |
|---|---|---|
| ADT + 构造器模式匹配 | v2 | MVP `match` 只对字符串 tag |
| `match` 穷举检查 | v2 | MVP 用强制 `_` 臂兜底 |
| `reduce` / `group-by` / `sort-by` / `join` | v2 | MVP 组合子只有 5 个 |
| `with-cap` 能力作用域糖 | v2 | |
| `Untrusted<T>` 类型 | v2 | MVP 用运行时 taint |
| 受限卫生元编程 / 宏 / 类型别名 | v2 | |
| `extern` 声明（幂等性/tag 映射） | v2 | MVP 外部命令 `idempotent: unknown` |
| 会话快照 / 导入导出 / replay log | v2 | MVP 只有 `--session` 基本句柄 |
| `--stall-timeout` / `--mem` / `--background` | v2 | 依赖会话服务进程 |
| 回收站 / undo journal / 哈希链审计 | v2 | |
| `with-lock` / 调用级临时目录 / 会话命名空间 | v2 | |
| 常驻/守护模式 | v2 | |
| 自有无损序列化格式 / `from`/`to` 全生态 | v2 | |
| 富流式 / 背压 / schema 漂移优雅处理 | v2 | |
| 兼容层完整版（迁移工具 / `source` 补全） | v2 | MVP 只有三条严格化 + `--compat` |
| `eval` | **不做** | 注入面从数据扩大到代码 |
| `$in` | **不做** | 六重上下文语义 |
| 别名 | **不做** | 交互特性不进语言文法 |
| `&&` / `\|\|` / `2>` / `2>&1` | **不做** | 一个符号一个含义 |
| `\` 续行 | **不做** | 与 Windows 路径反斜杠解耦 |

**文法之外**（属 PAL / cap / runtime crate，本规格不覆盖）：Path 双表示与 `native()` 转换、信号→Cancellation、Job 对象与树杀、UTF-8/LF 归一与 `newline` 选项、PATH 平台分隔符、能力查询接口、两阶段 deny 优先、能力鉴权、运行时 taint、审计 provenance、秘密 redact、退出码落地。

---

## 10. 开放问题

| # | 问题 | 阻塞？ | 说明 |
|---|---|---|---|
| **O-01** | **重定向/sink 的正确写法是什么？** v3 要求「不支持的重定向必须解析期报错并给迁移提示」（验收 19），但从未规定 lash 支持的 sink 语法。L3 要求 `fix[]` 可执行 → 没有正确写法就写不出 fix | **是** | 暂定 `\| save p'...'`（D-01）。需确认：`save` 是否进 MVP？stderr 如何处置（`2>` 的 fix 写什么）？ |
| **O-02** | **外部命令 flag 冲突**：`curl --timeout 30` 既是 lash 预算 flag 也可能是 curl 自己的 flag。MVP 无 `extern` 声明（v2），无消歧机制 | **是** | 暂定：lash 保留名在外部命令上优先，`--` 之后为不透明 argv。需确认：① 保留名清单是否够小 ② `describe` 是否必须对外部命令标注「lash 保留这些名字」③ 是否该给 MVP 一个 `extern` 最小声明 |
| **O-03** | `float` 在值类型集但不在 seed 集：文法接受字面量，`check` 视为 `any`。L3 要求「类型错误 100% 可给 fix」——`any` 是否算缺口？ | 否 | 或把 `float` 移入 seed 集（代价：check 变严） |
| **O-04** | **用户自定义命令（`def`）是否进 MVP？** v3 MVP 26 条未列；但「自定义命令就是函数」是学 Nu 的要点，且 `alias` 的 fix 需要替代方案 | 否 | 若不进，`E_ALIAS_UNSUPPORTED` 的 fix 只能写「不支持」——弱 L3 |
| **O-05** | filesize 后缀 9 个（`b/kb/mb/gb/tb/kib/mib/gib/tib`）是否过熵？ | 否 | 备选：只留二进制（`kib/mib/gib`），十进制由 `1000 * 1kib` 表达 |
| **O-06** | `import` / `use` 两种形式是否都需要？（v3 §5.1-8 写「显式 `import`/`use`」） | 否 | 需定二者语义差异（`import "x"` vs `use name from "x"`）或砍掉一个 |
| **O-07** | `--format` 每命令 vs 全局？本规格定每命令（PROFILE-SPEC 把它列为不可被 profile 覆盖的 flag） | 否 | C-D7 说「非 TTY 默认 machine」是全局语义——两者不冲突但需确认 |
| **O-08** | 转义白名单是否够用？`\u{...}` 之外是否需要 `\x41`？ | 否 | 建议不加（多一种写法多一处错） |
| **O-09** | `$env.NAME` 与 v3 C-A1 示例冲突：v3 写「`$env:NAME` → `$NAME`」，本规格定 `→ $env.NAME` | 否 | 需回灌修订 v3 C-A1 的 fix 文案 |
| **O-10** | 关键字 `get`/`first`/`select` 与用户命令名冲突时谁优先？ | 否 | 本规格：组合子优先（保留作命令名），用户同名命令 → `E_RESERVED_COMMAND_NAME` |

---

## 11. MVP 26 条覆盖表

| # | MVP 条目（v3 §5.1） | 覆盖 | 位置 |
|---|---|---|---|
| 1 | 值类型集 + seed 集 | ✅ | §2.2 §2.3 §2.5 |
| 2 | 取消隐式词分割与 glob | ✅ | §3.3 §6.5（N-08 N-09） |
| 3 | 一套引用规则 + raw string + typed path | ✅ | §2.1 §2.4 §6.6 |
| 4 | 两阶段解析/求值 + `check` + 无 eval | ✅ | §1 §6.1（N-20） |
| 5 | 错误即值 + Result + tag + try/match + `?` | ✅ | §4 |
| 6 | 默认 fail-fast + pipefail | ✅ | §3.1 §4.2 §6.4（N-10） |
| 7 | `let`/`var` + effect 标签 | ✅ | §2.6 §5.3（N-06 N-07 N-24） |
| 8 | 词法作用域 + `import`/`use` + env 独立命名空间 | ⚠️ | §3.3 §3.1；`import`/`use` 语义未定 → O-06 |
| 9 | 语法正交 + 正式文法 + golden | ✅ | 全文 §7 |
| 10 | 渐进/seed 类型 + check p95<100ms | ⚠️ | §2.5 §6.2；性能待原型验证 |
| 11 | 命令签名即 schema（`describe`） | ✅ | §5.4 |
| 12 | `--format` 双通道 | ✅ | §5.1 §5.7 |
| 13 | 可行动错误 + 方言翻译提示 | ✅ | §4.5 §6.3（N-04） |
| 14 | 确定性：`--cwd`/`with-env`/`--explain`/`--trace` | ✅ | §3.7 §5.5 |
| 15 | `--dry-run` + plan/apply | ✅ | §5.1（P-35） |
| 16 | 幂等性声明 + key | ✅ | §5.6（N-13 N-14） |
| 17 | 输出预算 `--limit`/`--budget` | ✅ | §5.7（P-34） |
| 18 | Rust + PAL + Path 双表示 | ➡️ | 文法外（§9）；`p'...'` 词法在 §2.4 |
| 19 | Cancellation + ExitStatus + 退出码 | ➡️ | 文法外；退出码表在 §4.5 |
| 20 | UTF-8/LF + `newline` + PATH 分隔符 + 能力查询 | ➡️ | 文法外；编码约束在 §1.1 |
| 21 | 能力式权限两阶段 deny | ➡️ | 文法外 |
| 22 | 运行时 taint + 结构化 argv + L3+ dry-run | ⚠️ | §3.4（结构化 argv）；taint 文法外 |
| 23 | 审计 provenance + 秘密 redact | ➡️ | 文法外 |
| 24 | `--session <id>` 基本句柄 | ✅ | §5.1 |
| 25 | 兼容层最小版（三条严格化 + `--compat`） | ⚠️ | §5.1（`--compat` 入口）；三条严格化规则需单独定义 → 见下 |
| 26 | 组合子 5 个 + 闭包 | ✅ | §3.5 §3.6 |

**图例**：✅ 文法已覆盖 · ⚠️ 部分覆盖或有缺口 · ➡️ 属其他 crate，文法不覆盖

**第 25 条缺口说明**：兼容层三条严格化（未定义变量报错 / 默认 pipefail / 默认 failglob）在 `--compat` 入口下生效。`--compat` 是**独立解析模式**（POSIX 语法子集 + 三条严格化），其文法与主语言不同，**本规格未定义**——需单独一份 `COMPAT-GRAMMAR.md`。见 §10 补充项。

**覆盖统计**：26 条中 ✅ 17 · ⚠️ 4 · ➡️ 5（无遗漏）

---

## 12. 交付前自检

| 项 | 结果 |
|---|---|
| MVP 26 条逐条覆盖 | ✅ §11，无遗漏（17 覆盖 / 4 部分 / 5 文法外） |
| golden ≥ 40 条 | ✅ 68 条（43 合法 + 25 反例） |
| 反例 ≥ 10 条 | ✅ 25 条 |
| L1/L2/L3 逐条有文法条款 | ✅ §6.1 §6.2 §6.3（L3 有缺口 → O-01） |
| C-S1/C-S2/C-S8 逐条有文法条款 | ✅ §6.5 §6.6 §6.4 |
| 无「静默当普通参数」兜底语义 | ✅ §1.3 词法级排除；§7 反例逐条验证 |
| 阻塞项已标出 | ✅ O-01、O-02 |

---

## 13. 下一步

1. **评审本文档**（重点：O-01 / O-02 两个阻塞项、D-01/D-04/D-11/D-12/D-13 五条裁决）
2. 评审通过后：`docs/adr/0001`–`0007` 落 ADR（D-01 / D-04 / D-11 / D-12 / D-13 / D-15 / O-02）
3. 补 `COMPAT-GRAMMAR.md`（MVP 第 25 条）
4. 然后才写 `crates/lash-lexer` 与 `crates/lash-parser`
