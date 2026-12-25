use super::theme::{BLUE, GRAY, INK, LINE, NAV, WHITE};
use crate::app::{Act, Field, MainWindow};
use arthas_fox::library::Item;
use gpui_kit::{
    component::{Icon, Sizable, input::Input},
    prelude::FluentBuilder as _,
    *,
};
pub(super) fn row() -> Div {
    div().flex().items_center().gap_2()
}
pub(super) fn col() -> Div {
    div().flex().flex_col()
}
pub(super) fn label(t: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(13.))
        .text_color(rgb(GRAY))
        .child(t.into())
}
pub(super) fn title(t: impl Into<SharedString>) -> Div {
    div()
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(px(15.))
        .child(t.into())
}
pub(super) fn icon(name: &'static str) -> Icon {
    Icon::default()
        .with_size(px(16.))
        .path(format!("icons/{name}.svg"))
}
pub(super) fn card() -> Div {
    col()
        .bg(rgb(WHITE))
        .border_1()
        .border_color(rgb(LINE))
        .rounded_lg()
        .overflow_hidden()
}
pub(super) fn tap(cx: &Context<MainWindow>, id: impl Into<SharedString>, a: Act) -> Stateful<Div> {
    row()
        .id(id.into())
        .cursor_pointer()
        .on_click(cx.listener(move |s, _, w, cx| s.action(a.clone(), w, cx)))
}
pub(super) fn tool(
    cx: &Context<MainWindow>,
    id: &'static str,
    ic: &'static str,
    tip: &'static str,
    act: Act,
) -> Stateful<Div> {
    tap(cx, id, act)
        .size(px(28.))
        .flex_none()
        .justify_center()
        .rounded_md()
        .text_color(rgb(GRAY))
        .hover(|d| d.bg(rgb(0xeaf1ff)).text_color(rgb(BLUE)))
        .tooltip(hint(tip.into()))
        .child(icon(ic))
}
pub(super) fn btn(
    cx: &Context<MainWindow>,
    id: &'static str,
    name: impl Into<SharedString>,
    ic: &'static str,
    a: Act,
) -> Stateful<Div> {
    let primary = matches!(a, Act::Invoke | Act::Confirm);

    tap(cx, id, a)
        .h(px(33.))
        .px_3()
        .rounded_md()
        .flex_none()
        .justify_center()
        .text_size(px(13.))
        .font_weight(FontWeight::MEDIUM)
        .bg(rgb(if primary { BLUE } else { WHITE }))
        .border_1()
        .border_color(rgb(if primary { BLUE } else { LINE }))
        .text_color(rgb(if primary { WHITE } else { INK }))
        .hover(move |el| el.bg(rgb(if primary { 0x204ccb } else { 0xf0f4ff })))
        .when(!ic.is_empty(), |el| el.child(icon(ic)))
        .child(name.into())
}
pub(super) fn input(f: &Field, busy: bool) -> Div {
    div().min_w_0().flex_1().child(Input::new(f).disabled(busy))
}
pub(super) fn entry(t: &'static str, control: impl IntoElement) -> Div {
    row()
        .min_w_0()
        .flex_1()
        .child(label(t).w(px(54.)).flex_none())
        .child(control)
}

#[derive(Clone)]
pub(super) struct Drag(pub(super) Item, pub(super) String);
impl Render for Drag {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .px_3()
            .py_2()
            .rounded_md()
            .bg(rgb(NAV))
            .text_color(rgb(WHITE))
            .text_size(px(13.))
            .max_w(px(490.))
            .child(self.1.clone())
    }
}
pub(super) fn hint(text: String) -> impl Fn(&mut Window, &mut App) -> AnyView {
    move |_, cx| cx.new(|_| Drag(Item::Root, text.clone())).into()
}
pub(super) fn small(
    cx: &Context<MainWindow>,
    id: String,
    act: Act,
    text: &'static str,
) -> Stateful<Div> {
    tap(cx, id, act)
        .text_size(px(11.))
        .text_color(rgb(GRAY))
        .flex_none()
        .p_1()
        .rounded_sm()
        .hover(|d| d.bg(rgb(0xe4ebfa)).text_color(rgb(BLUE)))
        .child(text)
}
