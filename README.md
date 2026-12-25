# Arthas Fox 0.3.0

`arthas-fox` 是基于 Rust、GPUI 和 GPUI Kit 的 Windows x64 桌面客户端。解压后运行 `ArthasFox.exe`，源码开发版位于 `dist\ArthasFox.exe`。本地构建未签名。

## 工作区

- 左侧导航切换 JVM、收藏、历史、搜索和示例。连接成功后自动收起 JVM 列表，点击左侧 JVM 或顶部进程名可重新打开。其他侧栏可再次点击当前入口收起。拖动侧栏右边界，或请求与结果之间的分隔线可调整宽度。
- 点「选择 JVM」，按进程名或 PID 搜索，点击目标即可连接或切换。已有 Arthas 服务会直接复用，首次挂载需核对进程并确认，端口由系统自动分配。切换前无需断开，取消挂载或连接其他进程失败时保留原连接。
- 「已连接」表示当前目标。「已挂载」表示上次核验过该服务，刷新时进程和端口归属仍匹配。「未连接」的进程也可能由其他工具挂载，点击后会查找已有服务。悬停查看已知端口。
- 「收藏」「预览命令」「执行方法」位于方法配置区右上角。需要确认时，请在配置区下方核对提示。最大化结果后仍可确认或取消。
- Java 类和参数类型默认显示短名，悬停查看完整名称，点击编辑原值。展开「高级配置」可以填写 ClassLoader Hash 或直接选择 1 至 5 层。收起后仍会显示已填的加载器和非默认层级。
- 「新建」、打开收藏、历史记录或示例都会增加一个标签。标签分别保留输入、命令预览或结果。点击标签右侧的 × 关闭，左右箭头轮换标签。标签与分栏宽度仅在本次窗口中保留。关闭窗口前请自行保存需要的内容。
- 标签共享顶部 JVM 连接。断开或重新连接时，所有标签都会清空 ClassLoader Hash、类与方法候选及旧命令预览。已返回的结果保留来源 PID。调用期间请等当前操作完成再切换标签。
- 按 `Ctrl+P` 搜索收藏和历史。可组合输入目录、别名、类名、方法签名或 Bean 名称，用空格分隔。支持 `options()`、`options(String)` 及 `options(java.lang.String)`。用方向键选择，回车在新标签打开，Esc 返回。搜索不会匹配实际请求值。悬停在签名上可查看完整类名和参数类型。
- 收藏默认进入「未分组」。点「新建目录」创建一级目录，拖动收藏到目录标题可移动，拖到另一条收藏上可排序，目录之间也能拖动排序。点「改名」可改目录名或收藏别名，清空别名恢复默认显示。删除目录会把收藏移回「未分组」。
- 支持直接读取 0.1.x 的收藏和历史。旧版写回收藏库时会丢失新增的目录和别名，请先关闭旧版。保存期间其他新版窗口会提示稍后再试。如果其他窗口已经保存了更新，请重新打开客户端再修改。收藏库旁边的 `library.lock` 是空的锁文件，退出程序后仍会保留，无需删除。请避免同时使用未加锁的旧版客户端。

## 先试拍拍物流查询

1. 启动后默认打开「拍拍物流查询」。在左侧 JSON 编辑区填写实际的 `logisticsNo`。SDK 会根据环境凭证确定 `scvVenderId`。
2. 不连接 JVM 也可以点「预览命令」和「复制」，粘贴到已有的 Arthas 控制台。修改参数后请重新预览。
3. 如需直接执行，在「本机 JVM」中选择目标服务，按提示核对 PID。若出现挂载提示，点「确认挂载」。
4. 对于 Spring 管理的 PpSdk，建议选择「Spring Bean」，填写 `ppSdk`，核对当前服务的拍拍环境。默认「唯一实例」只在堆中恰好有一个匹配对象时执行。有多个 ApplicationContext 时 Spring 模式也会停止。
5. 在结果区选 JSON 或 TEXT，点「执行方法」后核对 PID、方法、参数、输出方式和环境，再点「确认执行」。结果标题旁的耗时包含确认后的核验、网络和方法调用。

执行会真实影响所选进程及其依赖。不会模拟 HTTP 登录、租户上下文或自动回滚。超时或断连时结果可能未知，请先核实业务状态。直接复制命令到控制台会跳过客户端执行前的 PID 和签名检查。

## 查看和导出结果

新标签默认选择 **JSON**。每个标签独立保存输出选择和最近一次成功返回的结果，关闭标签后清空。切换格式同时改变当前视图和下次调用的输出方式。查看、搜索、提取、复制和导出都只读取本地缓存。预览命令或遇到错误后，点「上次结果」可回看，并通过标题中的 PID 核对来源。

