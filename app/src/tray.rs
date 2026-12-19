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
    pub fn spawn(actions: Sender<TrayAction>) -> Result<(), ksni::Error> {
        Self { actions }.spawn().map(|_| ())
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
