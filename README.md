# lash

**L**ucid **A**gent **SH**ell — a shell where nothing hides.

A language for the agent era: **machine-generatable, statically verifiable, structured-value pipelines, capability-constrained side effects, with identical semantics on Windows, macOS and Linux.** Human interaction is just one rendering view.

## Why

Every pain point of the traditional shell is the same thing: *the meaning of a piece of code depends on context you cannot see* — hidden state, implicit conventions, platform differences.

> The meaning of a piece of code must be fully determined by the code itself.
> Context is either written into the code, or rejected.

## Three iron laws

| Law | Meaning |
|---|---|
| **L1** Explicit, single evaluation timing | The same expression evaluates at the same moment in any context |
| **L2** Zero tolerance for silent errors | Every error must be visible; exit 0 with garbage output is the worst outcome |
| **L3** Errors must be repairable | Every error carries a stable `code`, a `span`, and an executable `fix` |

## Highlights

- **Structured value pipelines** — values, not bytes; typed command signatures double as the agent's tool schema
- **No implicit expansion, no hidden state** — no implicit word-splitting or globbing; a fresh process by default; "whether a name is defined" never changes parsing
- **Errors as values** — Either/Result; miette-style structured errors with spans
- **Agent as a first-class user** — machine-readable output by default off-TTY; `describe` self-description; `--explain` exposes effective argv/cwd/env diff; byte-exact replayable
- **Cross-platform as foundation** — Rust + platform abstraction layer; dual path representation; signals degraded to cooperative Cancellation; filesystem differences surfaced as capability queries, never silently simulated
- **Capability-based security** — path/network/process/secret capabilities, default-deny, two-phase deny-first; OS sandbox and shell boundary layered
- **Session profiles** — configuration is data, not code: explicit reference only, flag-equivalent byte-exact replay, every value traceable; PATH modification and permission widening are never allowed
- **Resource budgets as first-class** — `--timeout` / `--stall-timeout` / `--mem` / `--retry` / `--background` uniform flags plus a Job object; timeout is a structured error, not half-output; a Job kills the entire process tree
- **No configuration language** — TOML base plus whole-value URI references (`secret://`, `env-inherit:`); no expressions, interpolation, conditions or functions, ever
- **Functional semantics without symbolic burden** — errors as values, effect signatures, immutable data, combinators; no lazy evaluation, monad transformers or dependent types
- **A complete language, kept thin** — the question was never whether to have a language (semantics, types and error model were settled in v3), but to avoid a Nu-scale application language: the core is process orchestration plus data transformation, with complex logic delegated outward. Thickening is staged and must pass three gates (does not break the iron laws / `check` p95 < 100ms / no drop in generation success rate). See [PHILOSOPHY.md §5.5](PHILOSOPHY.md).

## Status

**Design phase.** Language spec, MVP scope and acceptance criteria have passed three rounds of independent review; implementation has not started.

| Document | Description |
|---|---|
| [docs/research/FINAL-REPORT-v3.md](docs/research/FINAL-REPORT-v3.md) | Final language design report v3 (738 lines): positioning, 9 divergence rulings, 46 consensus items, MVP 26 / v2 16 / won't-do 15 / acceptance 24 |
| [docs/research/PROFILE-SPEC-v2.md](docs/research/PROFILE-SPEC-v2.md) | Session profile spec v2 (778 lines): three invariants, 12 rulings, trust model |
| [docs/research/RESOURCE-CONFIG-SPEC.md](docs/research/RESOURCE-CONFIG-SPEC.md) | Resource budget & configuration language spec v2 (736 lines): six uniform flags plus a Job object; ruling against a configuration language |
| [docs/research/09-设计评审.md](docs/research/09-设计评审.md) | Independent language design review (76 decision points, 37 findings) |
| [docs/research/14-profile-设计评审.md](docs/research/14-profile-设计评审.md) | Independent profile review (26 findings) |
| [docs/research/17-资源与配置设计评审.md](docs/research/17-资源与配置设计评审.md) | Independent resource/config review (29 findings, 3 Blockers) |
| `docs/research/01~08, 10~12, 15~16` | Eleven topical research reports: PLT semantics, Nushell, Niubash, agent ergonomics, cross-platform, security, both sides of FP, three profile perspectives, resource budget measurements, configuration language design space |

### Language thickness: thin

lash is a complete language, but deliberately thin — the core is process orchestration plus data transformation, not a Nu-scale application language. Thickening is staged (ADT/pattern matching, modules, restricted metaprogramming in v2) and must pass three gates: does not break L1/L2/L3, `check` p95 < 100ms, no drop in LLM generation success rate. Full ruling and the "learn from Nu / don't learn from Nu" table are in [PHILOSOPHY.md §5.5](PHILOSOPHY.md).

### Biggest open risks

`check` p95 < 100ms and cold start p50 < 20ms have no three-platform measurements yet; the cost/benefit of a qualified Windows sandbox boundary (restricted token / AppContainer) is unverified; and the "generation-friendly" assumption itself awaits evaluation with real LLM generation tasks.

## Credits

Standing on the shoulders of Nushell (structured value pipelines, typed signatures, parseable errors), fish (fail-fast), Elvish (errors as first-class values), Oils (OSH/YSH dual-layer migration) and PowerShell (object pipelines).
Niubash's Bash-compatibility route is an excellent **transitional runtime**, not a destination.
Haskell / OCaml / Elm are **a goldmine of ideas, a poison for implementation**.

All trade-offs and evidence are in `docs/research/`.

## License

Apache License 2.0 — see [LICENSE](LICENSE).
