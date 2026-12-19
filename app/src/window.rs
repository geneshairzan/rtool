//! Root window: header bar, tool sidebar with Settings footer, and a stack
//! of tool views. Closing hides to the top-bar indicator; only Quit from
//! the indicator (or an update restart) really exits.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::mpsc;
use std::time::Duration;

use gtk4::prelude::*;
use libadwaita::prelude::*;

use crate::config::{self, AppConfig};
use crate::tray::TrayAction;
use crate::{settings, tools, updater};

pub struct MainWindow {
    window: libadwaita::ApplicationWindow,
}

impl MainWindow {
    pub fn new(
        app: &libadwaita::Application,
        config: Rc<RefCell<AppConfig>>,
        tray_rx: mpsc::Receiver<TrayAction>,
    ) -> Self {
        let window = libadwaita::ApplicationWindow::new(app);
        window.set_title(Some("rtool"));
        window.set_default_size(760, 560);

        let root = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        let header = libadwaita::HeaderBar::new();
        root.append(&header);

        let body = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
        body.set_vexpand(true);

        // ---------------- Sidebar ----------------
        let sidebar_col = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        sidebar_col.add_css_class("tool-sidebar");
        sidebar_col.set_size_request(180, -1);
        sidebar_col.set_vexpand(true);

        let sidebar = gtk4::ListBox::new();
        sidebar.add_css_class("tool-list");

        let stack = gtk4::Stack::new();
        stack.set_transition_type(gtk4::StackTransitionType::Crossfade);
        stack.set_hexpand(true);
        stack.set_vexpand(true);

        let tools = tools::all(&window, config.clone());
        let names: Rc<Vec<&'static str>> = Rc::new(tools.iter().map(|t| t.name()).collect());
        let mut first_row = None;
        let mut shortcuts: Vec<(&'static str, Rc<dyn Fn()>)> = Vec::new();

        for (i, tool) in tools.iter().enumerate() {
            let row = gtk4::ListBoxRow::new();
            row.add_css_class("tool-row");
            let item = gtk4::Box::new(gtk4::Orientation::Horizontal, 10);
            item.set_margin_start(10);
            item.set_margin_end(10);
            item.set_margin_top(8);
            item.set_margin_bottom(8);
            let icon = gtk4::Image::from_icon_name(tool.icon());
            icon.add_css_class("tool-icon");
            item.append(&icon);
            let label = gtk4::Label::new(Some(tool.name()));
            label.add_css_class("tool-title");
            item.append(&label);
            row.set_child(Some(&item));
            sidebar.append(&row);
            stack.add_titled(&tool.view(), Some(tool.name()), tool.name());
            if i == 0 {
                first_row = Some(row);
            }
            if let Some(shortcut) = tool.shortcut() {
                shortcuts.push(shortcut);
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

        let sidebar_scroll = gtk4::ScrolledWindow::new();
        sidebar_scroll.set_policy(gtk4::PolicyType::Never, gtk4::PolicyType::Automatic);
        sidebar_scroll.set_vexpand(true);
        sidebar_scroll.set_child(Some(&sidebar));
        sidebar_col.append(&sidebar_scroll);

        // Shared quit flag: tray Quit / update restart set this so the
        // window really closes instead of hiding to the indicator.
        let confirmed_quit = Rc::new(Cell::new(false));

        // Relaunch after an update: wait for this process to exit, then exec
        // the (now-replaced) binary. GApplication is single-instance, so a
        // launch before exit would only re-activate us.
        let on_restart: Rc<dyn Fn()> = {
            let window = window.clone();
            let confirmed_quit = confirmed_quit.clone();
            Rc::new(move || {
                let exe = updater::relaunch_path(std::env::current_exe().ok());
                let pid = std::process::id().to_string();
                let spawned = std::process::Command::new("setsid")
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
                if let Err(e) = spawned {
                    eprintln!("rtool: restart helper failed to start: {e}");
                    return;
                }
                confirmed_quit.set(true);
                window.close();
            })
        };

        // Expose tool shortcuts as GApplication actions so CLI / desktop
        // keybindings (`rtool --screenshot`) can trigger them in this instance.
        for (id, action) in &shortcuts {
            let action_name = id.replace('_', "-");
            let simple = gtk4::gio::SimpleAction::new(&action_name, None);
            let action = action.clone();
            simple.connect_activate(move |_, _| action());
            app.add_action(&simple);
        }

        // Bottom-most Settings footer (rmux style).
        let footer = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        footer.add_css_class("sidebar-footer");
        let btn_settings = gtk4::Button::new();
        btn_settings.add_css_class("flat");
        btn_settings.add_css_class("sidebar-settings-btn");
        btn_settings.set_tooltip_text(Some("Settings & Preferences"));
        let s_box = gtk4::Box::new(gtk4::Orientation::Horizontal, 10);
        s_box.add_css_class("sidebar-settings-row");
        let s_icon = gtk4::Image::from_icon_name("emblem-system-symbolic");
        s_icon.add_css_class("sidebar-settings-icon");
        s_icon.set_valign(gtk4::Align::Center);
        s_box.append(&s_icon);
        let s_label = gtk4::Label::new(Some("Settings"));
        s_label.add_css_class("sidebar-settings-label");
        s_label.set_halign(gtk4::Align::Start);
        s_label.set_hexpand(true);
        s_box.append(&s_label);
        btn_settings.set_child(Some(&s_box));
        {
            let window = window.clone();
            let config = config.clone();
            let on_restart = on_restart.clone();
            btn_settings.connect_clicked(move |_| {
                settings::show_settings(&window, config.clone(), on_restart.clone());
            });
        }
        footer.append(&btn_settings);
        sidebar_col.append(&footer);

        body.append(&sidebar_col);
        body.append(&stack);
        root.append(&body);
        window.set_content(Some(&root));

        // In-app shortcut engine (capture phase, like rmux): the configured
        // shortcuts trigger each tool's action from the focused tool.
        if !shortcuts.is_empty() {
            let config = config.clone();
            let controller = gtk4::EventControllerKey::new();
            controller.set_propagation_phase(gtk4::PropagationPhase::Capture);
            controller.connect_key_pressed(move |_, keyval, _, state| {
                let action = {
                    let cfg = config.borrow();
                    shortcuts
                        .iter()
                        .find_map(|(id, action)| {
                            let shortcut = match *id {
                                "pick_color" => cfg.shortcuts.pick_color.as_str(),
                                "screenshot" => cfg.shortcuts.screenshot.as_str(),
                                _ => return None,
                            };
                            config::matches_shortcut(shortcut, keyval, state).then(|| action.clone())
                        })
                };
                if let Some(action) = action {
                    action();
                    glib::Propagation::Stop
                } else {
                    glib::Propagation::Proceed
                }
            });
            window.add_controller(controller);
        }

        // Close (X) hides to the top-bar indicator; only the Quit menu or an
        // update restart (confirmed_quit) really closes the app.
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
            let tray_rx = Rc::new(RefCell::new(tray_rx));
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

        Self { window }
    }

    pub fn present(&self) {
        self.window.present();
    }
}
