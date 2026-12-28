# Rainbow Variables

为 OpenIDEA 中的 Java 和 Python 变量着色。同一变量的声明和引用使用相同颜色，嵌套作用域中的同名变量尽量使用不同颜色。保留现有主题，自动适配深浅色。

## 安装

1. 在 [GitHub Releases](https://github.com/3188viego/openidea-rainbow-variables/releases/latest) 下载以 `.oiplugin` 结尾的安装包。
2. 打开 OpenIDEA 的「设置 → 插件」，从本地包安装，确认读取权限。
3. 打开项目中的 Java 或 Python 文件。两种语言默认启用。

插件 ID 为 `3188viego.rainbow-variables`，需要 OpenIDEA 插件 API `^1.23`。如已加载 `local.rainbow-variables`，请先禁用本地版，避免重复着色。

## 使用

在「设置 → 插件」下打开 Rainbow Variables。可以分别开关 Java 和 Python，或用空格或逗号分隔的 #RRGGBB 自定义两套色板。默认每套 16 色，每套至少 2 色。两套长度不同时取较短的长度。改完点「应用」。

在「设置 → 插件 → 已安装」取消勾选 Rainbow Variables 即可恢复 OpenIDEA 原来的变量显示。如需恢复原来的五色变量，请在「设置 → 编辑器 → 配色方案 → 语言默认值」重新勾选「语义高亮」。

OpenIDEA 0.1.60 建议关闭「设置 → 编辑器 → 配色方案 → 语言默认值 → 语义高亮」，避免内置五色着色覆盖插件。这个选项影响所有语言。首次加载或开关插件后，已打开的标签页可能保留旧色，重新打开文件即可。

## 范围和限制

- 在打开的项目源文件中处理参数、局部变量、循环变量等。Python 还处理常见的模块变量。成员字段、方法名、类名和注释保留原有高亮。
- 根据编辑器的语法树选择标识符，结合当前缓冲区中的声明分配颜色。为避免宿主用原始颜色覆盖插件，额外为变量提供语义标记。Python 部分标记包含相邻的一个分隔符，实际着色仅限变量名。优先避开同一作用域和外层正在使用的颜色。超出色板容量时会复用颜色。重命名或插入新声明可能改变颜色。
- 使用轻量的声明扫描，不能完全替代编译器。复杂解构、嵌套表达式、未完成的代码、特别大的文件可能漏标或误标。宿主不对差异视图和笔记本单元格提供这项接口。
- 使用 `editor.read` 读取编辑器中的文档内容，使用 `project.read` 定位文档所属项目，匹配可视区域外的变量声明。没有写文件、运行命令或联网权限。

## 从源码构建

仓库包含 [OpenIDEA v0.1.60 的 Rust SDK](https://github.com/l0ng-ai/openidea/tree/v0.1.60/sdk/rust/openidea-plugin)（Apache-2.0，见 [vendor/LICENSE](vendor/LICENSE)）。安装 Rust 后，在仓库根目录运行以下 PowerShell 命令。

```powershell
rustup target add wasm32-wasip2
cargo test --locked --lib
cargo build --locked --release --target wasm32-wasip2
New-Item -ItemType Directory -Force dist
Copy-Item target/wasm32-wasip2/release/rainbow_variables.wasm dist/plugin.wasm
```

用 OpenIDEA 从目录加载，或使用官方工具运行 `openidea-plugin check .` 和 `openidea-plugin pack .` 生成本地测试包。测试快照已包含在 `src/samples.txt` 中。修改测试样例时可安装 `@lezer/java` 和 `@lezer/python` 后运行 `node fixtures.cjs` 重新生成。

## 许可证

[Apache-2.0](LICENSE)
