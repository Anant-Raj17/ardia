use super::{COMMAND, EXPORT_BOOKMARKS};
use crate::look::Palette;
use crate::msg::Msg;
use crate::primitives::controls::{IconButton, PushButton, Toggle};
use crate::primitives::icons::Icon;
use crate::primitives::list::{Row, group};
use crate::primitives::tokens::typography::TextRole;
use crate::scale::px;
use crate::settings::{SettingsWindowView, panes};
use ardia_state::ProfileId;
use gpui::{AnyElement, SharedString, div, prelude::*};

pub(super) fn cmd(text: impl Into<String>) -> Msg {
    Msg::Command(SharedString::from(text.into()))
}

pub(super) fn sub(text: impl std::fmt::Display) -> Msg {
    cmd(format!("{COMMAND}{text}"))
}

pub(crate) fn tagged(selector: String, element: impl IntoElement) -> AnyElement {
    div()
        .debug_selector(move || selector)
        .child(element)
        .into_any_element()
}

pub(crate) trait TitleLine {
    fn title_line(self, title: impl Into<SharedString>) -> Self;
}

impl TitleLine for Row {
    fn title_line(self, title: impl Into<SharedString>) -> Self {
        let title: SharedString = title.into();
        self.title_element(TextRole::Body.apply(div()).child(title.clone()))
            .label(title)
    }
}

pub(crate) fn row(id: impl Into<SharedString>, p: &Palette) -> Row {
    let id: SharedString = id.into();
    Row::new(gpui::ElementId::Name(id), p)
}

pub(super) fn button(
    view: &SettingsWindowView,
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    msg: Msg,
) -> PushButton {
    let id: SharedString = id.into();
    PushButton::new(gpui::ElementId::Name(id), label, &view.look.p).on_click(view.emit.click(msg))
}

pub(super) fn glyph_button(
    view: &SettingsWindowView,
    id: impl Into<SharedString>,
    glyph: Icon,
    tooltip: &'static str,
    msg: Msg,
) -> IconButton {
    let id: SharedString = id.into();
    let p = view.look.p;
    IconButton::new(gpui::ElementId::Name(id), glyph, &p)
        .size(ardia_theme::tokens::icon_button::M)
        .tooltip(tooltip, &p)
        .on_click(view.emit.click(msg))
}

pub(super) fn toggle_control(
    view: &SettingsWindowView,
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    on: bool,
    disabled: bool,
    msg: impl Fn(bool) -> Msg + 'static,
) -> AnyElement {
    let id: SharedString = id.into();
    let emit = view.emit.clone();
    let selector = id.clone();
    div()
        .debug_selector(move || selector.to_string())
        .child(
            Toggle::new(gpui::ElementId::Name(id), on, &view.look.p)
                .label(label)
                .disabled(disabled)
                .on_toggle(move |value, window, cx| emit.send(msg(value), window, cx)),
        )
        .into_any_element()
}

pub(crate) fn site_icon(
    view: &SettingsWindowView,
    profile: &ProfileId,
    url: &str,
    side: f32,
) -> AnyElement {
    let p = view.look.p;
    let favicon = match view.host.page_favicon(profile, url) {
        Some(image) => crate::primitives::favicon::Favicon::Image(image),
        None => crate::primitives::favicon::favicon_of(url, None, None, ""),
    };
    div()
        .flex_none()
        .size(px(20.))
        .flex()
        .items_center()
        .justify_center()
        .child(crate::primitives::favicon::render_favicon(
            &favicon, side, &p,
        ))
        .into_any_element()
}

pub struct MenuItem {
    pub label: SharedString,
    pub checked: bool,
    pub command: String,
}

pub fn menu_popup(
    view: &SettingsWindowView,
    id: String,
    label: impl Into<SharedString>,
    min_width: f32,
    items: Vec<MenuItem>,
) -> AnyElement {
    let items = items
        .into_iter()
        .map(|item| panes::PopupItem {
            value: None,
            label: item.label,
            checked: item.checked,
            verbatim: false,
            msgs: vec![cmd(item.command)],
        })
        .collect();
    panes::popup(view, &id, label, min_width, false, items)
}

pub(super) fn collection_card(
    p: &Palette,
    title: &'static str,
    detail: Option<&'static str>,
    add: PushButton,
    rows: impl IntoIterator<Item = AnyElement>,
) -> AnyElement {
    let action = row("collection-action", p)
        .title(title)
        .when_some(detail, |row, text| row.description(text))
        .child(
            div()
                .flex_none()
                .debug_selector(|| "collection-add".into())
                .child(add),
        )
        .into_any_element();
    group(p, std::iter::once(action).chain(rows))
        .debug_selector(|| "collection-card".into())
        .into_any_element()
}

pub fn export_bookmarks_control(view: &SettingsWindowView) -> AnyElement {
    tagged(
        "button:profiles.exportBookmarks".into(),
        button(
            view,
            "button:profiles.exportBookmarks",
            "Export…",
            cmd(EXPORT_BOOKMARKS),
        )
        .disabled(view.sub.bookmarks_busy),
    )
}
