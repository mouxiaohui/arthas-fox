use super::{Choice, MainWindow, read, write};
use anyhow::Result;
use arthas_fox::invoke::Mode;
use gpui_kit::{Context, Window};

impl MainWindow {
    pub(super) fn search_classes(&mut self, w: &mut Window, cx: &mut Context<Self>) -> Result<()> {
        let target = self.target()?;
        let name = read(&self.tab().class, cx);
        self.run(
            "正在查找类…",
            w,
            cx,
            move || target.search(&name),
            |s, items, _, _| {
                s.status = format!("找到 {} 个类，请在右侧选择", items.len());
                s.tab_mut().hide_result();
                s.tab_mut().panel = "已加载的类".into();
                s.tab_mut().choices = items
                    .into_iter()
                    .map(|(name, hash)| Choice::Class(name, hash))
                    .collect();
                Ok(())
            },
        );
        Ok(())
    }
    pub(super) fn load_methods(&mut self, w: &mut Window, cx: &mut Context<Self>) -> Result<()> {
        let hash = self.tab().specified_hash(cx);
        let target = self.target()?;
        let class = read(&self.tab().class, cx);
        self.run(
            "正在读取方法签名…",
            w,
            cx,
            move || target.methods(&class, &hash),
            |s, mut items, _, cx| {
                s.status = format!("找到 {} 个 public 方法，请在右侧选择", items.len());
                s.tab_mut().hide_result();
                s.tab_mut().panel = "可用方法".into();
                let query = read(&s.tab().method, cx).to_lowercase();
                items.sort_by_key(|item| !item.name.to_lowercase().contains(&query));
                s.tab_mut().choices = items.into_iter().map(Choice::Method).collect();
                Ok(())
            },
        );
        Ok(())
    }

    pub(super) fn pick(
        &mut self,
        choice: Choice,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<()> {
        self.tab_mut().auto_hash = None;
        match choice {
            Choice::Class(name, hash) => {
                write(&self.tab().class, name, w, cx);
                write(&self.tab().hash, hash, w, cx);
                self.tab_mut().choices.clear();
                self.load_methods(w, cx)?;
            }
            Choice::Method(method) => {
                write(&self.tab().hash, method.hash, w, cx);
                write(&self.tab().method, method.name, w, cx);
                write(&self.tab().types, method.types.join(", "), w, cx);
                self.tab_mut().mode = if method.is_static {
                    Mode::Static
                } else {
                    Mode::Instance
                };
                self.tab().set_args(&self.tab().form(cx).shape(), w, cx);
                self.tab_mut().show("执行结果", String::new(), w, cx);
                self.status = "已填入签名。对象参数可点击「生成模板」读取字段".into();
            }
        }
        Ok(())
    }
    pub(super) fn populate_template(
        &mut self,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<()> {
        let draft = self.tab().form(cx);
        let value = draft.shape();
        if value.is_object() {
            let hash = read(&self.tab().hash, cx);
            let target = self.target()?;
            let ty = draft.types[0].clone();
            self.run(
                "正在读取对象字段…",
                w,
                cx,
                move || target.template(&ty, &hash),
                |s, val, w, cx| {
                    s.tab().set_args(&val, w, cx);
                    s.status = "已填入第一层字段，请核对实际需要的参数".into();
                    Ok(())
                },
            )
        } else {
            self.tab().set_args(&value, w, cx)
        }
        Ok(())
    }
}
