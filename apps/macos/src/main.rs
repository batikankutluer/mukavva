mod app;
mod citation;
mod docx;
mod editor;
mod flight;
mod home;
mod icons;
#[cfg(target_os = "macos")]
mod link_card;
mod look;
mod news;
mod page;
#[cfg(target_os = "macos")]
mod pdf;
mod quit_guard;
mod settings;
mod settings_view;
mod slide;
mod spelling;
mod updater;

use std::path::PathBuf;
use std::rc::Rc;

use anyhow::{Context as _, Result};
use gpui::{
    Action, App, AppContext as _, Bounds, KeyBinding, KeyBindingContextPredicate, Menu, MenuItem,
    Pixels, TitlebarOptions, WindowBounds, WindowOptions, point, px, size,
};
use gpui_component::Root;
use hurriyet::engine::JsEngine;
use hurriyet::library::DocumentLibrary;
use hurriyet::sqlite::SqliteStore;

use crate::app::*;
use crate::icons::Icons;
use crate::settings::Settings;
use crate::updater::Updater;

fn data_dir() -> Result<PathBuf> {
    if let Some(dir) = std::env::var_os("HURRIYET_DATA_DIR") {
        return Ok(dir.into());
    }
    let home = PathBuf::from(std::env::var_os("HOME").context("HOME is not set")?);
    Ok(home.join(if cfg!(target_os = "macos") {
        "Library/Application Support/Hurriyet Arastirmalari"
    } else {
        ".local/share/hurriyet-arastirmalari"
    }))
}

/// The only place that picks the storage backend and the text engine.
fn services(updater: Option<Rc<dyn Updater>>) -> Result<Services> {
    let dir = data_dir()?;
    std::fs::create_dir_all(&dir)?;
    Ok(Services {
        library: DocumentLibrary::new(SqliteStore::open(&dir.join("library.db"))?),
        engine: Box::new(JsEngine::new()?),
        settings: Settings::load(dir.join("settings.json")),
        image_cache: dir.join("image-cache"),
        spelling: spelling::system(),
        updater,
    })
}

/// The place of the window when it was used last, if a screen still shows it.
fn last_bounds(cx: &App) -> Option<Bounds<Pixels>> {
    let settings = Settings::load(data_dir().ok()?.join("settings.json"));
    let [x, y, width, height] = settings.window?.map(px);
    let bounds = Bounds::new(point(x, y), size(width, height));
    cx.displays()
        .iter()
        .any(|display| display.bounds().intersects(&bounds))
        .then_some(bounds)
}

fn bind_keys(cx: &mut App) {
    let bindings: [(&str, Box<dyn Action>, Option<&str>); 20] = [
        ("secondary-n", Box::new(NewDocument), None),
        ("secondary-o", Box::new(OpenFile), None),
        ("secondary-s", Box::new(Save), None),
        ("secondary-enter", Box::new(Save), None),
        // The editor would otherwise use this key for checkboxes.
        ("secondary-enter", Box::new(Save), Some("MarkdownEditor")),
        ("secondary-shift-a", Box::new(InsertCitation), None),
        ("secondary-shift-e", Box::new(ExportMarkdown), None),
        ("secondary-shift-h", Box::new(ToggleHistory), None),
        ("secondary-0", Box::new(GoHome), None),
        ("ctrl-cmd-s", Box::new(ToggleSidebar), None),
        // Only for the shortcuts in the menu: the focused field has its own.
        ("secondary-x", Box::new(CutText), None),
        ("secondary-c", Box::new(CopyText), None),
        ("secondary-v", Box::new(PasteText), None),
        ("secondary-shift-v", Box::new(PastePlainText), None),
        ("secondary-a", Box::new(SelectAllText), None),
        ("secondary-,", Box::new(OpenSettings), None),
        ("secondary-w", Box::new(CloseTab), None),
        ("ctrl-tab", Box::new(NextTab), None),
        ("ctrl-shift-tab", Box::new(PreviousTab), None),
        ("secondary-q", Box::new(Quit), None),
    ];
    let bindings = bindings.map(|(keys, action, context)| {
        let context = context.map(|context| {
            KeyBindingContextPredicate::parse(context)
                .expect("valid key context")
                .into()
        });
        KeyBinding::load(keys, action, context, false, None, cx).expect("valid key binding")
    });
    cx.bind_keys(bindings);
}

