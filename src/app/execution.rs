use super::{MainWindow, Pending, read, write};
use anyhow::{Result, ensure};
use arthas_fox::{
    arthas::Target,
    invoke::{Draft, Output},
    results::Response,
};
use gpui_kit::{App, ClipboardItem, Context, Window};
use std::time::Instant;

/// 用户看到确认提示时的调用快照。执行前要与当前目标、草稿、加载器和输出方式逐项核对。
pub(crate) struct Invocation {
    pub(crate) target: Target,
    pub(crate) draft: Draft,
    hash: String,
    pub(crate) output: Output,
}

impl Invocation {
    fn verify(
        &self,
        target: Target,
        hash: &str,
        draft: &Draft,
        preview: Option<Output>,
    ) -> Result<()> {
        ensure!(
            self.target == target
                && self.hash == hash
                && self.draft == *draft
                && Some(self.output) == preview,
            "内容已变更，请重新确认"
        );
        Ok(())
    }
}

impl MainWindow {
    pub(super) fn prepare(
        &mut self,
        execute: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<()> {
        let draft = self.tab().draft(cx)?;
        let hash = self.tab().specified_hash(cx);
        let json = self.tab().viewer.json;
        draft.command(&hash)?;
        if execute {
            self.target()?;
        }
        if let Some(t) = self.target {
            self.run(
                "正在核对方法签名、加载器和输出方式，尚未调用业务方法…",
                w,
                cx,
                move || {
                    let (loader, output) = t.prepare_invocation(&draft, &hash, json)?;
                    Ok((draft, hash, loader, output))
                },
                move |s, (draft, hash, loader, output), w, cx| {
                    ensure!(
                        s.target == Some(t)
                            && s.tab().draft(cx)? == draft
                            && s.tab().specified_hash(cx) == hash
                            && s.tab().viewer.json == json,
                        "内容已变更，请重新预览或执行"
                    );
                    if hash.is_empty() && !loader.is_empty() {
                        s.tab_mut().auto_hash = Some(loader.clone());
                        write(&s.tab().hash, &loader, w, cx);
                    }
                    s.preview(execute, draft, loader, output, w, cx)
                },
            );
            return Ok(());
        }
        let output = if json { Output::Fastjson } else { Output::Text };
        self.preview(execute, draft, hash, output, w, cx)
    }
    fn preview(
        &mut self,
        execute: bool,
        draft: Draft,
        hash: String,
        output: Output,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<()> {
        let command = draft.command_with(&hash, output)?;
        if execute {
            self.pending = Some(Pending::Invoke(Invocation {
                target: self.target()?,
                draft,
                hash,
                output,
            }));
        }
        self.tab_mut().show("命令预览", command, w, cx);
        self.tab_mut().viewer.preview = Some(output);
        let mode = if self.target.is_none() && output != Output::Text {
            "离线预览 · 假定 Fastjson"
        } else {
            output.label()
        };
        self.status = format!("{mode}  ·  尚未执行，复制的命令包含实际参数");
        Ok(())
    }

    pub(super) fn copy(&mut self, cx: &mut App) -> Result<()> {
        let hash = read(&self.tab().hash, cx);
        let text = self.tab().output.read(cx).value().to_string();
        ensure!(!text.is_empty(), "没有可复制的内容");
        if let Some(output) = self.tab().viewer.preview {
            ensure!(
                text == self.tab().draft(cx)?.command_with(&hash, output)?,
                "参数或方法已变更，请重新预览命令后再复制"
            );
        }
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        self.status = "已复制右侧内容".into();

        Ok(())
    }

    pub(super) fn execute(
        &mut self,
        request: Invocation,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<()> {
        request.verify(
            self.target()?,
            &read(&self.tab().hash, cx),
            &self.tab().draft(cx)?,
            self.tab().viewer.preview,
        )?;
        let Invocation {
            target,
            draft,
            hash,
            output,
        } = request;
        let start = Instant::now();
        self.run(
            "正在执行，请勿重复调用…",
            w,
            cx,
            move || {
                target
                    .invoke(&draft, &hash, output)
                    .map(|response| (Response::new(response, target.pid, output), draft))
            },
            move |s, (response, draft), w, cx| {
                let elapsed_ms = start.elapsed().as_millis();
                s.tab_mut().receive(response, elapsed_ms, w, cx);
                s.status = format!("{} 已返回   ·   总耗时 {elapsed_ms} ms", draft.title());
                let mut lib = s.library.clone();
                lib.remember(draft);
                // 业务方法已经返回。历史写入失败只追加提示，避免用户误以为调用失败而再次执行。
                if let Err(e) = s.save(lib) {
                    s.status.push_str(&format!("   ·   历史保存失败 {e}"))
                }
                Ok(())
            },
        );
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{Draft, Invocation, Output, Target};

    #[test]
    fn confirmation_is_bound_to_target_loader_draft_and_output() {
        let target = Target { pid: 7, port: 8563 };
        let mut draft = Draft::example();
        let output = Some(Output::Jackson);
        let invocation = Invocation {
            target,
            draft: draft.clone(),
            hash: "abc".into(),
            output: Output::Jackson,
        };
        invocation.verify(target, "abc", &draft, output).unwrap();
        assert!(
            invocation
                .verify(Target { pid: 8, ..target }, "abc", &draft, output)
                .is_err()
        );
        assert!(
            invocation
                .verify(
                    Target {
                        port: 9000,
                        ..target
                    },
                    "abc",
                    &draft,
                    output
                )
                .is_err()
        );
        assert!(invocation.verify(target, "def", &draft, output).is_err());
        assert!(invocation.verify(target, "abc", &draft, None).is_err());
        assert!(
            invocation
                .verify(target, "abc", &draft, Some(Output::Text))
                .is_err()
        );
        draft.args = serde_json::json!(["changed"]);
        assert!(invocation.verify(target, "abc", &draft, output).is_err());
    }
}
