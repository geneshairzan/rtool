//! rtool — a native Linux toolbox. First tool: the color picker.

mod color;
mod config;
mod portal;
mod settings;
mod style;
mod tools;
mod tray;
mod updater;
mod window;

use std::cell::RefCell;
use std::rc::Rc;

use gtk4::prelude::*;

fn main() {
    let app = libadwaita::Application::builder()
        .application_id("org.rtool.App")
        .build();

    app.connect_startup(|_| {
        libadwaita::init().unwrap();

        let provider = gtk4::CssProvider::new();
        provider.load_from_string(style::CUSTOM_CSS);
        if let Some(display) = gtk4::gdk::Display::default() {
            // Dev runs: resolve bundled action icons (installed builds use
            // /usr/share/icons/hicolor from the .deb / make install-user).
            gtk4::IconTheme::for_display(&display)
                .add_search_path(concat!(env!("CARGO_MANIFEST_DIR"), "/../data/icons"));
            gtk4::style_context_add_provider_for_display(
                &display,
                &provider,
                gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
            );
        }
    });

    app.connect_activate(|app| {
        // Single-instance: a second launch focuses the existing window
        // instead of opening a duplicate.
        if let Some(existing) = app.windows().first() {
            existing.set_visible(true);
            existing.present();
            return;
        }

        // Keep the chrome dark so the custom CSS never flashes light.
        libadwaita::StyleManager::default().set_color_scheme(libadwaita::ColorScheme::PreferDark);

        let config = Rc::new(RefCell::new(config::AppConfig::load()));

        // Top-bar indicator owns Show / Quit. Tray callbacks cross into GTK
        // over a std channel drained by a poller in MainWindow. If no
        // StatusNotifier host exists, the app still runs without it.
        let (tray_tx, tray_rx) = std::sync::mpsc::channel();
        if let Err(e) = crate::tray::RtoolTray::spawn(tray_tx) {
            eprintln!("rtool: top-bar indicator unavailable: {e}");
        }

        let win = window::MainWindow::new(app, config, tray_rx);
        win.present();
    });

    app.run();
}
