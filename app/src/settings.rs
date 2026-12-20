//! Two-column settings modal, modelled on rmux: Shortcuts and About
//! (with version check / update install).

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::mpsc::TryRecvError;
use std::time::Duration;

use gtk4::prelude::*;

use crate::config::{AppConfig, ShortcutsConfig};
use crate::updater;

pub fn show_settings(
    parent: &libadwaita::ApplicationWindow,
    config: Rc<RefCell<AppConfig>>,
    on_restart: Rc<dyn Fn()>,
) -> gtk4::Window {
    let dialog = gtk4::Window::new();
    dialog.set_title(Some("Settings"));
    dialog.set_transient_for(Some(parent));
    dialog.set_modal(true);
    dialog.set_default_size(720, 520);
    dialog.add_css_class("antigravity-modal");

    let main_box = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
    let left_col = gtk4::Box::new(gtk4::Orientation::Vertical, 6);
    left_col.add_css_class("antigravity-settings-sidebar");
    left_col.set_size_request(180, -1);

    let stack = gtk4::Stack::new();
    stack.set_transition_type(gtk4::StackTransitionType::Crossfade);
    stack.set_hexpand(true);
    stack.set_vexpand(true);

    let nav_items = [
        ("shortcuts", "Shortcuts"),
        ("editor", "Editor"),
        ("about", "About rtool"),
    ];
    let nav_buttons: Rc<RefCell<Vec<(String, gtk4::Button)>>> = Rc::new(RefCell::new(Vec::new()));

    for (i, (page_id, label)) in nav_items.iter().enumerate() {
        let btn = gtk4::Button::new();
        let lbl = gtk4::Label::new(Some(label));
        lbl.set_halign(gtk4::Align::Start);
        lbl.set_hexpand(true);
        btn.set_child(Some(&lbl));
        btn.add_css_class("flat");
        btn.add_css_class("antigravity-nav-btn");
        btn.set_halign(gtk4::Align::Fill);
        if i == 0 {
            btn.add_css_class("active-nav");
        }
        let p_id = page_id.to_string();
        let stack_c = stack.clone();
        let btns_c = nav_buttons.clone();
        btn.connect_clicked(move |_| {
            stack_c.set_visible_child_name(&p_id);
            for (id, b) in btns_c.borrow().iter() {
                if id == &p_id {
                    b.add_css_class("active-nav");
                } else {
                    b.remove_css_class("active-nav");
                }
            }
        });
        left_col.append(&btn);
        nav_buttons.borrow_mut().push((page_id.to_string(), btn));
    }

    main_box.append(&left_col);
    let divider = gtk4::Separator::new(gtk4::Orientation::Vertical);
    divider.add_css_class("antigravity-divider");
    main_box.append(&divider);

    // ---------------- Shortcuts page ----------------
    let page_shortcuts = gtk4::Box::new(gtk4::Orientation::Vertical, 16);
    page_shortcuts.set_margin_start(28);
    page_shortcuts.set_margin_end(28);
    page_shortcuts.set_margin_top(8);
    page_shortcuts.set_margin_bottom(24);

    let sc_title = gtk4::Label::new(Some("Keyboard Shortcuts"));
    sc_title.add_css_class("antigravity-content-title");
    sc_title.set_halign(gtk4::Align::Start);
    page_shortcuts.append(&sc_title);

    let sc_desc = gtk4::Label::new(Some(
        "Customize your workflow keybindings. Click Edit and press the desired combination. \
         Shortcuts work while rtool is open.",
    ));
    sc_desc.add_css_class("antigravity-content-desc");
    sc_desc.set_halign(gtk4::Align::Start);
    sc_desc.set_wrap(true);
    page_shortcuts.append(&sc_desc);

    let sc_card = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
    sc_card.add_css_class("antigravity-card");

    let editing: Rc<Cell<Option<&'static str>>> = Rc::new(Cell::new(None));
    let rows: Rc<RefCell<Vec<(&'static str, gtk4::Label, gtk4::Button)>>> =
        Rc::new(RefCell::new(Vec::new()));

    for (i, (id, title, desc_text)) in [
        ("pick_color", "Color Picker", "Pick a color from anywhere on screen"),
        ("screenshot", "Screenshot", "Capture a region of the screen for annotation"),
    ]
    .into_iter()
    .enumerate()
    {
        if i > 0 {
            let sep = gtk4::Separator::new(gtk4::Orientation::Horizontal);
            sep.add_css_class("antigravity-card-sep");
            sc_card.append(&sep);
        }
        let row_box = gtk4::Box::new(gtk4::Orientation::Horizontal, 12);
        row_box.add_css_class("antigravity-card-row");
        row_box.set_margin_start(16);
        row_box.set_margin_end(16);
        row_box.set_margin_top(12);
        row_box.set_margin_bottom(12);

        let text_vbox = gtk4::Box::new(gtk4::Orientation::Vertical, 2);
        text_vbox.set_hexpand(true);
        let t_lbl = gtk4::Label::new(Some(title));
        t_lbl.add_css_class("antigravity-row-title");
        t_lbl.set_halign(gtk4::Align::Start);
        text_vbox.append(&t_lbl);
        let d_lbl = gtk4::Label::new(Some(desc_text));
        d_lbl.add_css_class("antigravity-row-desc");
        d_lbl.set_halign(gtk4::Align::Start);
        text_vbox.append(&d_lbl);
        row_box.append(&text_vbox);

        let current = {
            let cfg = config.borrow();
            match id {
                "pick_color" => cfg.shortcuts.pick_color.clone(),
                _ => cfg.shortcuts.screenshot.clone(),
            }
        };
        let badge = gtk4::Label::new(Some(&current));
        badge.add_css_class("antigravity-key-badge");
        row_box.append(&badge);

        let btn_edit = gtk4::Button::with_label("Edit");
        btn_edit.add_css_class("flat");
        btn_edit.add_css_class("antigravity-edit-btn");
        row_box.append(&btn_edit);
        sc_card.append(&row_box);

        {
            let editing = editing.clone();
            let rows = rows.clone();
            let config = config.clone();
            let badge_c = badge.clone();
            btn_edit.connect_clicked(move |b| {
                if editing.get() == Some(id) {
                    editing.set(None);
                    b.set_label("Edit");
                    b.remove_css_class("active-edit");
                    refresh_shortcut_rows(&rows, &config);
                } else {
                    editing.set(Some(id));
                    for (_, _, row_btn) in rows.borrow().iter() {
                        row_btn.set_label("Edit");
                        row_btn.remove_css_class("active-edit");
                    }
                    refresh_shortcut_rows(&rows, &config);
                    b.set_label("Press keys…");
                    b.add_css_class("active-edit");
                    badge_c.set_text("…");
                }
            });
        }
        rows.borrow_mut().push((id, badge.clone(), btn_edit));
    }
    page_shortcuts.append(&sc_card);

    let sc_status = gtk4::Label::new(Some("Defaults: Ctrl+Shift+Alt+C (Color Picker), Ctrl+Shift+P (Screenshot)"));
    sc_status.add_css_class("antigravity-row-desc");
    sc_status.set_halign(gtk4::Align::Start);
    sc_status.set_wrap(true);
    page_shortcuts.append(&sc_status);

    let sc_footer = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
    sc_footer.set_halign(gtk4::Align::End);
    let btn_reset = gtk4::Button::with_label("Reset to Defaults");
    btn_reset.add_css_class("flat");
    btn_reset.add_css_class("antigravity-reset-btn");
    sc_footer.append(&btn_reset);
    page_shortcuts.append(&sc_footer);

    stack.add_named(&page_shortcuts, Some("shortcuts"));

    // Shortcut capture: Escape cancels, modifier-only keys are ignored.
    let key_controller = gtk4::EventControllerKey::new();
    key_controller.set_propagation_phase(gtk4::PropagationPhase::Capture);
    {
        let editing = editing.clone();
        let config = config.clone();
        let rows = rows.clone();
        let sc_status = sc_status.clone();
        key_controller.connect_key_pressed(move |_, keyval, _, state| {
            let Some(target) = editing.get() else {
                return glib::Propagation::Proceed;
            };
            let key = keyval.to_lower();
            if matches!(
                key,
                gtk4::gdk::Key::Control_L
                    | gtk4::gdk::Key::Control_R
                    | gtk4::gdk::Key::Shift_L
                    | gtk4::gdk::Key::Shift_R
                    | gtk4::gdk::Key::Alt_L
                    | gtk4::gdk::Key::Alt_R
                    | gtk4::gdk::Key::Super_L
                    | gtk4::gdk::Key::Super_R
            ) {
                return glib::Propagation::Proceed;
            }
            if key == gtk4::gdk::Key::Escape {
                editing.set(None);
                refresh_shortcut_rows(&rows, &config);
                return glib::Propagation::Stop;
            }

            let key_name = match key {
                gtk4::gdk::Key::plus | gtk4::gdk::Key::equal => "Plus".to_string(),
                gtk4::gdk::Key::minus => "Minus".to_string(),
                gtk4::gdk::Key::_0 => "0".to_string(),
                gtk4::gdk::Key::Return => "Enter".to_string(),
                gtk4::gdk::Key::space => "Space".to_string(),
                gtk4::gdk::Key::Tab => "Tab".to_string(),
                _ => match keyval.to_unicode() {
                    Some(ch) if !ch.is_control() => ch.to_ascii_uppercase().to_string(),
                    _ => return glib::Propagation::Proceed,
                },
            };

            let mut parts: Vec<&str> = Vec::new();
            if state.contains(gtk4::gdk::ModifierType::CONTROL_MASK) {
                parts.push("Ctrl");
            }
            if state.contains(gtk4::gdk::ModifierType::SHIFT_MASK) {
                parts.push("Shift");
            }
            if state.contains(gtk4::gdk::ModifierType::ALT_MASK) {
                parts.push("Alt");
            }
            if state.contains(gtk4::gdk::ModifierType::SUPER_MASK) {
                parts.push("Super");
            }
            parts.push(&key_name);
            let shortcut = parts.join("+");

            {
                let mut cfg = config.borrow_mut();
                match target {
                    "pick_color" => cfg.shortcuts.pick_color = shortcut.clone(),
                    "screenshot" => cfg.shortcuts.screenshot = shortcut.clone(),
                    _ => {}
                }
                cfg.save();
            }
            refresh_shortcut_rows(&rows, &config);
            sc_status.set_text(&format!(
                "Saved. Press {shortcut} while rtool is open to run {}.",
                match target {
                    "pick_color" => "the Color Picker",
                    _ => "the Screenshot tool",
                }
            ));
            editing.set(None);
            glib::Propagation::Stop
        });
    }
    dialog.add_controller(key_controller);

    {
        let config = config.clone();
        let rows = rows.clone();
        let editing = editing.clone();
        let sc_status = sc_status.clone();
        btn_reset.connect_clicked(move |_| {
            let default = ShortcutsConfig::default();
            {
                let mut cfg = config.borrow_mut();
                cfg.shortcuts = default.clone();
                cfg.save();
            }
            editing.set(None);
            refresh_shortcut_rows(&rows, &config);
            sc_status.set_text("Reset to defaults: Ctrl+Shift+Alt+C (Color Picker), Ctrl+Shift+P (Screenshot)");
        });
    }

    // ---------------- Editor toolbar page ----------------
    let page_editor = gtk4::Box::new(gtk4::Orientation::Vertical, 16);
    page_editor.set_margin_start(28);
    page_editor.set_margin_end(28);
    page_editor.set_margin_top(8);
    page_editor.set_margin_bottom(24);

    let ed_title = gtk4::Label::new(Some("Screenshot Editor Toolbar"));
    ed_title.add_css_class("antigravity-content-title");
    ed_title.set_halign(gtk4::Align::Start);
    page_editor.append(&ed_title);

    let ed_desc = gtk4::Label::new(Some(
        "Choose which tools appear in the screenshot editor's top toolbar. \
         Line, Circle and Invert are disabled by default.",
    ));
    ed_desc.add_css_class("antigravity-content-desc");
    ed_desc.set_halign(gtk4::Align::Start);
    ed_desc.set_wrap(true);
    page_editor.append(&ed_desc);

    let ed_card = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
    ed_card.add_css_class("antigravity-card");

    let editor_items = [
        ("pencil", "Pencil", "Freehand drawing"),
        ("marker", "Marker", "Highlighter marker"),
        ("line", "Line", "Straight line"),
        ("arrow", "Arrow", "Arrow"),
        ("rectangle", "Box", "Rectangle"),
        ("circle", "Circle", "Ellipse"),
        ("text", "Text", "Text label"),
        ("blur", "Blur", "Blur region"),
        ("invert", "Invert", "Invert colors in region"),
        ("crop", "Crop", "Crop image to region"),
    ];
    for (i, (id, title, desc_text)) in editor_items.into_iter().enumerate() {
        if i > 0 {
            let sep = gtk4::Separator::new(gtk4::Orientation::Horizontal);
            sep.add_css_class("antigravity-card-sep");
            ed_card.append(&sep);
        }
        let row_box = gtk4::Box::new(gtk4::Orientation::Horizontal, 12);
        row_box.add_css_class("antigravity-card-row");
        row_box.set_margin_start(16);
        row_box.set_margin_end(16);
        row_box.set_margin_top(10);
        row_box.set_margin_bottom(10);

        let text_vbox = gtk4::Box::new(gtk4::Orientation::Vertical, 2);
        text_vbox.set_hexpand(true);
        let t_lbl = gtk4::Label::new(Some(title));
        t_lbl.add_css_class("antigravity-row-title");
        t_lbl.set_halign(gtk4::Align::Start);
        text_vbox.append(&t_lbl);
        let d_lbl = gtk4::Label::new(Some(desc_text));
        d_lbl.add_css_class("antigravity-row-desc");
        d_lbl.set_halign(gtk4::Align::Start);
        text_vbox.append(&d_lbl);
        row_box.append(&text_vbox);

        let switch = gtk4::Switch::new();
        switch.set_valign(gtk4::Align::Center);
        {
            let cfg = config.borrow();
            let tools = &cfg.editor_tools;
            let active = match id {
                "pencil" => tools.pencil,
                "marker" => tools.marker,
                "line" => tools.line,
                "arrow" => tools.arrow,
                "rectangle" => tools.rectangle,
                "circle" => tools.circle,
                "text" => tools.text,
                "blur" => tools.blur,
                "invert" => tools.invert,
                _ => tools.crop,
            };
            switch.set_active(active);
        }
        row_box.append(&switch);
        ed_card.append(&row_box);

        let config = config.clone();
        let id = id.to_string();
        switch.connect_state_set(move |_, active| {
            {
                let mut cfg = config.borrow_mut();
                let tools = &mut cfg.editor_tools;
                match id.as_str() {
                    "pencil" => tools.pencil = active,
                    "marker" => tools.marker = active,
                    "line" => tools.line = active,
                    "arrow" => tools.arrow = active,
                    "rectangle" => tools.rectangle = active,
                    "circle" => tools.circle = active,
                    "text" => tools.text = active,
                    "blur" => tools.blur = active,
                    "invert" => tools.invert = active,
                    _ => tools.crop = active,
                }
                cfg.save();
            }
            glib::Propagation::Proceed
        });
    }
    page_editor.append(&ed_card);
    stack.add_named(&page_editor, Some("editor"));

    // ---------------- About page ----------------
    let page_about = gtk4::Box::new(gtk4::Orientation::Vertical, 16);
    page_about.set_margin_start(28);
    page_about.set_margin_end(28);
    page_about.set_margin_top(8);
    page_about.set_margin_bottom(24);

    let ab_title = gtk4::Label::new(Some("About rtool"));
    ab_title.add_css_class("antigravity-content-title");
    ab_title.set_halign(gtk4::Align::Start);
    page_about.append(&ab_title);

    let ab_card = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
    ab_card.add_css_class("antigravity-card");
    ab_card.set_margin_top(8);

    let ab_inner = gtk4::Box::new(gtk4::Orientation::Vertical, 8);
    ab_inner.set_margin_start(20);
    ab_inner.set_margin_end(20);
    ab_inner.set_margin_top(16);
    ab_inner.set_margin_bottom(16);

    let app_name_lbl = gtk4::Label::new(Some("rtool — Native Linux toolbox"));
    app_name_lbl.add_css_class("antigravity-row-title");
    app_name_lbl.set_halign(gtk4::Align::Start);
    ab_inner.append(&app_name_lbl);

    let app_version_lbl = gtk4::Label::new(Some(concat!("Version ", env!("CARGO_PKG_VERSION"))));
    app_version_lbl.add_css_class("antigravity-row-desc");
    app_version_lbl.set_halign(gtk4::Align::Start);
    ab_inner.append(&app_version_lbl);

    let app_desc_lbl = gtk4::Label::new(Some(
        "A fast, small, native Linux toolbox. Color picker first, more tools to come. \
         Pure Rust and GTK4. A sibling of rmux, the native Linux terminal.",
    ));
    app_desc_lbl.add_css_class("antigravity-row-desc");
    app_desc_lbl.set_halign(gtk4::Align::Start);
    app_desc_lbl.set_wrap(true);
    ab_inner.append(&app_desc_lbl);

    // On-demand updates: nothing runs on startup; every step is user-initiated.
    let upd_status_lbl = gtk4::Label::new(None);
    upd_status_lbl.add_css_class("antigravity-row-desc");
    upd_status_lbl.set_halign(gtk4::Align::Start);
    upd_status_lbl.set_wrap(true);
    ab_inner.append(&upd_status_lbl);

    let upd_row = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
    upd_row.set_halign(gtk4::Align::Start);

    let btn_check = gtk4::Button::with_label("Check for Updates");
    btn_check.add_css_class("flat");
    btn_check.add_css_class("antigravity-edit-btn");
    upd_row.append(&btn_check);

    let btn_install = gtk4::Button::with_label("Download & Install");
    btn_install.add_css_class("suggested-action");
    btn_install.set_visible(false);
    upd_row.append(&btn_install);

    let btn_restart = gtk4::Button::with_label("Restart Now");
    btn_restart.add_css_class("suggested-action");
    btn_restart.set_visible(false);
    {
        let on_restart = on_restart.clone();
        btn_restart.connect_clicked(move |b| {
            b.set_sensitive(false);
            on_restart();
        });
    }
    upd_row.append(&btn_restart);
    ab_inner.append(&upd_row);

    let pending_asset: Rc<RefCell<Option<(String, String)>>> = Rc::new(RefCell::new(None));

    {
        let status_check = upd_status_lbl.clone();
        let install_check = btn_install.clone();
        let pending_check = pending_asset.clone();
        btn_check.connect_clicked(move |b| {
            b.set_sensitive(false);
            status_check.set_text("Checking for updates…");
            install_check.set_visible(false);
            pending_check.borrow_mut().take();

            let (tx, rx) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                let _ = tx.send(updater::check_for_updates());
            });
            let status_poll = status_check.clone();
            let btn_poll = b.clone();
            let install_poll = install_check.clone();
            let pending_poll = pending_check.clone();
            glib::timeout_add_local(Duration::from_millis(100), move || match rx.try_recv() {
                Ok(updater::UpdateOutcome::UpToDate(latest)) => {
                    status_poll.set_text(&format!(
                        "You are up to date (version {}, latest {}).",
                        env!("CARGO_PKG_VERSION"),
                        latest
                    ));
                    btn_poll.set_sensitive(true);
                    glib::ControlFlow::Break
                }
                Ok(updater::UpdateOutcome::Available(info)) => {
                    match &info.deb_asset_url {
                        Some(asset_url) => {
                            status_poll.set_text(&format!(
                                "Version {} is available (you have {}). Press Download & Install to update.",
                                info.version,
                                env!("CARGO_PKG_VERSION")
                            ));
                            *pending_poll.borrow_mut() = Some((info.version.clone(), asset_url.clone()));
                            install_poll.set_visible(true);
                        }
                        None => {
                            status_poll.set_text(&format!(
                                "Version {} is available (you have {}), but no installer is attached. See {}",
                                info.version,
                                env!("CARGO_PKG_VERSION"),
                                info.page_url
                            ));
                        }
                    }
                    btn_poll.set_sensitive(true);
                    glib::ControlFlow::Break
                }
                Ok(updater::UpdateOutcome::Failed(reason)) => {
                    status_poll.set_text(&format!(
                        "Could not check for updates: {reason}. Check your connection and try again."
                    ));
                    btn_poll.set_sensitive(true);
                    glib::ControlFlow::Break
                }
                Err(TryRecvError::Empty) => glib::ControlFlow::Continue,
                Err(TryRecvError::Disconnected) => {
                    status_poll.set_text("Could not check for updates.");
                    btn_poll.set_sensitive(true);
                    glib::ControlFlow::Break
                }
            });
        });
    }

    {
        let status_install = upd_status_lbl.clone();
        let check_install = btn_check.clone();
        let pending_install = pending_asset.clone();
        let restart_install = btn_restart.clone();
        btn_install.connect_clicked(move |b| {
            let Some((version, asset_url)) = pending_install.borrow().clone() else {
                status_install.set_text("No update selected. Press Check for Updates first.");
                return;
            };
            b.set_sensitive(false);
            check_install.set_sensitive(false);
            status_install.set_text(&format!("Downloading version {version}…"));

            let (tx, rx) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                let result = updater::download_deb(&asset_url, &version)
                    .and_then(|path| updater::install_deb(&path).map(|_| path));
                let _ = tx.send(result);
            });
            let status_poll = status_install.clone();
            let btn_poll = b.clone();
            let check_poll = check_install.clone();
            let restart_poll = restart_install.clone();
            glib::timeout_add_local(Duration::from_millis(100), move || match rx.try_recv() {
                Ok(Ok(path)) => {
                    status_poll.set_text(&format!(
                        "Version installed from {}. Press Restart Now to run it. Picking a color or \
                         any running work ends when rtool restarts.",
                        path.display()
                    ));
                    btn_poll.set_visible(false);
                    restart_poll.set_visible(true);
                    check_poll.set_sensitive(true);
                    glib::ControlFlow::Break
                }
                Ok(Err(reason)) => {
                    status_poll.set_text(&format!("Update failed: {reason}."));
                    btn_poll.set_sensitive(true);
                    check_poll.set_sensitive(true);
                    glib::ControlFlow::Break
                }
                Err(TryRecvError::Empty) => glib::ControlFlow::Continue,
                Err(TryRecvError::Disconnected) => {
                    status_poll.set_text("Update failed unexpectedly.");
                    btn_poll.set_sensitive(true);
                    check_poll.set_sensitive(true);
                    glib::ControlFlow::Break
                }
            });
        });
    }

    ab_card.append(&ab_inner);
    page_about.append(&ab_card);
    stack.add_named(&page_about, Some("about"));

    let right_col = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
    right_col.set_hexpand(true);
    right_col.set_vexpand(true);
    right_col.set_margin_top(12);
    right_col.add_css_class("antigravity-settings-content");
    right_col.append(&stack);

    main_box.append(&right_col);
    dialog.set_child(Some(&main_box));
    dialog.present();
    dialog
}

fn refresh_shortcut_rows(
    rows: &Rc<RefCell<Vec<(&'static str, gtk4::Label, gtk4::Button)>>>,
    config: &Rc<RefCell<AppConfig>>,
) {
    let cfg = config.borrow();
    for (id, badge, btn) in rows.borrow().iter() {
        let value = match *id {
            "pick_color" => &cfg.shortcuts.pick_color,
            _ => &cfg.shortcuts.screenshot,
        };
        badge.set_text(value);
        btn.set_label("Edit");
        btn.remove_css_class("active-edit");
    }
}
