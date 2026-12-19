//! Root window: header bar (the only close affordance), a tool sidebar,
//! and a stack of tool views. The header bar also hosts the update check.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::mpsc;
use std::time::Duration;

use gtk4::prelude::*;
use libadwaita::prelude::*;

use crate::tray::TrayAction;
use crate::{tools, updater};

pub struct MainWindow {
    window: libadwaita::ApplicationWindow,
}

/// Cross-thread update messages, drained on the GTK loop.
enum UpdateMsg {
    Checked(updater::UpdateOutcome),
    Installed(Result<(), String>),
}

fn install_update(url: &str, version: &str) -> Result<(), String> {
    let deb = updater::download_deb(url, version)?;
    updater::install_deb(&deb)
}

/// A small modal window with a message and a row of buttons. Each button's
/// action runs (then the dialog closes).
fn show_modal(
    parent: &libadwaita::ApplicationWindow,
    title: &str,
    body: &str,
    buttons: Vec<(&'static str, &'static str, Rc<dyn Fn(&gtk4::Window)>)>,
) -> gtk4::Window {
    let dialog = gtk4::Window::new();
    dialog.set_title(Some(title));
    dialog.set_transient_for(Some(parent));
    dialog.set_modal(true);
    dialog.set_default_size(400, -1);
    dialog.set_resizable(false);

    let vbox = gtk4::Box::new(gtk4::Orientation::Vertical, 16);
    vbox.set_margin_top(20);
    vbox.set_margin_bottom(20);
    vbox.set_margin_start(20);
    vbox.set_margin_end(20);

    let label = gtk4::Label::new(Some(body));
    label.set_wrap(true);
    label.set_xalign(0.0);
    vbox.append(&label);

    let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
    row.set_halign(gtk4::Align::End);
    for (text, css, action) in buttons {
        let button = gtk4::Button::with_label(text);
        if !css.is_empty() {
            button.add_css_class(css);
        }
        {
            let dialog = dialog.clone();
            button.connect_clicked(move |_| {
                action(&dialog);
                dialog.close();
            });
        }
        row.append(&button);
    }
    vbox.append(&row);

    dialog.set_child(Some(&vbox));
    dialog
}

impl MainWindow {
    pub fn new(app: &libadwaita::Application, tray_rx: mpsc::Receiver<TrayAction>) -> Self {
        let window = libadwaita::ApplicationWindow::new(app);
        window.set_title(Some("rtool"));
        window.set_default_size(760, 560);

        let root = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        let header = libadwaita::HeaderBar::new();
        root.append(&header);

        // Update affordance (header bar, right side).
        let btn_update = gtk4::Button::from_icon_name("software-update-available-symbolic");
        btn_update.set_tooltip_text(Some("Check for Updates"));
        header.pack_end(&btn_update);

        let body = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);

        // Sidebar lists tools; selecting one switches the stack.
        let sidebar = gtk4::ListBox::new();
        sidebar.add_css_class("navigation-sidebar");
        sidebar.set_width_request(160);

        let stack = gtk4::Stack::new();
        stack.set_transition_type(gtk4::StackTransitionType::Crossfade);
        stack.set_hexpand(true);
        stack.set_vexpand(true);

        let tools = tools::all(&window);
        let names: Rc<Vec<&'static str>> = Rc::new(tools.iter().map(|t| t.name()).collect());

        let mut first_row = None;
        for (i, tool) in tools.iter().enumerate() {
            let row = gtk4::ListBoxRow::new();
            let item = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
            item.append(&gtk4::Image::from_icon_name(tool.icon()));
            item.append(&gtk4::Label::new(Some(tool.name())));
            row.set_child(Some(&item));
            sidebar.append(&row);
            stack.add_titled(&tool.view(), Some(tool.name()), tool.name());
            if i == 0 {
                first_row = Some(row);
            }
        }

        {
            let names = names.clone();
            let stack = stack.clone();
            sidebar.connect_row_selected(move |_, row| {
                if let Some(row) = row {
                    let name = names.get(row.index() as usize).copied().unwrap_or("");
                    stack.set_visible_child_name(name);
                }
            });
        }

        if let Some(row) = first_row {
            sidebar.select_row(Some(&row));
        }

        body.append(&sidebar);
        body.append(&stack);
        root.append(&body);
        window.set_content(Some(&root));

        // Rule: closing the window hides to the top-bar indicator (keeps
        // running). The app only quits via the indicator "Quit" menu or an
        // update-install relaunch, both of which set `confirmed_quit`.
        let confirmed_quit = Rc::new(Cell::new(false));
        {
            let win_ref = window.clone();
            let quit_flag = confirmed_quit.clone();
            window.connect_close_request(move |_| {
                if quit_flag.get() {
                    return glib::Propagation::Proceed;
                }
                win_ref.set_visible(false);
                glib::Propagation::Stop
            });
        }

