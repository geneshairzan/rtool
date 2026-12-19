//! rtool — a native Linux toolbox. First tool: the color picker.

mod color;
mod portal;
mod tools;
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
            existing.present();
            return;
        }

        let win = window::MainWindow::new(app);
        win.present();
    });

    app.run();
}