- **JSON** 在目标 JVM 中序列化返回值，桌面端格式化并高亮，支持对象、数组、字符串、数字、布尔值和 `null`。如果 Java 字符串本身包含 JSON 对象或数组，会继续解析。查看原始返回请点 TEXT。树形视图支持点节点逐层折叠、折叠子节点和全部展开。
- **TEXT** 在执行时使用 Arthas 原有的展开方式，展开层级由 `-x` 控制。从 JSON 切到 TEXT 会显示同一次调用的原始结果，例如 `@String[{"id":1}]`。从 TEXT 切到 JSON 时，能解析的值会直接展示。普通 Arthas 对象展开文本可能缺失字段或类型信息，这时会保留原文并提示。若需要重新获取 JSON，请先判断是否适合再次执行该方法。
- 按 `Ctrl+F` 搜索结果，树形下会转到格式化文本并显示匹配数。点右上角的最大化图标可以收起请求区，再点一次恢复。
- 在 JSONPath 栏输入 `$.data.list[0]` 提取第一项，或输入 `$.data.list[*].name` 提取所有名称，按回车或点对勾。每次都从完整结果查询，命中一个节点直接展示，多个节点展示为数组，查询出错或未命中会保留当前视图。点回转箭头恢复完整结果。
- 复制和导出使用当前显示的内容。JSON 和树形导出为 UTF-8 的 `.json`，TEXT 或无法解析的原文导出为 `.txt`。折叠节点不影响导出，已应用 JSONPath 时只导出提取的部分。结果中可能含敏感数据，请妥善保管。

连接后，预览或执行前会先核对方法签名。ClassLoader Hash 留空时，若同名方法只来自一个加载器，程序会自动回填 Hash，保留已输入的参数，无需先点「获取方法」。手填或从列表选择的 Hash 必须与目标方法匹配。确认执行后还会再次核对 PID、加载器和签名。

JSON 模式使用固定字符串依次探测该加载器中的 Fastjson、Fastjson2 和 Jackson 2。探测均未通过时会在业务调用前停止，可选择 TEXT 跳过探测。离线预览默认使用 Fastjson。程序不向 JVM 安装序列化库，也不更改 Arthas 全局配置。对象入参仍需 Fastjson 1.x。

JSON 序列化可能触发 getter 或延迟加载，字段和日期格式取决于库的默认行为，Jackson 使用新建的 ObjectMapper。遇到循环引用、特殊类型、超时或超出响应限制时，业务方法可能已执行，客户端不会自动重试。

## 连接与恢复

- 启动、打开或刷新 JVM 列表时，客户端通过 JDK 的 `jps` 和 Windows 自带的 `netstat` 核对进程和监听端口，清理失效记录。连接缓存保存在 `%LOCALAPPDATA%\ArthasStudio\sessions.json`，只包含 PID、主类名或 JAR 路径和端口。重启后点选进程即可重新连接。
- 选择进程后，客户端只检查该 PID 在 `127.0.0.1` 监听的端口，通过 `/index.html` 识别标准 Arthas 控制台，再调用本机 HTTP API 核验 PID。未找到服务时，确认挂载后会再检查一次。不会自动挂载全部 JVM。
- 使用自定义控制台或其他监听地址时，若已有本机 HTTP 服务但未被识别，请取消挂载，在未连接状态下展开列表底部的「按已有端口连接」，输入对应的本机端口。

## 调用其他方法

点「新建」，输入类名片段或完整类名后查找类，选择右侧的类和方法。仅显示已加载的类和当前类声明的 public 方法。若已知完整类名，可直接点「获取方法」。输入方法名后再获取，会把匹配项排在前面。选择方法会替换当前参数。

| 方法参数 | 参数类型输入 | JSON 输入 |
| --- | --- | --- |
| 无参 | 留空 | `[]` |
| 单个字符串 | `java.lang.String` | `"JD123456"` |
| 两个整数 | `int, int` | `[5, 8]` |
| 页码和类目列表 | `java.lang.Integer, java.util.List` | `[1, [30082]]` |
| 单个列表 | `java.util.List` | `[30082, 30083]` |
| 一个 DTO | 该类的完整名称 | `{"logisticsNo":"JD123456"}` |

- 列表类型填 `java.util.List`，省略泛型。空列表填 `[]`。元素可以是字符串、布尔值、`null` 或有符号整数。32 位范围内的整数按 `Integer` 传入，超出后按 `Long` 传入，最大支持 64 位。请核对方法要求的元素类型，例如 `[30082]` 可用于 `List<Integer>`，无法自动转为 `List<Long>`。
- 单个 DTO 点「生成模板」会读取已加载类的第一层实例字段，替换编辑区内容。请按业务要求调整。对象入参需要目标应用包含 `com.alibaba.fastjson.JSON`。Base64 用于传递字符串，内容可还原。
- 同名重载按参数类型和调用方式区分。选择 `options()` 时参数类型留空，JSON 填 `[]`。选择 `options(java.lang.String)` 时可填 `"JD"` 或 `null`。有参调用使用 JDK 的 `MethodHandles.publicLookup()` 锁定签名，要求声明类及方法公开可访问。
- 同名方法来自多个类加载器时，先在列表中选择目标加载器对应的方法，或填写 ClassLoader Hash。暂不支持对象列表、嵌套列表、Java 数组和 char 参数。仅在受信任的本地开发环境使用。
- 历史记录保留最近 30 个成功调用的方法签名和空参数模板。手动收藏会在确认后把参数明文写入 `%LOCALAPPDATA%\ArthasStudio\library.json`。改名后继续使用此路径，已有收藏和历史无需迁移。请勿收藏凭据。点击记录右侧的 × 并确认可移除记录。
- 当前只支持本机无认证的 Arthas HTTP API。挂载仅绑定 127.0.0.1，禁用 Telnet。断开或退出不会停止 JVM 内的 Arthas。每次响应最多读取 2 MiB。

