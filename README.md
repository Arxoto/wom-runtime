# wom-runtime

## Crates

- `wom-runner-*` - 为 Launcher 提供基础的剪贴板、默认方式打开、资源管理器选中等能力，按需导入
- `wom-core` - 核心逻辑，作为底层依赖，基于该 lib 可实现各种 TUI/GUI 框架
- `wom-cli` - 提供简单的 REPL 式 CLI 实现
- `wom-tui` - 基于 ratatui 实现的 TUI ，作为 desktop 应用的实例

## Tests

run before commit

```bash
cargo fmt && cargo clippy
cargo test
```
