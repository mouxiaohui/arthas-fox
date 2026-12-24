//! Arthas Fox 核心库，可在不启用 GPUI 的情况下使用。
//!
//! 用 [`library::import()`] 读取草稿，用 [`invoke::Draft::command`] 离线预览。
//! 只有在用户确认目标和参数后，才应调用 [`arthas::Target::invoke`] 执行业务方法。
//! [结果处理模块](crate::results)只读取已有响应，切换视图无需再次调用 JVM。

pub mod arthas;
pub mod invoke;
pub mod library;
pub mod results;