## 本机依赖

本机已用 JDK 21、Arthas 4.3.6 验证。扫描进程使用 jps。JDK 查找顺序为 `ARTHAS_FOX_JAVA_HOME`、`D:\Java\jdk21`、`JAVA_HOME`、`PATH`。挂载从 %USERPROFILE%\.arthas\lib 下选择版本号最高的本地发行包，也可设置 `ARTHAS_FOX_ARTHAS_HOME` 指向同时含 arthas-core.jar 和 arthas-agent.jar 的目录。已有 HTTP 服务可直接连接。

未设置新变量时，仍可使用旧版的 `STUDIO_JAVA_HOME` 和 `STUDIO_ARTHAS_HOME`。

## IDEA 对接预留

IDEA 插件暂未开发。未来插件可以读取源码方法签名，生成 UTF-8 JSON 文件，以两个独立参数 `--open` 和文件绝对路径启动客户端。每次启动打开新窗口，仅导入草稿，不挂载、不执行。示例在 `examples\paipai.json` 和 `examples\demo.json`。

```powershell
# 在解压目录运行。源码开发版改用 .\dist\ArthasFox.exe
.\ArthasFox.exe --open .\examples\demo.json
```

协议模型在 `src/invoke.rs`。version 固定为 1，class、method、types、args 必填。mode 为 instance、static 或 spring，Spring 模式同时传 bean。depth 可选 1 到 5，默认 3。禁止在草稿中传目标 PID、命令或自动执行标志，未知字段会被拒绝。文件上限 512 KiB。

## 源码构建和验证

仅运行客户端无需 Rust。开发环境使用 PowerShell 7.3+、Windows x64 MSVC、Windows SDK 和 C++ 构建工具。根目录的 `rust-toolchain.toml` 选择 stable、rustfmt 和 Clippy。构建脚本优先加载本机可选的 `.build\env.ps1`，其他机器可以直接使用 rustup 和 Visual Studio 开发者终端。

| 命令 | 用途 |
| --- | --- |
| `.\build.ps1 -CheckOnly` | 检查格式、严格 Clippy 和默认测试，不写入 dist |
| `.\build.ps1` | 检查通过后构建开发版，更新 `dist\ArthasFox.exe` |
| `.\build.ps1 -CheckOnly -LiveTests` | 额外编译 Java 示例并运行真实 JVM 测试 |
| `.\build.ps1 -Release -LiveTests` | 检查并构建优化版，生成 `dist\ArthasFox-<版本>-win-x64.zip`，不覆盖同名包 |
| `cargo test --locked --no-default-features --lib` | 在已配置 Rust 的终端单独运行核心库测试，无需编译 GPUI |

发布包从 Cargo 读取版本，包含优化版程序、使用说明、图标许可和四个示例文件。版本更新、测试和打包约定见源码目录中的 `AGENTS.md`。

执行 `.\build.ps1 -LiveTests` 可额外启动并回收独立测试 JVM，验证真实挂载、Spring Bean、DTO、类搜索、重载、三种 JSON 序列化库和没有序列化库时的行为。默认从本机 Maven 缓存加载 Spring 6.2.12、Fastjson 1.2.83、Fastjson2 2.0.58 和 Jackson 2.19.2，也可用 `ARTHAS_FOX_TEST_LIBS`（兼容旧名 `STUDIO_TEST_LIBS`）指定这些测试库的 classpath。它们不会打包进客户端。

在项目根目录运行下面两行可单独体验本地回显示例。挂载 StudioDemo 后在左侧「示例」中选择「本地回显示例」，选 TEXT，点执行并确认，预期返回 `@String[Local / JD123456]`。体验结束后在启动 Java 的终端按 Ctrl+C。

```powershell
& 'D:\Java\jdk21\bin\javac.exe' -encoding UTF-8 -d target\demo examples\StudioDemo.java
& 'D:\Java\jdk21\bin\java.exe' -cp target\demo demo.StudioDemo
```

要体验 JSON，请改用下面的启动命令，按本机实际位置调整 jar 路径。挂载该进程后选择 `demo.StudioDemo` 的 `report()` 方法，参数类型留空，参数填 `[]`。首次返回的 `calls` 是 1。可用上文的 JSONPath 示例提取数据，再调用 `reportCalls()` 检查调用次数。

```powershell
& 'D:\Java\jdk21\bin\java.exe' -cp "target\demo;$HOME\.m2\repository\com\alibaba\fastjson2\fastjson2\2.0.58\fastjson2-2.0.58.jar" demo.StudioDemo
```
