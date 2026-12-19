//! Top-bar indicator (StatusNotifierItem via `ksni`).
//!
//! Closing the window hides it here instead of quitting, so rtool keeps
//! running. The indicator menu owns Show and Quit. Actions travel to the GTK
//! main loop over a std `mpsc` channel drained by a lightweight poller,
//! because tray callbacks run on the indicator runtime thread.

use std::sync::mpsc::Sender;

use ksni::blocking::TrayMethods;
use ksni::menu::{MenuItem, StandardItem};

#[derive(Debug, Clone, Copy)]
pub enum TrayAction {
    ShowWindow,
    Quit,
}

#[derive(Debug)]
pub struct RtoolTray {
    actions: Sender<TrayAction>,
}

impl RtoolTray {
    /// Register the top-bar indicator, retrying until a StatusNotifierWatcher
    /// is available. GNOME's appindicator extension can lag behind startup or
    /// briefly disappear, and a one-shot failure would leave a close-to-tray
    /// window with no way to restore it.
    pub fn spawn(actions: Sender<TrayAction>) {
        std::thread::spawn(move || {
            let mut logged = false;
            loop {
                match (Self { actions: actions.clone() }).spawn() {
                    Ok(_) => break,
                    Err(e) => {
                        if !logged {
                            eprintln!("rtool: waiting for top-bar indicator watcher: {e}");
                            logged = true;
                        }
                        std::thread::sleep(std::time::Duration::from_secs(2));
                    }
                }
            }
        });
    }
}

fn menu_entry(label: &str, sender: Sender<TrayAction>, action: TrayAction) -> MenuItem<RtoolTray> {
    let tx = sender;
    StandardItem {
        label: label.into(),
        activate: Box::new(move |_| {
            let _ = tx.send(action);
        }),
        ..Default::default()
    }
    .into()
}

impl ksni::Tray for RtoolTray {
    fn id(&self) -> String {
        "rtool".into()
    }

    fn title(&self) -> String {
        "rtool".into()
    }

    /// Themed icon installed by `make install-user` / the `.deb` (`rtool.svg`).
    fn icon_name(&self) -> String {
        "rtool".into()
    }

    /// Left-click restores the window.
    fn activate(&mut self, _x: i32, _y: i32) {
        let _ = self.actions.send(TrayAction::ShowWindow);
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        vec![
            menu_entry("Show Window", self.actions.clone(), TrayAction::ShowWindow),
            MenuItem::Separator,
            menu_entry("Quit", self.actions.clone(), TrayAction::Quit),
        ]
    }
}
