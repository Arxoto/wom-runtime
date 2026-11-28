# wom-runtime

## Crates

- `wom-core` - 核心逻辑，作为底层依赖，基于该 lib 可实现各种 TUI/GUI 框架
- `wom-cli` - 提供简单的 REPL 式 CLI 实现

## Tests

run before commit

```bash
cargo fmt && cargo clippy
cargo test
```