fn set_menus(can_update: bool, cx: &App) {
    let mut app_menu = vec![MenuItem::action("Ayarlar…", OpenSettings)];
    if can_update {
        app_menu.push(MenuItem::action("Güncellemeleri denetle…", CheckForUpdates));
    }
    app_menu.push(MenuItem::separator());
    app_menu.push(MenuItem::action("Çık", Quit));
    cx.set_menus([
        Menu::new("Mukavva").items(app_menu),
        Menu::new("Dosya").items([
            MenuItem::action("Yeni yazı", NewDocument),
            MenuItem::action("Dosya aç…", OpenFile),
            MenuItem::separator(),
            MenuItem::action("Kaydet", Save),
            MenuItem::separator(),
            MenuItem::action("PDF olarak kaydet…", ExportPdf),
            MenuItem::action("Word olarak kaydet…", ExportWord),
            MenuItem::action(".md olarak kaydet…", ExportMarkdown),
            MenuItem::action("Tüm yazıları yedekle…", ExportBackup),
            MenuItem::action("Yedek aç…", ImportBackup),
            MenuItem::separator(),
            MenuItem::action("Yazıyı sil", TrashDocument),
            MenuItem::separator(),
            MenuItem::action("Sekmeyi kapat", CloseTab),
        ]),
        Menu::new("Düzenle").items([
            MenuItem::action("Geri al", UndoEdit),
            MenuItem::action("Yinele", RedoEdit),
            MenuItem::separator(),
            MenuItem::action("Kes", CutText),
            MenuItem::action("Kopyala", CopyText),
            MenuItem::action("Yapıştır", PasteText),
            MenuItem::action("Biçimsiz yapıştır", PastePlainText),
            MenuItem::action("Tümünü seç", SelectAllText),
            MenuItem::separator(),
            MenuItem::action("Bul ve değiştir", FindText),
            MenuItem::separator(),
            MenuItem::action("Atıf ekle…", InsertCitation),
        ]),
        Menu::new("Görünüm").items([
            MenuItem::action("Ana sayfa", GoHome),
            MenuItem::separator(),
            MenuItem::action("Yazı listesi", ToggleSidebar),
            MenuItem::action("Değişiklik geçmişi", ToggleHistory),
        ]),
    ]);
}

fn main() {
    env_logger::init();
    gpui_platform::application()
        .with_assets(Icons)
        .run(|cx: &mut App| {
            gpui_component::init(cx);
            gpui_markdown_editor::init(cx);
            bind_keys(cx);
            let updater = updater::start();
            set_menus(updater.is_some(), cx);
            if let Some(updater) = updater.clone() {
                cx.on_action(move |_: &CheckForUpdates, _| updater.check());
            }
            // The settings dialog keeps the shortcut from reaching the writer.
            cx.on_action(|_: &Quit, cx| cx.quit());
            // Closing the last window must not leave an app without a window.
            cx.on_window_closed(|cx, _| cx.quit()).detach();

            let bounds = last_bounds(cx)
                .unwrap_or_else(|| Bounds::centered(None, size(px(1120.), px(780.)), cx));
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(640.), px(420.))),
                titlebar: Some(TitlebarOptions {
                    title: Some("Mukavva".into()),
                    appears_transparent: true,
                    traffic_light_position: Some(point(px(14.), px(13.))),
                }),
                // The top row of the window moves it.
                app_owns_titlebar_drag: true,
                // The default halves the frame rate in Low Power Mode, which
                // looks broken. Nothing is drawn while nothing changes.
                low_power_frame_interval: None,
                ..Default::default()
            };
            let opened = cx.open_window(options, |window, cx| {
                let view: gpui::AnyView = match services(updater)
                    .and_then(|services| Writer::load(services, window, cx))
                {
                    Ok(writer) => writer.into(),
                    Err(error) => cx.new(|_| StartupError(format!("{error:#}"))).into(),
                };
                cx.new(|cx| Root::new(view, window, cx))
            });
            if let Err(error) = opened {
                eprintln!("could not open the window: {error:#}");
                cx.quit();
            }
            cx.activate(true);
        });
}
