use super::{
    components::{btn, card, col, hint, icon, label, row, tap, title},
    theme::{BLUE, LINE, PANEL},
};
use crate::app::{Act, Choice, MainWindow, Pending};
use arthas_fox::library::Item;
use gpui_kit::{
    component::{
        input::Textarea,
        resizable::{h_resizable, resizable_panel},
    },
    *,
};
impl MainWindow {
    pub(super) fn editors(&self, cx: &Context<Self>) -> Div {
        let head = || {
            row()
                .justify_between()
                .h(px(41.))
                .px_3()
                .flex_none()
                .border_b_1()
                .border_color(rgb(LINE))
        };
        let pane = || card().min_w_0().size_full();
        let sheet = || {
            div()
                .flex_1()
                .min_h_0()
                .p_3()
                .font_family("Consolas")
                .text_size(px(14.))
        };
        let types = self.tab().types.read(cx).value();
        let tip = argument_hint(types.trim());
        let left = pane()
            .child(
                head()
                    .child(
                        row().child(title("请求参数").text_size(px(14.))).child(
                            div()
                                .bg(rgb(0xeaf1ff))
                                .text_color(rgb(BLUE))
                                .rounded_sm()
                                .text_size(px(11.))
                                .px_1()
                                .child("JSON"),
                        ),
                    )
                    .child(
                        row()
                            .child(btn(cx, "template", "生成模板", "", Act::Template))
                            .child(btn(cx, "format", "格式化", "", Act::Format)),
                    ),
            )
            .child(
                sheet().child(
                    Textarea::new(&self.tab().args)
                        .appearance(false)
                        .bordered(false)
                        .disabled(self.busy)
                        .h(relative(1.)),
                ),
            )
            .child(
                div()
                    .px_3()
                    .pb_2()
                    .child(label(tip).text_size(px(12.)).truncate()),
            );
        let mut right = pane().child(self.output_head(cx));
        if self.tab().viewer.tree.is_some() {
            right = right.child(self.tree_view(cx));
        } else if self.tab().choices.is_empty() {
            right = right.child(
                sheet().bg(rgb(0xfafcff)).child(
                    Textarea::new(&self.tab().output)
                        .appearance(false)
                        .bordered(false)
                        .readonly(true)
                        .h(relative(1.)),
                ),
            );
        } else {
            let mut rows = col()
                .id("choices")
                .min_h_0()
                .flex_1()
                .overflow_y_scroll()
                .p_2();
            for (i, item) in self.tab().choices.iter().enumerate() {
                let (name, hash) = match item {
                    Choice::Class(n, h) => (n.clone(), h),
                    Choice::Method(m) => (format!("{}({})", m.name, m.types.join(", ")), &m.hash),
                };
                rows = rows.child(
                    tap(cx, format!("pick{i}"), Act::Pick(item.clone()))
                        .p_2()
                        .flex_none()
                        .rounded_md()
                        .hover(|d| d.bg(rgb(PANEL)))
                        .child(
                            col()
                                .min_w_0()
                                .child(div().text_color(rgb(BLUE)).child(name))
                                .child(label(format!("ClassLoader   {hash}"))),
                        ),
                )
            }
            right = right.child(rows)
        }
        div().min_h_0().flex_1().child(
            h_resizable("editors")
                .child(
                    resizable_panel()
                        .visible(!self.tab().viewer.maximized)
                        .size_range(px(306.)..Pixels::MAX)
                        .pr_1()
                        .child(left),
                )
                .child(
                    resizable_panel()
                        .size_range(px(235.)..Pixels::MAX)
                        .pl_1()
                        .child(right),
                ),
        )
    }
    pub(super) fn confirmation(&self, p: &Pending, cx: &Context<Self>) -> Div {
        let (note, ok) = match p {
            Pending::Close(i) => (
                format!("关闭第 {} 个标签并放弃未保存的修改？", i + 1),
                "确认关闭",
            ),
            Pending::Remove(item) => match item {
                Item::Folder(i) => (
                    format!(
                        "移除目录「{}」？其中的收藏将回到未分组。",
                        self.library.folders[*i]
                    ),
                    "移除目录",
                ),
                Item::Favorite(i) => (
                    format!("移除收藏 {}？", self.library.favorites[*i].draft.title()),
                    "移除收藏",
                ),
                _ => ("移除这条历史记录？".to_string(), "移除记录"),
            },
            Pending::Attach(process) => (
                format!(
                    "向 {}（PID {}）挂载 Arthas？将自动分配端口，仅监听本机。",
                    process.display_name(),
                    process.pid
                ),
                "确认挂载",
            ),
            Pending::Save(d) => (
                format!(
                    "方法和参数将明文保存在本机，请先去掉敏感信息。\n{}",
                    d.title()
                ),
                "确认收藏",
            ),
            Pending::Invoke(request) => (
                format!(
                    "PID {}  ·  {}  ·  将真实调用方法，可能写库或发消息。\n{}.{}",
                    request.target.pid,
                    request.output.label(),
                    request.draft.class,
                    request.draft.signature()
                ),
                "确认执行",
            ),
        };
        row()
            .flex_none()
            .rounded_md()
            .p_2()
            .bg(rgb(0xfff3da))
            .text_color(rgb(0x925108))
            .child(icon("triangle-alert"))
            .child(
                div()
                    .id("confirm-note")
                    .min_w_0()
                    .flex_1()
                    .max_h(px(66.))
                    .overflow_y_scroll()
                    .tooltip(hint(note.clone()))
                    .child(note),
            )
            .child(btn(cx, "cancel", "取消", "", Act::Cancel))
            .child(btn(cx, "ok", ok, "check", Act::Confirm))
    }
}

fn argument_hint(types: &str) -> String {
    if types.is_empty() {
        "无参方法填写 []".into()
    } else if types.contains(',') {
        format!(
            "按声明顺序填写 {} 个参数，使用 JSON 数组",
            types.split(',').count()
        )
    } else if matches!(types, "java.lang.String" | "String") {
        "字符串用双引号包裹，例如 \"JD123456\"".into()
    } else {
        "单个参数直接填写，无需外层数组".into()
    }
}

#[cfg(test)]
mod tests {
    use super::argument_hint;

    #[test]
    fn hints_follow_argument_shape() {
        assert!(argument_hint("").contains("[]"));
        assert!(argument_hint("java.lang.String").contains("双引号"));
        assert!(argument_hint("demo.Request").contains("无需外层数组"));
        assert!(argument_hint("int, java.lang.String, boolean").contains("3 个参数"));
    }
}
