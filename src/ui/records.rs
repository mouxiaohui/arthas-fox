use super::{
    components::{Drag, col, hint, icon, label, row, small, tap},
    theme::BLUE,
};
use crate::app::{Act, MainWindow};
use arthas_fox::library::{Edit, Item};
use gpui_kit::{component::Sizable, prelude::FluentBuilder as _, *};
fn droppable(el: Stateful<Div>, item: Item, cx: &Context<MainWindow>) -> Stateful<Div> {
    el.drag_over::<Drag>(|d, _, _, _| d.bg(rgb(0xcddfff)))
        .on_drop(cx.listener(move |s, d: &Drag, w, cx| s.action(Act::Move(d.0, item), w, cx)))
}
fn draggable(
    el: Stateful<Div>,
    item: Item,
    text: String,
    cx: &Context<MainWindow>,
) -> Stateful<Div> {
    droppable(
        el.on_drag(Drag(item, text), |d, _, _, cx| cx.new(|_| d.clone())),
        item,
        cx,
    )
}
impl MainWindow {
    pub(super) fn record(&self, item: Item, search: bool, active: bool, cx: &Context<Self>) -> Div {
        let (d, alias, source) = match item {
            Item::Favorite(i) => {
                let f = &self.library.favorites[i];
                (&f.draft, f.label.name.as_str(), "收藏")
            }
            Item::History(i) => (&self.library.history[i], "", "历史"),
            _ => unreachable!(),
        };
        let signature = d.signature();
        let class = d.class.rsplit('.').next().unwrap_or("");
        let detail = if search {
            format!("{source}  ·  {class}")
        } else {
            class.to_owned()
        };
        let full = format!("{}.{}  ·  {}", d.class, signature, d.mode.label());
        let text = col()
            .flex_1()
            .min_w_0()
            .gap_1()
            .when(!alias.is_empty(), |el| {
                el.child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .truncate()
                        .child(alias.to_owned()),
                )
            })
            .child(div().text_color(rgb(BLUE)).truncate().child(signature))
            .child(label(detail).truncate().text_size(px(11.)));
        let mut open = tap(cx, format!("open-{item:?}"), self.open_item(item))
            .flex_1()
            .min_w_0()
            .p_2()
            .rounded_md()
            .when(active, |d| d.bg(rgb(0xe1ebff)))
            .hover(|d| d.bg(rgb(0xeaf0fb)))
            .tooltip(hint(full))
            .child(text);
        if !search && matches!(item, Item::Favorite(_)) {
            open = draggable(open, item, d.title(), cx);
        }
        row()
            .flex_none()
            .gap_0()
            .child(open)
            .when(!search && matches!(item, Item::Favorite(_)), |d| {
                d.child(small(
                    cx,
                    format!("rename-{item:?}"),
                    Act::StartEdit(Edit::Rename(item)),
                    "改名",
                ))
            })
            .when(!search, |d| {
                d.child(
                    small(cx, format!("remove-{item:?}"), Act::Remove(item), "×")
                        .tooltip(hint("移除记录".into())),
                )
            })
    }
    pub(super) fn favorites(&self, mut list: Stateful<Div>, cx: &Context<Self>) -> Stateful<Div> {
        let folders = std::iter::once((Item::Root, "")).chain(
            self.library
                .folders
                .iter()
                .enumerate()
                .map(|(i, f)| (Item::Folder(i), f.as_str())),
        );
        for (item, name) in folders {
            let root = item == Item::Root;
            let closed = self.collapsed.contains(name);
            let display = if root { "未分组" } else { name }.to_string();
            let entries = self
                .library
                .favorites
                .iter()
                .enumerate()
                .filter(|(_, f)| f.label.folder == name);
            let count = entries.clone().count();
            let open = tap(
                cx,
                format!("folder-{item:?}"),
                Act::ToggleFolder(name.into()),
            )
            .min_w_0()
            .flex_1()
            .py_2()
            .px_1()
            .rounded_md()
            .gap_1()
            .hover(|d| d.bg(rgb(0xe9eef9)))
            .child(
                icon(if closed {
                    "chevron-right"
                } else {
                    "chevron-down"
                })
                .with_size(px(13.)),
            )
            .child(icon(if closed {
                "folder-closed"
            } else {
                "folder-open"
            }))
            .child(
                div()
                    .truncate()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(display.clone()),
            )
            .child(label(count.to_string()).text_size(px(11.)));
            let open = if root {
                droppable(open, item, cx)
            } else {
                draggable(open, item, display, cx)
            };
            list = list.child(row().gap_0().flex_none().child(open).when(!root, |el| {
                el.child(small(
                    cx,
                    format!("edit-{item:?}"),
                    Act::StartEdit(Edit::Rename(item)),
                    "改名",
                ))
                .child(
                    small(cx, format!("del-{item:?}"), Act::Remove(item), "×")
                        .tooltip(hint("移除目录，保留收藏".into())),
                )
            }));
            if !closed {
                for (i, _) in entries {
                    list = list.child(self.record(Item::Favorite(i), false, false, cx));
                }
            }
        }
        list
    }
}
