# Arthas Fox 开发规范

本项目是 Windows x64 桌面应用。使用简体中文交流和编写界面文案，代码标识符使用英文。优先保留已有交互、导入协议和收藏数据兼容性。

## 代码放在哪里

| 修改内容 | 入口和职责 |
| --- | --- |
| 启动、窗口和任务调度 | `src/main.rs` 只启动应用，`src/app.rs` 管理窗口生命周期、共享状态和后台任务 |
| 用户操作 | `src/app/actions.rs` 统一处理忙碌、确认和事件分发。具体实现放在 connection、discovery、execution、favorites、workspace 或 viewer |
| 界面 | `src/ui/` 按布局、导航、收藏记录、请求、响应划分。复用 components、theme 和 highlight。渲染时不发请求、不写文件 |
| 调用与通信 | `src/invoke.rs` 管理草稿协议、校验和命令构造。`src/arthas.rs` 管理目标和签名校验。进程、挂载和 HTTP 分别放在 `src/arthas/` |
| 本地数据 | `src/library.rs` 负责收藏与历史。`src/results.rs` 负责解析、提取、树结构和导出。颜色、控件和文字装饰属于 UI |

`src/lib.rs` 暴露不依赖 GPUI 的核心功能。默认启用 desktop。新增核心功能须能用 `--no-default-features --lib` 测试。目录层级和 Rust 模块一致，优先采用 `foo.rs` 加 `foo/` 的布局。

## Rust 约定

- 使用 Rust 2024 和默认 rustfmt。文件、函数、变量用 snake_case，类型用 PascalCase，常量用 SCREAMING_SNAKE_CASE。业务变量表达含义，GPUI 上下文沿用 `cx`。
- 模块之间显式导入业务类型。测试模块可以使用 `use super::*`。优先私有、`pub(super)` 或 `pub(crate)`，仅对跨 crate 调用开放必要接口。
- 文件接近 400 行、业务函数超过约 60 行时检查是否混入其他职责。按行为拆分，不为行数机械拆分 GPUI 布局。
- 可恢复错误使用 `Result`、`?` 和 `anyhow::Context`。用户输入、文件、网络和子进程失败要能定位操作。生产代码中的 `expect` 应说明成立条件。测试可用 `unwrap`。
- JVM 请求和耗时工作交给后台任务，完成后在窗口上下文更新状态。不要在 UI 线程等待其他进程释放锁。

## Rust 注释规范

注释默认用简体中文，代码标识符、协议字段、错误原文和 Rustdoc 标题保留原样。先写清楚名字和结构，再补读者无法从代码直接判断的信息。

| 写法 | 适用位置 | 写什么 |
| --- | --- | --- |
| `//!` | crate 根、公开模块及有独立职责的内部模块开头 | 用一两句交代职责、边界和入口。跨模块引用使用 Rustdoc 链接 |
| `///` | 核心库对外公开的类型、字段、枚举变体、函数和方法 | 首句能独立说明用途。补充调用条件、单位、默认值、返回语义和副作用中与调用者相关的内容 |
| `//` | 紧邻实现或测试中需要解释的代码 | 写明约束的原因、去掉保护的后果或兼容的具体版本。内部简单函数、UI 布局和显然的断言无需逐行解释 |

- 文档紧贴声明，写在 `#[derive]` 等属性之前。代码标识符用反引号，关联接口用 Rustdoc 文档内链接。参数含义写进叙述，避免复制函数签名、作者、日期或变更记录。
- 失败原因会影响调用方决策时写 `# Errors`，尤其要区分操作尚未执行、执行结果未知和后续保存失败。存在调用者可触发的 panic 时写 `# Panics`。如引入 `unsafe`，接口用 `# Safety` 说明调用条件，代码块前用 `// SAFETY:` 说明条件如何得到保证。
- 输入形状、返回类型或边界容易误解时写 `# Examples`。示例用最小虚构数据和断言，默认可直接运行，不读真实收藏、不挂载 JVM、不执行真实业务。需要环境的场景放在 `tests/live_tests.rs`。
- 行为变化时同步修改注释和测试。临时兼容逻辑写出适用条件和移除依据。不要保留废弃代码，也不要写只有“后续优化”的 TODO。

参考项目内的 [调用失败语义](src/arthas.rs)、[文件锁与冲突处理](src/library.rs) 和 [JSONPath 可运行示例](src/results.rs)。接口文档说明调用者遇到冲突后怎么做，锁旁的注释解释为什么不能锁住会被替换的 JSON 文件。

修改公开文档后，在已配置 Rust 的终端执行以下检查。本机可先运行 `. .\.build\env.ps1`。日常 `.\build.ps1 -CheckOnly` 也会运行文档示例。

```powershell
cargo rustdoc --locked --no-default-features --lib -- -D warnings -D missing_docs
cargo test --locked --no-default-features --doc
```

## 必须保持的行为

- 仅访问本机目标。导入文件只填充草稿，禁止隐式挂载或执行。不得记录明文请求参数、凭据和响应内容。
- 真实调用必须经用户确认。确认时比对 PID、端口、ClassLoader、草稿和输出方式。执行前再次验证 PID 和签名。探测序列化库使用固定输入。业务调用超时或状态未知时禁止自动重试。
- 切换目标时清理所有标签中的旧加载器、候选和预览。已返回的数据保留原 PID。格式切换、JSONPath、搜索和导出只读缓存，提取失败保留当前视图。
- 历史只留签名和空参数模板。收藏明文保存需要用户确认。保存必须持有稳定的同目录锁，从读取旧数据、比较版本到临时文件替换全程覆盖。写入成功后才更新内存。历史保存失败不能丢失已返回结果。
- 改草稿或收藏格式时同时检查 `examples/`、旧数据读写、README 和测试。保留精确数字及未知字段校验。

## 验证与交付

在项目根目录使用 PowerShell，优先走 `build.ps1`。脚本加载可选的本机环境，禁止提交 `.build/`、`target/`、`dist/`、本地诊断输出和压缩包。应用保留 `Cargo.lock`。

1. 核心逻辑可单跑 `cargo test --locked --no-default-features --lib`。模块内写单元测试，涉及文件的测试使用隔离目录，避免写真实收藏库。
2. 常规检查用 `.\build.ps1 -CheckOnly`，包含 rustfmt、全部目标和特性的严格 Clippy、默认测试。不要用忽略警告或跳过断言换取通过。
3. 改调用链用 `.\build.ps1 -CheckOnly -LiveTests`。真实集成测试在 `tests/live_tests.rs`，仅操作测试自身启动的 JVM。UI 交互变动额外检查对应的窗口行为。
4. `.\build.ps1` 更新开发版。正式打包前核对 `Cargo.toml`、`Cargo.lock` 和 README 的版本，执行 `.\build.ps1 -Release -LiveTests`。核对 ZIP 中的 exe 与 release 构建一致。发布包仅输出到 dist，同名文件保留。打包不触发上传或发布。