        // Drain top-bar indicator actions on the GTK loop.
        {
            let tray_rx = Rc::new(std::cell::RefCell::new(tray_rx));
            let win_tray = window.clone();
            let quit_tray = confirmed_quit.clone();
            glib::timeout_add_local(Duration::from_millis(50), move || {
                let rx = tray_rx.borrow();
                while let Ok(action) = rx.try_recv() {
                    match action {
                        TrayAction::ShowWindow => {
                            win_tray.set_visible(true);
                            win_tray.present();
                        }
                        TrayAction::Quit => {
                            quit_tray.set(true);
                            win_tray.close();
                        }
                    }
                }
                glib::ControlFlow::Continue
            });
        }

        wire_updates(&window, &btn_update, confirmed_quit.clone());

        Self { window }
    }

    pub fn present(&self) {
        self.window.present();
    }
}

/// Check-for-updates flow: network + install run on worker threads, results
/// drain on the GTK loop. A successful install relaunches the app and quits.
fn wire_updates(
    window: &libadwaita::ApplicationWindow,
    btn_update: &gtk4::Button,
    confirmed_quit: Rc<Cell<bool>>,
) {
    let (tx, rx) = mpsc::channel::<UpdateMsg>();

    // Relaunch after install: wait for this process to exit, then exec the
    // (now-replaced) binary. GApplication is single-instance, so a plain
    // launch before exit would only re-activate us.
    let relaunch: Rc<dyn Fn()> = {
        let window = window.clone();
        Rc::new(move || {
            let exe = updater::relaunch_path(std::env::current_exe().ok());
            let pid = std::process::id().to_string();
            let _ = std::process::Command::new("setsid")
                .args([
                    "-f",
                    "sh",
                    "-c",
                    "while kill -0 \"$0\" 2>/dev/null; do sleep 0.2; done; exec \"$1\"",
                    &pid,
                    &exe,
                ])
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn();
            confirmed_quit.set(true);
            window.close();
        })
    };

    {
        let tx = tx.clone();
        let btn = btn_update.clone();
        btn_update.connect_clicked(move |_| {
            btn.set_sensitive(false);
            let tx = tx.clone();
            std::thread::spawn(move || {
                let _ = tx.send(UpdateMsg::Checked(updater::check_for_updates()));
            });
        });
    }

    let window = window.clone();
    let btn = btn_update.clone();
    let relaunch = relaunch.clone();
    glib::timeout_add_local(Duration::from_millis(50), move || {
        while let Ok(msg) = rx.try_recv() {
            match msg {
                UpdateMsg::Checked(outcome) => {
                    btn.set_sensitive(true);
                    match outcome {
                        updater::UpdateOutcome::UpToDate(v) => {
                            let d = show_modal(
                                &window,
                                "Up to date",
                                &format!("You are on the latest version ({v})."),
                                vec![("Close", "suggested-action", Rc::new(|_| {}))],
                            );
                            d.present();
                        }
                        updater::UpdateOutcome::Failed(reason) => {
                            let d = show_modal(
                                &window,
                                "Update check failed",
                                &reason,
                                vec![("Close", "suggested-action", Rc::new(|_| {}))],
                            );
                            d.present();
                        }
                        updater::UpdateOutcome::Available(info) => {
                            let version = info.version.clone();
                            let url = info.deb_asset_url.clone();
                            let body = match &url {
                                Some(_) => format!("Version {version} is available."),
                                None => format!(
                                    "Version {version} is available, but no installer was found.\n{}",
                                    info.page_url
                                ),
                            };
                            let mut buttons: Vec<(&'static str, &'static str, Rc<dyn Fn(&gtk4::Window)>)> =
                                vec![("Cancel", "", Rc::new(|_| {}))];
                            if let Some(url) = url {
                                let tx = tx.clone();
                                let btn = btn.clone();
                                buttons.push((
                                    "Install",
                                    "suggested-action",
                                    Rc::new(move |_| {
                                        btn.set_sensitive(false);
                                        let tx = tx.clone();
                                        let url = url.clone();
                                        let version = version.clone();
                                        std::thread::spawn(move || {
                                            let result = install_update(&url, &version);
                                            let _ = tx.send(UpdateMsg::Installed(result));
                                        });
                                    }),
                                ));
                            }
                            let d = show_modal(&window, "Update available", &body, buttons);
                            d.present();
                        }
                    }
                }
                UpdateMsg::Installed(result) => {
                    btn.set_sensitive(true);
                    match result {
                        Ok(()) => relaunch(),
                        Err(e) => {
                            let d = show_modal(
                                &window,
                                "Update failed",
                                &e,
                                vec![("Close", "suggested-action", Rc::new(|_| {}))],
                            );
                            d.present();
                        }
                    }
                }
            }
        }
        glib::ControlFlow::Continue
    });
}
