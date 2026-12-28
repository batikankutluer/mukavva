//! The content of the settings page.

use std::rc::Rc;
use std::time::Duration;

use gpui::{
    AnyElement, Context, Div, FontWeight, IntoElement, ParentElement as _, Pixels, Render,
    SharedString, Styled as _, Task, WeakEntity, Window, div, px, svg,
};
use gpui_component::button::Button;
use gpui_component::switch::Switch;
use gpui_component::{ActiveTheme as _, Disableable as _, Icon, Sizable as _};
use gpui_kit_assets::IconName;

use crate::app::{ExportBackup, ImportBackup, Writer, time};
use crate::icons::{WORDMARK, WORDMARK_RATIO};
use crate::news::RELEASES;
use crate::updater::Updater;

pub struct SettingsView {
    updater: Option<Rc<dyn Updater>>,
    writer: WeakEntity<Writer>,
    _refresh: Task<()>,
}

impl SettingsView {
    pub fn new(
        updater: Option<Rc<dyn Updater>>,
        writer: WeakEntity<Writer>,
        cx: &mut Context<Self>,
    ) -> Self {
        // The updater works on its own and does not tell when its state changes.
        let refresh = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_secs(1)).await;
                if this.update(cx, |_, cx| cx.notify()).is_err() {
                    break;
                }
            }
        });
        Self {
            updater,
            writer,
            _refresh: refresh,
        }
    }

    /// A row of a card: what it is about on the left, its control on the right.
    fn row(
        icon: IconName,
        title: impl Into<SharedString>,
        detail: impl Into<SharedString>,
        control: AnyElement,
        cx: &Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme();
        div()
            .flex()
            .items_center()
            .gap_3()
            .px_3()
            .py_2()
            .child(
                div()
                    .flex()
                    .flex_shrink_0()
                    .items_center()
                    .justify_center()
                    .size(px(32.))
                    .rounded(px(8.))
                    .bg(theme.accent)
                    .child(Icon::new(icon).small()),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(div().font_weight(FontWeight::MEDIUM).child(title.into()))
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child(detail.into()),
                    ),
            )
            .child(div().flex_shrink_0().child(control))
            .into_any_element()
    }

    /// Rows that belong together, on a card with lines between them.
    fn group(title: &'static str, rows: Vec<AnyElement>, cx: &Context<Self>) -> Option<Div> {
        let theme = cx.theme();
        let rows: Vec<_> = rows
            .into_iter()
            .enumerate()
            .map(|(index, row)| {
                let line = (index > 0).then(|| {
                    // It starts below the text, not below the icon.
                    div().h_px().ml(px(56.)).bg(theme.border)
                });
                div().children(line).child(row)
            })
            .collect();
        (!rows.is_empty()).then(|| {
            div()
                .flex()
                .flex_col()
                .gap_1p5()
                .child(
                    div()
                        .px_1()
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .child(title),
                )
                .child(
                    div()
                        .rounded(px(12.))
                        .border_1()
                        .border_color(theme.border)
                        .bg(theme.muted)
                        .children(rows),
                )
        })
    }

    fn writing_rows(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let Some(writer) = self.writer.upgrade() else {
            return Vec::new();
        };
        let linters = writer.read(cx).linter_switches();
        let spelling = writer.read(cx).spelling().map(|on| {
            let switch = Switch::new("spelling")
                .accessibility_label("Yazım denetimi")
                .checked(on)
                .on_change(cx.listener(|view, _: &bool, _, cx| {
                    view.writer
                        .update(cx, |writer, cx| writer.toggle_spelling(cx))
                        .ok();
                    cx.notify();
                }));
            Self::row(
                IconName::SpellCheck,
                "Yazım denetimi",
                "Yanlış yazılan Türkçe kelimelerin altını çizer.",
                switch.into_any_element(),
                cx,
            )
        });
        let linters: Vec<_> = linters
            .into_iter()
            .map(|(id, name, on)| {
                let switch = Switch::new(SharedString::from(format!("linter-{id}")))
                    .accessibility_label(name.clone())
                    .checked(on)
                    .on_change(cx.listener(move |view, _: &bool, _, cx| {
                        view.writer
                            .update(cx, |writer, cx| writer.toggle_linter(&id, cx))
                            .ok();
                        cx.notify();
                    }));
                Self::row(
                    IconName::BookMarked,
                    format!("{name} denetimi"),
                    "Yazarken kaynakça ve atıf hatalarını gösterir.",
                    switch.into_any_element(),
                    cx,
                )
            })
            .collect();
        spelling.into_iter().chain(linters).collect()
    }

    fn backup_rows(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        type Act = fn(&mut Writer, &mut Window, &mut Context<Writer>);
        let button = |id: &'static str, label: &'static str, act: Act| {
            let writer = self.writer.clone();
            Button::new(id)
                .outline()
                .small()
                .label(label)
                .on_click(move |_, window, cx| {
                    writer.update(cx, |writer, cx| act(writer, window, cx)).ok();
                })
                .into_any_element()
        };
        let save = button("backup", "Yedekle…", |writer, window, cx| {
            writer.export_backup(&ExportBackup, window, cx);
        });
        let open = button("restore-backup", "Yedek aç…", |writer, window, cx| {
            writer.import_backup(&ImportBackup, window, cx);
        });
        vec![
            Self::row(
                IconName::Archive,
                "Tüm yazıları yedekle",
                "Yazılar, görseller ve geçmişleri tek dosyada.",
                save,
                cx,
            ),
            Self::row(
                IconName::FolderOpen,
                "Yedekten geri yükle",
                "Yedekteki yazıları buradakilere ekler.",
                open,
                cx,
            ),
        ]
    }

    fn update_rows(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let writer = self.writer.clone();
        let news = Self::row(
            IconName::Newspaper,
            "Yenilikler",
            "Her sürümde nelerin değiştiği.",
            Button::new("news")
                .outline()
                .small()
                .label("Gör")
                .on_click(move |_, window, cx| {
                    writer
                        .update(cx, |writer, cx| {
                            writer.open_news(RELEASES.len(), window, cx)
                        })
                        .ok();
                })
                .into_any_element(),
            cx,
        );
        let Some(updater) = &self.updater else {
            return vec![news];
        };
        let busy = updater.busy();
        let detail = match (busy, updater.last_check()) {
            (true, _) => "Yeni sürüm denetleniyor veya indiriliyor…".into(),
            (false, Some(checked)) => format!("Son denetim: {}", time(checked)),
            (false, None) => "Henüz denetlenmedi.".into(),
        };
        let checking = updater.clone();
        let switching = updater.clone();
        vec![
            Self::row(
                IconName::RefreshCw,
                "Güncellemeler",
                detail,
                Button::new("check-updates")
                    .outline()
                    .small()
                    .label("Denetle")
                    .disabled(busy)
                    .on_click(move |_, _, _| checking.check())
                    .into_any_element(),
                cx,
            ),
            Self::row(
                IconName::Download,
                "Otomatik güncelle",
                "Yeni sürüm arka planda iner, uygulama kapanınca kurulur.",
                Switch::new("automatic-updates")
                    .accessibility_label("Otomatik güncelle")
                    .checked(updater.automatic())
                    .on_change(cx.listener(move |_, on: &bool, _, cx| {
                        switching.set_automatic(*on);
                        cx.notify();
                    }))
                    .into_any_element(),
                cx,
            ),
            news,
        ]
    }

    /// The name of the app and its version.
    fn render_about(&self, cx: &Context<Self>) -> impl IntoElement {
        const HEIGHT: Pixels = px(20.);
        let version = env!("CARGO_PKG_VERSION");
        let version = match self.updater {
            Some(_) => format!("Sürüm {version}"),
            None => format!("Sürüm {version} · Bu kopya kendini güncelleyemez"),
        };
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap_1()
            .pt_4()
            .child(
                svg()
                    .path(WORDMARK)
                    .h(HEIGHT)
                    .w(HEIGHT * WORDMARK_RATIO)
                    .text_color(cx.theme().foreground),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(version),
            )
    }
}

impl Render for SettingsView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let writing = self.writing_rows(cx);
        let backup = self.backup_rows(cx);
        let updates = self.update_rows(cx);
        div()
            .flex()
            .flex_col()
            .gap_6()
            .text_sm()
            .children(Self::group("Yazarken", writing, cx))
            .children(Self::group("Yedek", backup, cx))
            .children(Self::group("Uygulama", updates, cx))
            .child(self.render_about(cx))
    }
}
