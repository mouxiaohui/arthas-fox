# <img src="assets/arthas-fox.svg" alt="" width="36" height="36" align="absmiddle"> Arthas Fox

Arthas Fox 是一款基于 [Arthas](https://github.com/alibaba/arthas) 的 Windows x64 桌面工具，可在本机正在运行的 Java 进程中调用方法并查看返回值。

## 主要功能

- **连接 JVM**：按进程名或 PID 查找本机 Java 进程，复用已有的 Arthas 服务或按需挂载。
- **查找方法**：搜索已加载的类，按参数类型选择重载方法，生成对象参数的 JSON 模板。
- **编辑参数**：JSON 高亮、行号和自动缩进，实时提示语法、参数数量和类型错误。点击语法提示可定位错误。在请求区按 `Ctrl+F` 查找，`Alt+Shift+F` 格式化，`Ctrl+Z` 撤销格式化或压缩。
- **调用方法**：支持静态方法、实例方法（需唯一匹配）和 Spring Bean 方法。可预览、复制 Arthas 命令，或确认后直接执行。
- **查看结果**：以 JSON 树或文本查看返回值，支持搜索、JSONPath 提取、复制和导出。
- **复用请求**：在多个标签页中编辑请求，按目录收藏常用请求，从历史记录恢复方法签名和空参数模板。
