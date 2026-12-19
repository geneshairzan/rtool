//! rtool — a native Linux toolbox. First tool: the color picker.

mod color;
mod portal;
mod tools;
mod tray;
mod updater;
mod window;

use gtk4::prelude::*;

fn main() {
    let app = libadwaita::Application::builder()
        .application_id("org.rtool.App")
        .build();

    app.connect_startup(|_| {
        libadwaita::init().unwrap();
    });

    app.connect_activate(|app| {
        // Single-instance: a second launch focuses the existing window
        // instead of opening a duplicate.
        if let Some(existing) = app.windows().first() {
            existing.set_visible(true);
            existing.present();
            return;
        }

        // Top-bar indicator owns Show / Quit. Tray callbacks cross into GTK
        // over a std channel drained by a poller in MainWindow. If no
        // StatusNotifier host exists, the app still runs without it.
        let (tray_tx, tray_rx) = std::sync::mpsc::channel();
        if let Err(e) = crate::tray::RtoolTray::spawn(tray_tx) {
            eprintln!("rtool: top-bar indicator unavailable: {e}");
        }

        let win = window::MainWindow::new(app, tray_rx);
        win.present();
    });

    app.run();
}
