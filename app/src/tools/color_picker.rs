//! Color Picker tool: sample a color from anywhere on the screen via the
//! desktop portal, show it as a swatch, and copy it in several formats.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::mpsc;
use std::time::Duration;

use gtk4::prelude::*;

use super::Tool;
use crate::color::Rgb;
use crate::portal::{self, PickResult};

pub struct ColorPickerTool {
    view: gtk4::Widget,
    action: Rc<dyn Fn()>,
}

impl Tool for ColorPickerTool {
    fn name(&self) -> &'static str {
        "Color Picker"
    }

    fn icon(&self) -> &'static str {
        "rtool-picker-symbolic"
    }

    fn view(&self) -> gtk4::Widget {
        self.view.clone()
    }

    fn shortcut(&self) -> Option<(&'static str, Rc<dyn Fn()>)> {
        Some(("pick_color", self.action.clone()))
    }
}

impl ColorPickerTool {
    pub fn new(window: &libadwaita::ApplicationWindow) -> Self {
        let window = window.clone();
        let root = gtk4::Box::new(gtk4::Orientation::Vertical, 16);
        root.set_margin_top(16);
        root.set_margin_bottom(16);
        root.set_margin_start(16);
        root.set_margin_end(16);
        root.set_valign(gtk4::Align::Start);

        // Color swatch (redrawn on each pick).
        let current: Rc<Cell<(f64, f64, f64)>> = Rc::new(Cell::new((0.0, 0.0, 0.0)));
        let swatch = gtk4::DrawingArea::new();
        swatch.set_size_request(-1, 140);
        swatch.set_hexpand(true);
        {
            let current = current.clone();
            swatch.set_draw_func(move |_, cr, w, h| {
                let (r, g, b) = current.get();
                cr.set_source_rgb(r, g, b);
                cr.rectangle(0.0, 0.0, w as f64, h as f64);
                cr.fill().expect("swatch fill");
            });
        }

        let pick = gtk4::Button::with_label("Pick a color");
        pick.add_css_class("suggested-action");
        pick.set_halign(gtk4::Align::Start);

        let status = gtk4::Label::new(Some("Pick a color from anywhere on your screen"));
        status.set_xalign(0.0);
        status.set_wrap(true);

        // Format rows: [name] [value] [copy]. Value labels are updated on pick.
        let grid = gtk4::Grid::new();
        grid.set_column_spacing(12);
        grid.set_row_spacing(8);
        grid.set_halign(gtk4::Align::Start);

        let mut value_labels = Vec::new();
        for (i, (name, value)) in Rgb::new(0.0, 0.0, 0.0).formats().iter().enumerate() {
            let name_label = gtk4::Label::new(Some(name));
            name_label.add_css_class("dim-label");
            name_label.set_halign(gtk4::Align::Start);

            let value_label = gtk4::Label::new(Some(value));
            value_label.set_selectable(true);
            value_label.add_css_class("monospace");
            value_label.set_xalign(0.0);
            value_label.set_hexpand(true);

            let copy = gtk4::Button::from_icon_name("edit-copy-symbolic");
            copy.set_tooltip_text(Some("Copy"));
            copy.set_halign(gtk4::Align::End);
            {
                let value_label = value_label.clone();
                copy.connect_clicked(move |btn| {
                    btn.clipboard().set_text(value_label.text().as_str());
                });
            }

            grid.attach(&name_label, 0, i as i32, 1, 1);
            grid.attach(&value_label, 1, i as i32, 1, 1);
            grid.attach(&copy, 2, i as i32, 1, 1);
            value_labels.push(value_label);
        }

        let update: Rc<dyn Fn(Rgb)> = {
            let current = current.clone();
            let swatch = swatch.clone();
            Rc::new(move |c: Rgb| {
                current.set((c.r, c.g, c.b));
                for (label, (_, value)) in value_labels.iter().zip(c.formats().iter()) {
                    label.set_text(value);
                }
                swatch.queue_draw();
            })
        };

        // Pick flow: worker thread blocks on the portal, result drains on the
        // GTK loop. The window hides first so it isn't in the pick area
        // (PowerToys-style), then restores when a result arrives.
        let (tx, rx) = mpsc::channel::<Result<PickResult, portal::PickError>>();
        let picking = Rc::new(Cell::new(false));

        let trigger: Rc<dyn Fn()> = {
            let tx = tx.clone();
            let status = status.clone();
            let pick_btn = pick.clone();
            let window = window.clone();
            let picking = picking.clone();
            Rc::new(move || {
                if picking.get() {
                    return;
                }
                picking.set(true);
                pick_btn.set_sensitive(false);
                status.set_text("Picking… click anywhere on screen; Esc cancels");
                window.set_visible(false);
                let tx = tx.clone();
                let window = window.clone();
                let pick_btn = pick_btn.clone();
                let picking = picking.clone();
                let status_timeout = status.clone();
                // Safety: if the portal never answers, restore the window.
                glib::timeout_add_local_once(Duration::from_secs(90), move || {
                    if picking.get() {
                        picking.set(false);
                        pick_btn.set_sensitive(true);
                        window.present();
                        status_timeout.set_text("Pick timed out — try again");
                    }
                });
                // Let the compositor actually unmap the window before the
                // portal screenshots, so rtool itself is not in the pick area.
                glib::timeout_add_local_once(Duration::from_millis(250), move || {
                    std::thread::spawn(move || {
                        let _ = tx.send(portal::pick_color());
                    });
                });
            })
        };
        {
            let trigger = trigger.clone();
            pick.connect_clicked(move |_| trigger());
        }

        {
            let update = update.clone();
            let status = status.clone();
            let pick = pick.clone();
            let window = window.clone();
            let picking = picking.clone();
            glib::timeout_add_local(Duration::from_millis(50), move || {
                while let Ok(result) = rx.try_recv() {
                    picking.set(false);
                    pick.set_sensitive(true);
                    window.set_visible(true);
                    window.present();
                    match result {
                        Ok(PickResult::Color(c)) => {
                            update(c);
                            status.set_text(&format!("Picked {} — copy a format below", c.hex()));
                        }
                        Ok(PickResult::Cancelled) => status.set_text("Cancelled"),
                        Err(e) => status.set_text(&format!("Pick failed: {e}")),
                    }
                }
                glib::ControlFlow::Continue
            });
        }

        root.append(&swatch);
        root.append(&pick);
        root.append(&status);
        root.append(&grid);

        Self {
            view: root.upcast(),
            action: trigger,
        }
    }
}
