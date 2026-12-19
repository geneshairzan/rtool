//! Screenshot tool: capture a region or the whole screen via the XDG portal,
//! then annotate it in an editor with Flameshot-style tools (pencil, marker,
//! line, arrow, box, circle, text, sticker, blur, pixelate, invert, crop,
//! grab color), undo/redo, clipboard copy, save / save as, pin, upload.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::mpsc;
use std::time::Duration;

use gtk4::prelude::*;

use super::Tool;
use crate::annotate::{
    blur_region, clone_surface, crop_surface, invert_region, load_png, pixelate_region,
    render_stroke, sample_pixel, save_png, selection_rect, surface_to_png, Stroke, ToolKind,
};
use crate::color::Rgb;
use crate::config::AppConfig;
use crate::portal;

const MAX_HISTORY: usize = 20;
const STICKERS: [&str; 6] = ["★", "✓", "✗", "♥", "!", "?"];

pub struct ScreenshotTool {
    view: gtk4::Widget,
    action: Rc<dyn Fn()>,
}

impl Tool for ScreenshotTool {
    fn name(&self) -> &'static str {
        "Screenshot"
    }

    fn icon(&self) -> &'static str {
        "rtool-screenshot-symbolic"
    }

    fn view(&self) -> gtk4::Widget {
        self.view.clone()
    }

    fn shortcut(&self) -> Option<(&'static str, Rc<dyn Fn()>)> {
        Some(("screenshot", self.action.clone()))
    }
}

impl ScreenshotTool {
    pub fn new(
        window: &libadwaita::ApplicationWindow,
        config: Rc<RefCell<AppConfig>>,
    ) -> Self {
        let root = gtk4::Box::new(gtk4::Orientation::Vertical, 18);
        root.set_margin_top(20);
        root.set_margin_bottom(20);
        root.set_margin_start(20);
        root.set_margin_end(20);
        root.set_valign(gtk4::Align::Start);

        let desc = gtk4::Label::new(Some(
            "Capture a region or the whole screen, then annotate, copy, save, pin or upload it.",
        ));
        desc.set_xalign(0.0);
        desc.set_wrap(true);
        desc.add_css_class("dim-label");
        root.append(&desc);

        // Aligned form: labels in column 0, controls in column 1.
        let grid = gtk4::Grid::new();
        grid.set_column_spacing(16);
        grid.set_row_spacing(12);
        grid.set_hexpand(true);

        let make_label = |text: &str| {
            let l = gtk4::Label::new(Some(text));
            l.set_halign(gtk4::Align::Start);
            l.set_valign(gtk4::Align::Center);
            l.add_css_class("antigravity-row-title");
            l
        };

        let delay_box = gtk4::DropDown::from_strings(&[
            "No delay",
            "3 s delay",
            "5 s delay",
            "10 s delay",
        ]);
        delay_box.set_halign(gtk4::Align::Start);
        delay_box.set_size_request(200, -1);
        delay_box.set_tooltip_text(Some("Wait before capturing so you can arrange the screen"));

        let after_box =
            gtk4::DropDown::from_strings(&["Open editor", "Copy to clipboard", "Save to file"]);
        after_box.set_halign(gtk4::Align::Start);
        after_box.set_size_request(200, -1);
        after_box.set_tooltip_text(Some("What to do after the capture"));

        grid.attach(&make_label("Delay"), 0, 0, 1, 1);
        grid.attach(&delay_box, 1, 0, 1, 1);
        grid.attach(&make_label("After capture"), 0, 1, 1, 1);
        grid.attach(&after_box, 1, 1, 1, 1);

        let folder_label = gtk4::Label::new(Some(&config.borrow().screenshot.resolved_save_dir().display().to_string()));
        folder_label.set_xalign(0.0);
        folder_label.set_halign(gtk4::Align::Start);
        folder_label.set_hexpand(true);
        folder_label.set_ellipsize(gtk4::pango::EllipsizeMode::Middle);
        folder_label.add_css_class("dim-label");

        let btn_folder = gtk4::Button::with_label("Open Folder");
        btn_folder.set_tooltip_text(Some("Open the screenshots folder"));
        let btn_change_folder = gtk4::Button::with_label("Change Folder…");
        btn_change_folder.set_tooltip_text(Some("Choose where screenshots are saved"));

        let folder_box = gtk4::Box::new(gtk4::Orientation::Vertical, 6);
        folder_box.set_hexpand(true);
        let folder_buttons = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
        folder_buttons.append(&btn_folder);
        folder_buttons.append(&btn_change_folder);
        folder_box.append(&folder_label);
        folder_box.append(&folder_buttons);

        grid.attach(&make_label("Save folder"), 0, 2, 1, 1);
        grid.attach(&folder_box, 1, 2, 1, 1);

        let buttons = gtk4::Box::new(gtk4::Orientation::Horizontal, 10);
        buttons.set_halign(gtk4::Align::Start);
        let btn_area = gtk4::Button::with_label("Capture Area");
        btn_area.add_css_class("suggested-action");
        btn_area.set_size_request(160, -1);
        btn_area.set_tooltip_text(Some("Select a region of the screen to capture"));
        let btn_full = gtk4::Button::with_label("Capture Full Screen");
        btn_full.set_size_request(180, -1);
        btn_full.set_tooltip_text(Some("Capture the whole screen"));
        buttons.append(&btn_area);
        buttons.append(&btn_full);
        grid.attach(&buttons, 1, 3, 1, 1);

        root.append(&grid);

        let status = gtk4::Label::new(Some(
            "Ready — Ctrl+Shift+P captures a region (works while rtool is open or in the tray)",
        ));
        status.set_xalign(0.0);
        status.set_wrap(true);
        status.set_margin_top(4);
        root.append(&status);

        {
            let config = config.clone();
            let status = status.clone();
            btn_folder.connect_clicked(move |_| {
                let dir = config.borrow().screenshot.resolved_save_dir();
                if let Err(e) = open_folder(&dir) {
                    status.set_text(&format!("Could not open folder: {e}"));
                }
            });
        }
        {
            let config = config.clone();
            let status = status.clone();
            let window = window.clone();
            let folder_label = folder_label.clone();
            btn_change_folder.connect_clicked(move |_| {
                let dialog = gtk4::FileDialog::new();
                dialog.set_title("Choose Screenshots Folder");
                let config = config.clone();
                let status = status.clone();
                let folder_label = folder_label.clone();
                dialog.select_folder(Some(&window), gtk4::gio::Cancellable::NONE, move |res| match res {
                    Ok(file) => match file.path() {
                        Some(path) => {
                            config.borrow_mut().screenshot.save_dir = path.to_string_lossy().to_string();
                            config.borrow().save();
                            folder_label.set_text(&path.display().to_string());
                            status.set_text(&format!("Screenshots will be saved to {}", path.display()));
                        }
                        None => status.set_text("Folder selection failed: unsupported location"),
                    },
                    Err(e) => {
                        if !e.matches(gtk4::gio::IOErrorEnum::Cancelled) {
                            status.set_text(&format!("Folder selection failed: {e}"));
                        }
                    }
                });
            });
        }

        type CaptureResult = Result<Option<std::path::PathBuf>, portal::PickError>;
        let (tx, rx) = mpsc::channel::<(bool, CaptureResult)>();
        let capturing = Rc::new(Cell::new(false));

        let trigger: Rc<dyn Fn(bool)> = {
            let tx = tx.clone();
            let status = status.clone();
            let btn_area = btn_area.clone();
            let btn_full = btn_full.clone();
            let window = window.clone();
            let capturing = capturing.clone();
            let delay_box = delay_box.clone();
            Rc::new(move |select_area: bool| {
                if capturing.get() {
                    return;
                }
                capturing.set(true);
                btn_area.set_sensitive(false);
                btn_full.set_sensitive(false);
                let delay_secs: u64 = match delay_box.selected() {
                    1 => 3,
                    2 => 5,
                    3 => 10,
                    _ => 0,
                };
                status.set_text(if delay_secs > 0 {
                    "Capturing after delay…"
                } else if select_area {
                    "Capturing screen for area selection…"
                } else {
                    "Capturing the screen…"
                });
                // Hide rtool first so it never ends up inside the screenshot.
                window.set_visible(false);
                let tx = tx.clone();
                let window = window.clone();
                let btn_area = btn_area.clone();
                let btn_full = btn_full.clone();
                let capturing = capturing.clone();
                let status_timeout = status.clone();
                glib::timeout_add_local_once(Duration::from_secs(120 + delay_secs + 5), move || {
                    if capturing.get() {
                        capturing.set(false);
                        btn_area.set_sensitive(true);
                        btn_full.set_sensitive(true);
                        window.set_visible(true);
                        window.present();
                        status_timeout.set_text("Capture timed out — try again");
                    }
                });
                // Let the compositor unmap rtool before the portal screenshots.
                glib::timeout_add_local_once(Duration::from_millis(250), move || {
                    std::thread::spawn(move || {
                        if delay_secs > 0 {
                            std::thread::sleep(Duration::from_secs(delay_secs));
                        }
                        let _ = tx.send((select_area, portal::capture_screenshot()));
                    });
                });
            })
        };
        {
            let trigger = trigger.clone();
            btn_area.connect_clicked(move |_| trigger(true));
        }
        {
            let trigger = trigger.clone();
            btn_full.connect_clicked(move |_| trigger(false));
        }
        let action: Rc<dyn Fn()> = {
            let trigger = trigger.clone();
            Rc::new(move || trigger(true))
        };

        {
            let status = status.clone();
            let btn_area = btn_area.clone();
            let btn_full = btn_full.clone();
            let window = window.clone();
            let capturing = capturing.clone();
            let after_box = after_box.clone();
            let config = config.clone();
            glib::timeout_add_local(Duration::from_millis(50), move || {
                while let Ok((select_area, result)) = rx.try_recv() {
                    capturing.set(false);
                    btn_area.set_sensitive(true);
                    btn_full.set_sensitive(true);
                    match result {
                        Ok(Some(path)) => match load_png(&path) {
                            Ok(surface) => {
                                let mode = after_box.selected();
                                if select_area {
                                    let window_c = window.clone();
                                    let status_c = status.clone();
                                    let config_c = config.clone();
                                    let on_capture: Rc<dyn Fn(gtk4::cairo::ImageSurface)> =
                                        Rc::new(move |cropped| {
                                            finish_capture(&window_c, cropped, mode, &config_c, &status_c);
                                        });
                                    open_region_selector(&window, surface, &status, on_capture);
                                } else {
                                    finish_capture(&window, surface, mode, &config, &status);
                                }
                            }
                            Err(e) => {
                                window.set_visible(true);
                                window.present();
                                status.set_text(&format!("Could not load screenshot: {e}"));
                            }
                        },
                        Ok(None) => {
                            window.set_visible(true);
                            window.present();
                            status.set_text("Capture cancelled");
                        }
                        Err(e) => {
                            window.set_visible(true);
                            window.present();
                            status.set_text(&format!("Capture failed: {e}"));
                        }
                    }
                }
                glib::ControlFlow::Continue
            });
        }

        Self {
            view: root.upcast(),
            action,
        }
    }
}

fn finish_capture(
    window: &libadwaita::ApplicationWindow,
    surface: gtk4::cairo::ImageSurface,
    mode: u32,
    config: &Rc<RefCell<AppConfig>>,
    status: &gtk4::Label,
) {
    window.set_visible(true);
    window.present();
    match mode {
        1 => match copy_surface(window, &surface) {
            Ok(()) => status.set_text(&format!(
                "Captured and copied to clipboard ({}×{})",
                surface.width(),
                surface.height()
            )),
            Err(e) => status.set_text(&format!("Copy failed: {e}")),
        },
        2 => match save_to_default(&surface, config) {
            Ok(p) => status.set_text(&format!("Saved {}", p.display())),
            Err(e) => status.set_text(&format!("Save failed: {e}")),
        },
        _ => {
            open_editor(window, surface, config.clone());
            status.set_text("Captured — annotate in the editor");
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum DragMode {
    None,
    New,
    Move,
    Resize(usize),
}

struct RegionState {
    full: gtk4::cairo::ImageSurface,
    selection: Option<(f64, f64, f64, f64)>,
    drag_mode: DragMode,
    drag_origin: (f64, f64),
    drag_start_sel: Option<(f64, f64, f64, f64)>,
    drag_widget_start: (f64, f64),
    scale: f64,
    off_x: f64,
    off_y: f64,
}

impl RegionState {
    fn widget_to_image(&self, wx: f64, wy: f64) -> (f64, f64) {
        ((wx - self.off_x) / self.scale, (wy - self.off_y) / self.scale)
    }
}

fn norm_selection(a: (f64, f64), b: (f64, f64), iw: f64, ih: f64) -> (f64, f64, f64, f64) {
    let x0 = a.0.min(b.0).clamp(0.0, iw);
    let y0 = a.1.min(b.1).clamp(0.0, ih);
    let x1 = a.0.max(b.0).clamp(0.0, iw);
    let y1 = a.1.max(b.1).clamp(0.0, ih);
    (x0, y0, x1, y1)
}

/// Flameshot-style fullscreen area selector drawn over a full-screen capture.
/// Drag to select, drag inside to move, drag a corner to resize, double-click
/// or Enter to confirm, Esc to cancel.
fn open_region_selector(
    parent: &libadwaita::ApplicationWindow,
    full: gtk4::cairo::ImageSurface,
    status: &gtk4::Label,
    on_capture: Rc<dyn Fn(gtk4::cairo::ImageSurface)>,
) {
    let selector = gtk4::Window::new();
    selector.set_decorated(false);
    selector.set_title(Some("rtool — Select capture area"));
    selector.fullscreen();

    let state = Rc::new(RefCell::new(RegionState {
        full,
        selection: None,
        drag_mode: DragMode::None,
        drag_origin: (0.0, 0.0),
        drag_start_sel: None,
        drag_widget_start: (0.0, 0.0),
        scale: 1.0,
        off_x: 0.0,
        off_y: 0.0,
    }));

    let canvas = gtk4::DrawingArea::new();
    canvas.set_hexpand(true);
    canvas.set_vexpand(true);
    canvas.set_cursor_from_name(Some("crosshair"));
    {
        let state = state.clone();
        canvas.set_draw_func(move |_, cr, w, h| {
            let mut st = state.borrow_mut();
            let iw = st.full.width() as f64;
            let ih = st.full.height() as f64;
            if iw <= 0.0 || ih <= 0.0 {
                return;
            }
            let scale = (w as f64 / iw).min(h as f64 / ih).max(0.0001);
            let ox = (w as f64 - iw * scale) / 2.0;
            let oy = (h as f64 - ih * scale) / 2.0;
            st.scale = scale;
            st.off_x = ox;
            st.off_y = oy;

            cr.set_source_rgb(0.03, 0.03, 0.04);
            cr.rectangle(0.0, 0.0, w as f64, h as f64);
            let _ = cr.fill();
            let _ = cr.save();
            let _ = cr.translate(ox, oy);
            let _ = cr.scale(scale, scale);
            let _ = cr.set_source_surface(&st.full, 0.0, 0.0);
            let _ = cr.paint();
            let _ = cr.restore();

            if let Some((x0, y0, x1, y1)) = st.selection {
                let sx0 = ox + x0 * scale;
                let sy0 = oy + y0 * scale;
                let sx1 = ox + x1 * scale;
                let sy1 = oy + y1 * scale;
                let sw = sx1 - sx0;
                let sh = sy1 - sy0;
                let wf = w as f64;
                let hf = h as f64;
                cr.set_source_rgba(0.0, 0.0, 0.0, 0.55);
                cr.rectangle(0.0, 0.0, wf, sy0.max(0.0));
                cr.rectangle(0.0, sy1, wf, (hf - sy1).max(0.0));
                cr.rectangle(0.0, sy0.max(0.0), sx0.max(0.0), sh.max(0.0));
                cr.rectangle(sx1, sy0.max(0.0), (wf - sx1).max(0.0), sh.max(0.0));
                let _ = cr.fill();

                cr.set_source_rgba(1.0, 1.0, 1.0, 0.95);
                cr.set_line_width(3.0);
                cr.rectangle(sx0, sy0, sw, sh);
                let _ = cr.stroke();
                cr.set_source_rgb(0.15, 0.55, 1.0);
                cr.set_line_width(1.5);
                cr.rectangle(sx0, sy0, sw, sh);
                let _ = cr.stroke();

                for (hx, hy) in [(sx0, sy0), (sx1, sy0), (sx1, sy1), (sx0, sy1)] {
                    cr.arc(hx, hy, 5.0, 0.0, std::f64::consts::TAU);
                    cr.set_source_rgb(0.15, 0.55, 1.0);
                    let _ = cr.fill_preserve();
                    cr.set_source_rgb(1.0, 1.0, 1.0);
                    cr.set_line_width(1.5);
                    let _ = cr.stroke();
                }

                let label = format!("{:.0} × {:.0}", (x1 - x0).max(0.0), (y1 - y0).max(0.0));
                cr.select_font_face(
                    "Sans",
                    gtk4::cairo::FontSlant::Normal,
                    gtk4::cairo::FontWeight::Bold,
                );
                cr.set_font_size(14.0);
                if let Ok(ext) = cr.text_extents(&label) {
                    let lx = sx0.clamp(8.0, (wf - ext.width() - 20.0).max(8.0));
                    let ly = if sy0 - 30.0 >= 8.0 {
                        sy0 - 22.0
                    } else {
                        (sy0 + 22.0).min(hf - 12.0)
                    };
                    cr.set_source_rgba(0.0, 0.0, 0.0, 0.78);
                    cr.rectangle(lx - 6.0, ly - 16.0, ext.width() + 12.0, 22.0);
                    let _ = cr.fill();
                    cr.set_source_rgb(1.0, 1.0, 1.0);
                    cr.move_to(lx, ly);
                    let _ = cr.show_text(&label);
                }
            }
        });
    }

    let overlay = gtk4::Overlay::new();
    overlay.set_child(Some(&canvas));

    let hint = gtk4::Label::new(Some(
        "Drag to select  •  double-click or Enter to capture  •  Esc to cancel",
    ));
    hint.add_css_class("region-hint");
    hint.set_halign(gtk4::Align::Center);
    hint.set_valign(gtk4::Align::Start);
    hint.set_margin_top(18);
    overlay.add_overlay(&hint);

    let btn_cancel = gtk4::Button::with_label("Cancel");
    let btn_confirm = gtk4::Button::with_label("Capture");
    btn_confirm.add_css_class("suggested-action");
    btn_confirm.set_sensitive(false);
    let actions = gtk4::Box::new(gtk4::Orientation::Horizontal, 10);
    actions.add_css_class("region-actions");
    actions.set_halign(gtk4::Align::Center);
    actions.set_valign(gtk4::Align::End);
    actions.set_margin_bottom(26);
    actions.append(&btn_cancel);
    actions.append(&btn_confirm);
    overlay.add_overlay(&actions);

    selector.set_child(Some(&overlay));

    let cancel: Rc<dyn Fn()> = {
        let selector = selector.clone();
        let parent = parent.clone();
        let status = status.clone();
        Rc::new(move || {
            selector.close();
            parent.set_visible(true);
            parent.present();
            status.set_text("Capture cancelled");
        })
    };

    let confirm: Rc<dyn Fn()> = {
        let state = state.clone();
        let selector = selector.clone();
        let on_capture = on_capture.clone();
        let hint = hint.clone();
        Rc::new(move || {
            let cropped = {
                let st = state.borrow();
                let Some((x0, y0, x1, y1)) = st.selection else {
                    hint.set_text("Drag to select an area first");
                    return;
                };
                let (rx, ry, rw, rh) =
                    selection_rect((x0, y0), (x1, y1), st.full.width(), st.full.height());
                if rw < 2 || rh < 2 {
                    hint.set_text("Selection is too small — drag a larger area");
                    return;
                }
                crop_surface(&st.full, rx, ry, rw, rh)
            };
            match cropped {
                Ok(surface) => {
                    selector.close();
                    on_capture(surface);
                }
                Err(e) => hint.set_text(&format!("Crop failed: {e}")),
            }
        })
    };

    {
        let f = cancel.clone();
        btn_cancel.connect_clicked(move |_| f());
    }
    {
        let f = confirm.clone();
        btn_confirm.connect_clicked(move |_| f());
    }

    let drag = gtk4::GestureDrag::new();
    drag.set_button(1);
    {
        let state = state.clone();
        let canvas = canvas.clone();
        drag.connect_drag_begin(move |_, sx, sy| {
            let mut st = state.borrow_mut();
            let iw = st.full.width() as f64;
            let ih = st.full.height() as f64;
            let p = st.widget_to_image(sx, sy);
            st.drag_widget_start = (sx, sy);
            st.drag_origin = p;
            st.drag_start_sel = st.selection;
            let threshold = 14.0 / st.scale.max(0.01);
            if let Some((x0, y0, x1, y1)) = st.selection {
                let corners = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)];
                if let Some(idx) = corners
                    .iter()
                    .position(|c| (c.0 - p.0).abs() <= threshold && (c.1 - p.1).abs() <= threshold)
                {
                    st.drag_mode = DragMode::Resize(idx);
                } else if p.0 >= x0 && p.0 <= x1 && p.1 >= y0 && p.1 <= y1 {
                    st.drag_mode = DragMode::Move;
                } else {
                    st.drag_mode = DragMode::New;
                    st.selection = Some(norm_selection(p, p, iw, ih));
                    st.drag_start_sel = None;
                }
            } else {
                st.drag_mode = DragMode::New;
                st.selection = Some(norm_selection(p, p, iw, ih));
                st.drag_start_sel = None;
            }
            drop(st);
            canvas.queue_draw();
        });
    }
    {
        let state = state.clone();
        let canvas = canvas.clone();
        let btn_confirm = btn_confirm.clone();
        drag.connect_drag_update(move |_, ox, oy| {
            let mut st = state.borrow_mut();
            let iw = st.full.width() as f64;
            let ih = st.full.height() as f64;
            let (swx, swy) = st.drag_widget_start;
            let p = st.widget_to_image(swx + ox, swy + oy);
            match st.drag_mode {
                DragMode::New => {
                    st.selection = Some(norm_selection(st.drag_origin, p, iw, ih));
                }
                DragMode::Move => {
                    if let Some((x0, y0, x1, y1)) = st.drag_start_sel {
                        let w = x1 - x0;
                        let h = y1 - y0;
                        let dx = (p.0 - st.drag_origin.0).clamp(-x0, iw - x1);
                        let dy = (p.1 - st.drag_origin.1).clamp(-y0, ih - y1);
                        let nx0 = x0 + dx;
                        let ny0 = y0 + dy;
                        st.selection = Some((nx0, ny0, nx0 + w, ny0 + h));
                    }
                }
                DragMode::Resize(idx) => {
                    if let Some((x0, y0, x1, y1)) = st.drag_start_sel {
                        let px = p.0.clamp(0.0, iw);
                        let py = p.1.clamp(0.0, ih);
                        let sel = match idx {
                            0 => (px.min(x1), py.min(y1), x1, y1),
                            1 => (x0, py.min(y1), px.max(x0), y1),
                            2 => (x0, y0, px.max(x0), py.max(y0)),
                            _ => (px.min(x1), y0, x1, py.max(y0)),
                        };
                        st.selection = Some(sel);
                    }
                }
                DragMode::None => {}
            }
            if let Some((x0, y0, x1, y1)) = st.selection {
                btn_confirm.set_sensitive((x1 - x0) >= 2.0 && (y1 - y0) >= 2.0);
            }
            drop(st);
            canvas.queue_draw();
        });
    }
    {
        let state = state.clone();
        let canvas = canvas.clone();
        let btn_confirm = btn_confirm.clone();
        drag.connect_drag_end(move |_, _, _| {
            let mut st = state.borrow_mut();
            st.drag_mode = DragMode::None;
            let valid = st
                .selection
                .map(|(x0, y0, x1, y1)| (x1 - x0) >= 2.0 && (y1 - y0) >= 2.0)
                .unwrap_or(false);
            if !valid {
                st.selection = None;
            }
            btn_confirm.set_sensitive(valid);
            drop(st);
            canvas.queue_draw();
        });
    }
    canvas.add_controller(drag);

    let click = gtk4::GestureClick::new();
    click.set_button(1);
    {
        let confirm = confirm.clone();
        click.connect_pressed(move |_, n_press, _, _| {
            if n_press == 2 {
                confirm();
            }
        });
    }
    canvas.add_controller(click);

    let key = gtk4::EventControllerKey::new();
    key.set_propagation_phase(gtk4::PropagationPhase::Capture);
    {
        let confirm = confirm.clone();
        let cancel = cancel.clone();
        key.connect_key_pressed(move |_, keyval, _, _| match keyval {
            gtk4::gdk::Key::Escape => {
                cancel();
                glib::Propagation::Stop
            }
            gtk4::gdk::Key::Return | gtk4::gdk::Key::KP_Enter => {
                confirm();
                glib::Propagation::Stop
            }
            _ => glib::Propagation::Proceed,
        });
    }
    selector.add_controller(key);

    selector.present();
}

fn default_file_name() -> String {
    let stamp = glib::DateTime::now_local()
        .and_then(|d| d.format("%Y%m%d-%H%M%S"))
        .map(|s| s.to_string())
        .unwrap_or_else(|_| {
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs().to_string())
                .unwrap_or_else(|_| "shot".into())
        });
    format!("rtool-{stamp}.png")
}

fn save_to_default(surface: &gtk4::cairo::ImageSurface, config: &Rc<RefCell<AppConfig>>) -> Result<std::path::PathBuf, String> {
    let dir = config.borrow().screenshot.resolved_save_dir();
    let path = dir.join(default_file_name());
    save_png(surface, &path)?;
    Ok(path)
}

fn copy_surface(widget: &impl IsA<gtk4::Widget>, surface: &gtk4::cairo::ImageSurface) -> Result<(), String> {
    let bytes = surface_to_png(surface)?;
    let gbytes = glib::Bytes::from(&bytes[..]);
    let texture = gtk4::gdk::Texture::from_bytes(&gbytes).map_err(|e| format!("texture: {e}"))?;
    widget.clipboard().set_texture(&texture);
    Ok(())
}

fn open_folder(dir: &std::path::Path) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("create {}: {e}", dir.display()))?;
    std::process::Command::new("xdg-open")
        .arg(dir)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("xdg-open: {e}"))
}

struct EditorState {
    tool: ToolKind,
    color: (f64, f64, f64),
    /// Stroke thickness in widget pixels (mapped to image pixels on use).
    thickness: f64,
    sticker: String,
    history: Vec<gtk4::cairo::ImageSurface>,
    cursor: usize,
    active: Option<Stroke>,
    region_start: Option<(f64, f64)>,
    region_end: Option<(f64, f64)>,
    drag_widget_start: (f64, f64),
    pending_text: Option<(f64, f64)>,
    scale: f64,
    off_x: f64,
    off_y: f64,
}

impl EditorState {
    fn widget_to_image(&self, wx: f64, wy: f64) -> (f64, f64) {
        ((wx - self.off_x) / self.scale, (wy - self.off_y) / self.scale)
    }

    fn current(&self) -> &gtk4::cairo::ImageSurface {
        &self.history[self.cursor]
    }

    fn commit(&mut self, surface: gtk4::cairo::ImageSurface) {
        self.history.truncate(self.cursor + 1);
        self.history.push(surface);
        if self.history.len() > MAX_HISTORY {
            let drop = self.history.len() - MAX_HISTORY;
            self.history.drain(0..drop);
        }
        self.cursor = self.history.len() - 1;
        self.active = None;
        self.region_start = None;
        self.region_end = None;
    }

    fn undo(&mut self) -> bool {
        if self.cursor > 0 {
            self.cursor -= 1;
            self.active = None;
            self.region_start = None;
            self.region_end = None;
            true
        } else {
            false
        }
    }

    fn redo(&mut self) -> bool {
        if self.cursor + 1 < self.history.len() {
            self.cursor += 1;
            self.active = None;
            self.region_start = None;
            self.region_end = None;
            true
        } else {
            false
        }
    }
}

fn open_editor(
    parent: &libadwaita::ApplicationWindow,
    surface: gtk4::cairo::ImageSurface,
    config: Rc<RefCell<AppConfig>>,
) {
    let window = gtk4::Window::new();
    window.set_title(Some("rtool — Annotate Screenshot"));
    window.set_transient_for(Some(parent));
    window.set_default_size(1100, 760);

    let root = gtk4::Box::new(gtk4::Orientation::Vertical, 0);

    let state = Rc::new(RefCell::new(EditorState {
        tool: ToolKind::Pencil,
        color: (0.95, 0.26, 0.21),
        thickness: 3.0,
        sticker: "★".into(),
        history: vec![surface],
        cursor: 0,
        active: None,
        region_start: None,
        region_end: None,
        drag_widget_start: (0.0, 0.0),
        pending_text: None,
        scale: 1.0,
        off_x: 0.0,
        off_y: 0.0,
    }));

    // ---------------- Canvas ----------------
    let canvas = gtk4::DrawingArea::new();
    canvas.set_hexpand(true);
    canvas.set_vexpand(true);
    canvas.set_size_request(480, 320);
    {
        let state = state.clone();
        canvas.set_draw_func(move |_, cr, w, h| {
            let (iw, ih) = {
                let st = state.borrow();
                let s = st.current();
                (s.width() as f64, s.height() as f64)
            };
            if iw <= 0.0 || ih <= 0.0 {
                return;
            }
            let scale = (w as f64 / iw).min(h as f64 / ih).max(0.0001);
            let ox = (w as f64 - iw * scale) / 2.0;
            let oy = (h as f64 - ih * scale) / 2.0;
            {
                let mut st = state.borrow_mut();
                st.scale = scale;
                st.off_x = ox;
                st.off_y = oy;
            }
            // Backdrop.
            cr.set_source_rgb(0.075, 0.078, 0.094);
            cr.rectangle(0.0, 0.0, w as f64, h as f64);
            let _ = cr.fill();
            let _ = cr.save();
            let _ = cr.translate(ox, oy);
            let _ = cr.scale(scale, scale);
            let st = state.borrow();
            let _ = cr.set_source_surface(st.current(), 0.0, 0.0);
            let _ = cr.paint();
            if let Some(active) = &st.active {
                render_stroke(cr, active);
            }
            if let (Some(a), Some(b)) = (st.region_start, st.region_end) {
                let (x, y, rw, rh) = selection_rect(a, b, i32::MAX / 2, i32::MAX / 2);
                cr.set_source_rgba(0.35, 0.65, 1.0, 0.95);
                cr.set_line_width(1.5 / scale);
                cr.rectangle(x as f64, y as f64, rw as f64, rh as f64);
                let _ = cr.stroke();
            }
            // Frame border around the image.
            cr.set_source_rgba(1.0, 1.0, 1.0, 0.15);
            cr.set_line_width(1.0 / scale);
            cr.rectangle(0.0, 0.0, iw, ih);
            let _ = cr.stroke();
            let _ = cr.restore();
        });
    }

    // ---------------- Status ----------------
    let status = gtk4::Label::new(Some("Draw on the screenshot — Copy, Save, Pin or Upload"));
    status.set_xalign(0.0);
    status.set_hexpand(true);
    status.set_wrap(false);
    status.set_ellipsize(gtk4::pango::EllipsizeMode::End);
    status.add_css_class("antigravity-row-desc");

    // ---------------- Text insertion popover ----------------
    let popover = gtk4::Popover::new();
    popover.set_parent(&canvas);
    popover.set_has_arrow(true);
    let text_entry = gtk4::Entry::new();
    text_entry.set_placeholder_text(Some("Type text, press Enter"));
    text_entry.set_width_chars(24);
    popover.set_child(Some(&text_entry));
    let typing = Rc::new(Cell::new(false));

    let commit_text: Rc<dyn Fn()> = {
        let state = state.clone();
        let text_entry = text_entry.clone();
        let popover = popover.clone();
        let canvas = canvas.clone();
        let typing = typing.clone();
        Rc::new(move || {
            let txt = text_entry.text().to_string();
            let mut st = state.borrow_mut();
            if let Some(pos) = st.pending_text.take() {
                if !txt.trim().is_empty() {
                    let width = st.thickness / st.scale;
                    let mut stroke = Stroke::new(ToolKind::Text, st.color, width, pos);
                    stroke.text = txt;
                    if let Ok(next) = clone_surface(st.current()) {
                        if let Ok(cr) = gtk4::cairo::Context::new(&next) {
                            render_stroke(&cr, &stroke);
                        }
                        st.commit(next);
                    }
                }
            }
            drop(st);
            typing.set(false);
            popover.popdown();
            canvas.queue_draw();
        })
    };
    {
        let commit_text = commit_text.clone();
        text_entry.connect_activate(move |_| commit_text());
    }
    {
        let typing = typing.clone();
        popover.connect_closed(move |_| typing.set(false));
    }

    let commit_stroke = {
        let state = state.clone();
        let canvas = canvas.clone();
        let status = status.clone();
        Rc::new(move |stroke: Stroke| {
            let mut st = state.borrow_mut();
            match clone_surface(st.current()) {
                Ok(next) => {
                    match gtk4::cairo::Context::new(&next) {
                        Ok(cr) => render_stroke(&cr, &stroke),
                        Err(e) => {
                            status.set_text(&format!("Draw failed: {e}"));
                            return;
                        }
                    }
                    st.commit(next);
                }
                Err(e) => {
                    status.set_text(&format!("Draw failed: {e}"));
                    return;
                }
            }
            drop(st);
            canvas.queue_draw();
        })
    };

    // ---------------- Drag gestures (strokes / region effects) ----------------
    let drag = gtk4::GestureDrag::new();
    drag.set_button(1);
    {
        let state = state.clone();
        let canvas = canvas.clone();
        drag.connect_drag_begin(move |_, sx, sy| {
            let mut st = state.borrow_mut();
            let tool = st.tool;
            if tool == ToolKind::Text || tool == ToolKind::Sticker || tool == ToolKind::GrabColor {
                return;
            }
            st.drag_widget_start = (sx, sy);
            let pos = st.widget_to_image(sx, sy);
            if tool.is_stroke() {
                let width = st.thickness / st.scale;
                let mut stroke = Stroke::new(tool, st.color, width, pos);
                if tool == ToolKind::Pencil || tool == ToolKind::Marker {
                    stroke.points = vec![pos];
                }
                st.active = Some(stroke);
                st.region_start = None;
                st.region_end = None;
            } else if tool.is_region_effect() {
                st.region_start = Some(pos);
                st.region_end = Some(pos);
                st.active = None;
            } else {
                return;
            }
            drop(st);
            canvas.queue_draw();
        });
    }
    {
        let state = state.clone();
        let canvas = canvas.clone();
        drag.connect_drag_update(move |_, ox, oy| {
            let mut st = state.borrow_mut();
            let (sx, sy) = st.drag_widget_start;
            let img = st.widget_to_image(sx + ox, sy + oy);
            let tool = st.tool;
            if tool.is_stroke() {
                if let Some(active) = st.active.as_mut() {
                    active.end = img;
                    if matches!(tool, ToolKind::Pencil | ToolKind::Marker) {
                        let last = active.points.last().copied().unwrap_or(img);
                        let dx = img.0 - last.0;
                        let dy = img.1 - last.1;
                        if dx * dx + dy * dy >= 1.0 {
                            active.points.push(img);
                        }
                    }
                }
            } else if tool.is_region_effect() {
                st.region_end = Some(img);
            }
            drop(st);
            canvas.queue_draw();
        });
    }
    {
        let state = state.clone();
        let canvas = canvas.clone();
        let status = status.clone();
        drag.connect_drag_end(move |_, _, _| {
            let mut st = state.borrow_mut();
            let tool = st.tool;
            let active = st.active.take();
            if let Some(stroke) = active {
                match clone_surface(st.current()) {
                    Ok(next) => {
                        match gtk4::cairo::Context::new(&next) {
                            Ok(cr) => render_stroke(&cr, &stroke),
                            Err(e) => {
                                status.set_text(&format!("Draw failed: {e}"));
                                return;
                            }
                        }
                        st.commit(next);
                    }
                    Err(e) => status.set_text(&format!("Draw failed: {e}")),
                }
            } else if let (Some(a), Some(b)) = (st.region_start.take(), st.region_end.take()) {
                st.region_start = None;
                st.region_end = None;
                let (w, h) = {
                    let cur = st.current();
                    (cur.width(), cur.height())
                };
                let (x, y, rw, rh) = selection_rect(a, b, w, h);
                if rw > 0 && rh > 0 {
                    if tool == ToolKind::Crop {
                        let cropped = crop_surface(st.current(), x, y, rw, rh);
                        match cropped {
                            Ok(s) => {
                                st.commit(s);
                                status.set_text(&format!("Cropped to {rw}×{rh}"));
                            }
                            Err(e) => status.set_text(&format!("Crop failed: {e}")),
                        }
                    } else {
                        let scale_inv = 1.0 / st.scale.max(0.01);
                        let radius = ((st.thickness * scale_inv) * 1.5).round().max(4.0) as i32;
                        let block = ((st.thickness * scale_inv) * 2.0).round().max(6.0) as i32;
                        match clone_surface(st.current()) {
                            Ok(mut next) => {
                                let res = match tool {
                                    ToolKind::Blur => blur_region(&mut next, x, y, rw, rh, radius),
                                    ToolKind::Pixelate => pixelate_region(&mut next, x, y, rw, rh, block),
                                    ToolKind::Invert => invert_region(&mut next, x, y, rw, rh),
                                    _ => Ok(()),
                                };
                                match res {
                                    Ok(()) => st.commit(next),
                                    Err(e) => status.set_text(&format!("Effect failed: {e}")),
                                }
                            }
                            Err(e) => status.set_text(&format!("Effect failed: {e}")),
                        }
                    }
                }
            }
            drop(st);
            canvas.queue_draw();
        });
    }
    canvas.add_controller(drag);

    // ---------------- Click gestures (text, sticker, grab color) ----------------
    let click = gtk4::GestureClick::new();
    click.set_button(1);
    {
        let state = state.clone();
        let canvas = canvas.clone();
        let popover = popover.clone();
        let text_entry = text_entry.clone();
        let typing = typing.clone();
        let commit_stroke = commit_stroke.clone();
        let status = status.clone();
        click.connect_released(move |_, _, wx, wy| {
            let tool = state.borrow().tool;
            match tool {
                ToolKind::Text => {
                    let mut st = state.borrow_mut();
                    let pos = st.widget_to_image(wx, wy);
                    st.pending_text = Some(pos);
                    drop(st);
                    typing.set(true);
                    text_entry.set_text("");
                    popover.set_pointing_to(Some(&gtk4::gdk::Rectangle::new(
                        wx as i32,
                        wy as i32,
                        1,
                        1,
                    )));
                    popover.popup();
                    text_entry.grab_focus();
                }
                ToolKind::Sticker => {
                    let st = state.borrow();
                    let pos = st.widget_to_image(wx, wy);
                    let width = st.thickness / st.scale;
                    let mut stroke = Stroke::new(ToolKind::Sticker, st.color, width, pos);
                    stroke.text = st.sticker.clone();
                    drop(st);
                    commit_stroke(stroke);
                }
                ToolKind::GrabColor => {
                    let mut st = state.borrow_mut();
                    let pos = st.widget_to_image(wx, wy);
                    let x = pos.0.round() as i32;
                    let y = pos.1.round() as i32;
                    let mut snapshot = match clone_surface(st.current()) {
                        Ok(s) => s,
                        Err(e) => {
                            status.set_text(&format!("Grab color failed: {e}"));
                            return;
                        }
                    };
                    match sample_pixel(&mut snapshot, x, y) {
                        Ok((r, g, b)) => {
                            st.color = (r, g, b);
                            let hex = Rgb::new(r, g, b).hex();
                            drop(st);
                            canvas.clipboard().set_text(&hex);
                            status.set_text(&format!("Picked {hex} — copied and set as drawing color"));
                        }
                        Err(e) => status.set_text(&format!("Grab color failed: {e}")),
                    }
                }
                _ => {}
            }
        });
    }
    canvas.add_controller(click);

    // ---------------- Top tool bar ----------------
    let tool_bar = gtk4::Box::new(gtk4::Orientation::Horizontal, 4);
    tool_bar.set_margin_start(8);
    tool_bar.set_margin_end(8);
    tool_bar.set_margin_top(8);
    tool_bar.set_margin_bottom(4);
    tool_bar.add_css_class("screenshot-toolbar");

    let tool_buttons: Rc<Vec<(ToolKind, gtk4::Button)>> = Rc::new({
        let defs: [(&str, ToolKind, &str); 13] = [
            ("Pencil", ToolKind::Pencil, "Freehand pencil (P)"),
            ("Marker", ToolKind::Marker, "Highlighter marker (M)"),
            ("Line", ToolKind::Line, "Straight line (L)"),
            ("Arrow", ToolKind::Arrow, "Arrow (A)"),
            ("Box", ToolKind::Rectangle, "Rectangle (R)"),
            ("Circle", ToolKind::Ellipse, "Ellipse (E)"),
            ("Text", ToolKind::Text, "Text (T)"),
            ("Sticker", ToolKind::Sticker, "Sticker stamp (S)"),
            ("Blur", ToolKind::Blur, "Blur region (B)"),
            ("Pixelate", ToolKind::Pixelate, "Pixelate region (X)"),
            ("Invert", ToolKind::Invert, "Invert colors in region (I)"),
            ("Crop", ToolKind::Crop, "Crop image to region (O)"),
            ("Grab color", ToolKind::GrabColor, "Pick a color from the image (G)"),
        ];
        let mut out = Vec::new();
        for (label, kind, tip) in defs {
            let btn = gtk4::Button::with_label(label);
            btn.set_tooltip_text(Some(tip));
            btn.add_css_class("flat");
            btn.add_css_class("screenshot-tool-btn");
            if kind == ToolKind::Pencil {
                btn.add_css_class("screenshot-tool-active");
            }
            out.push((kind, btn));
        }
        out
    });
    for (kind, btn) in tool_buttons.iter() {
        let kind = *kind;
        let state = state.clone();
        let tool_buttons = tool_buttons.clone();
        btn.connect_clicked(move |_| {
            state.borrow_mut().tool = kind;
            for (k, b) in tool_buttons.iter() {
                if *k == kind {
                    b.add_css_class("screenshot-tool-active");
                } else {
                    b.remove_css_class("screenshot-tool-active");
                }
            }
        });
        tool_bar.append(btn);
    }
    root.append(&tool_bar);

    // ---------------- Style bar (colors, thickness, sticker) ----------------
    let style_bar = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
    style_bar.set_margin_start(8);
    style_bar.set_margin_end(8);
    style_bar.set_margin_top(4);
    style_bar.set_margin_bottom(4);

    let palette: [(&str, (f64, f64, f64)); 8] = [
        ("Red", (0.95, 0.26, 0.21)),
        ("Orange", (1.0, 0.55, 0.0)),
        ("Yellow", (0.98, 0.82, 0.15)),
        ("Green", (0.30, 0.78, 0.35)),
        ("Blue", (0.20, 0.52, 0.95)),
        ("Purple", (0.62, 0.36, 0.92)),
        ("White", (1.0, 1.0, 1.0)),
        ("Black", (0.05, 0.05, 0.05)),
    ];
    for (name, color) in palette {
        let swatch = gtk4::DrawingArea::new();
        swatch.set_size_request(18, 18);
        swatch.set_draw_func(move |_, cr, w, h| {
            cr.set_source_rgb(color.0, color.1, color.2);
            cr.rectangle(0.0, 0.0, w as f64, h as f64);
            let _ = cr.fill();
        });
        let btn = gtk4::Button::new();
        btn.set_child(Some(&swatch));
        btn.set_tooltip_text(Some(&format!("{name} {}", Rgb::new(color.0, color.1, color.2).hex())));
        btn.add_css_class("flat");
        btn.add_css_class("screenshot-swatch-btn");
        let state = state.clone();
        btn.connect_clicked(move |_| {
            state.borrow_mut().color = color;
        });
        style_bar.append(&btn);
    }

    let color_dialog = gtk4::ColorDialog::new();
    color_dialog.set_with_alpha(false);
    let custom_color = gtk4::ColorDialogButton::new(Some(color_dialog));
    custom_color.set_tooltip_text(Some("Custom color"));
    {
        let state = state.clone();
        custom_color.connect_rgba_notify(move |b| {
            let c = b.rgba();
            state.borrow_mut().color = (c.red() as f64, c.green() as f64, c.blue() as f64);
        });
    }
    style_bar.append(&custom_color);

    style_bar.append(&gtk4::Label::new(Some("Size")));
    let size_spin = gtk4::SpinButton::with_range(1.0, 24.0, 1.0);
    size_spin.set_value(3.0);
    size_spin.set_tooltip_text(Some("Stroke width / text size / effect strength"));
    {
        let state = state.clone();
        size_spin.connect_value_changed(move |s| {
            state.borrow_mut().thickness = s.value();
        });
    }
    style_bar.append(&size_spin);

    style_bar.append(&gtk4::Label::new(Some("Sticker")));
    let sticker_box = gtk4::DropDown::from_strings(&STICKERS);
    {
        let state = state.clone();
        sticker_box.connect_selected_notify(move |c| {
            if let Some(t) = STICKERS.get(c.selected() as usize) {
                state.borrow_mut().sticker = t.to_string();
            }
        });
    }
    style_bar.append(&sticker_box);
    root.append(&style_bar);

    root.append(&canvas);

    // ---------------- Bottom action bar ----------------
    let action_bar = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
    action_bar.set_margin_start(8);
    action_bar.set_margin_end(8);
    action_bar.set_margin_top(6);
    action_bar.set_margin_bottom(8);
    action_bar.add_css_class("screenshot-toolbar");

    let btn_undo = gtk4::Button::with_label("Undo");
    let btn_redo = gtk4::Button::with_label("Redo");
    let btn_copy = gtk4::Button::with_label("Copy");
    btn_copy.add_css_class("suggested-action");
    let btn_save = gtk4::Button::with_label("Save");
    let btn_save_as = gtk4::Button::with_label("Save As");
    let btn_pin = gtk4::Button::with_label("Pin");
    let btn_upload = gtk4::Button::with_label("Upload");
    let btn_folder = gtk4::Button::with_label("Folder");
    let btn_close = gtk4::Button::with_label("Close");
    btn_undo.set_tooltip_text(Some("Undo (Ctrl+Z)"));
    btn_redo.set_tooltip_text(Some("Redo (Ctrl+Shift+Z)"));
    btn_copy.set_tooltip_text(Some("Copy annotated image to clipboard (Ctrl+C)"));
    btn_save.set_tooltip_text(Some("Save to the configured folder (Ctrl+S)"));
    btn_save_as.set_tooltip_text(Some("Choose file name and location (Ctrl+Shift+S)"));
    btn_pin.set_tooltip_text(Some("Open a pinned copy window (Esc closes it)"));
    btn_upload.set_tooltip_text(Some("Upload to Imgur (needs screenshot.imgur_client_id in config)"));
    btn_folder.set_tooltip_text(Some("Open the screenshots folder"));
    btn_close.set_tooltip_text(Some("Close the editor (Esc)"));

    for b in [&btn_undo, &btn_redo, &btn_copy, &btn_save, &btn_save_as, &btn_pin, &btn_upload, &btn_folder, &btn_close] {
        b.add_css_class("flat");
        action_bar.append(b);
    }
    action_bar.append(&status);
    root.append(&action_bar);
    window.set_child(Some(&root));

    // ---------------- Actions ----------------
    let do_undo: Rc<dyn Fn()> = {
        let state = state.clone();
        let canvas = canvas.clone();
        Rc::new(move || {
            if state.borrow_mut().undo() {
                canvas.queue_draw();
            }
        })
    };
    let do_redo: Rc<dyn Fn()> = {
        let state = state.clone();
        let canvas = canvas.clone();
        Rc::new(move || {
            if state.borrow_mut().redo() {
                canvas.queue_draw();
            }
        })
    };
    let do_copy: Rc<dyn Fn()> = {
        let state = state.clone();
        let window = window.clone();
        let status = status.clone();
        Rc::new(move || {
            let st = state.borrow();
            match copy_surface(&window, st.current()) {
                Ok(()) => status.set_text("Copied annotated image to clipboard"),
                Err(e) => status.set_text(&format!("Copy failed: {e}")),
            }
        })
    };
    let do_save: Rc<dyn Fn()> = {
        let state = state.clone();
        let config = config.clone();
        let status = status.clone();
        Rc::new(move || {
            let st = state.borrow();
            match save_to_default(st.current(), &config) {
                Ok(p) => status.set_text(&format!("Saved {}", p.display())),
                Err(e) => status.set_text(&format!("Save failed: {e}")),
            }
        })
    };
    let do_save_as: Rc<dyn Fn()> = {
        let state = state.clone();
        let config = config.clone();
        let status = status.clone();
        let window = window.clone();
        Rc::new(move || {
            let snapshot = clone_surface(state.borrow().current());
            let snapshot = match snapshot {
                Ok(s) => s,
                Err(e) => {
                    status.set_text(&format!("Save failed: {e}"));
                    return;
                }
            };
            let dir = config.borrow().screenshot.resolved_save_dir();
            let dialog = gtk4::FileDialog::new();
            dialog.set_title("Save Screenshot");
            dialog.set_initial_name(Some(&default_file_name()));
            dialog.set_initial_folder(Some(&gtk4::gio::File::for_path(&dir)));
            let filter = gtk4::FileFilter::new();
            filter.set_name(Some("PNG image"));
            filter.add_suffix("png");
            dialog.set_default_filter(Some(&filter));
            let status = status.clone();
            dialog.save(Some(&window), gtk4::gio::Cancellable::NONE, move |res| match res {
                Ok(file) => match file.path() {
                    Some(path) => match save_png(&snapshot, &path) {
                        Ok(()) => status.set_text(&format!("Saved {}", path.display())),
                        Err(e) => status.set_text(&format!("Save failed: {e}")),
                    },
                    None => status.set_text("Save failed: unsupported location"),
                },
                Err(e) => {
                    if !e.matches(gtk4::gio::IOErrorEnum::Cancelled) {
                        status.set_text(&format!("Save failed: {e}"));
                    }
                }
            });
        })
    };
    let do_pin: Rc<dyn Fn()> = {
        let state = state.clone();
        let window = window.clone();
        let status = status.clone();
        Rc::new(move || match clone_surface(state.borrow().current()) {
            Ok(s) => {
                pin_surface(&window, s);
                status.set_text("Pinned a copy — press Esc in that window to close it");
            }
            Err(e) => status.set_text(&format!("Pin failed: {e}")),
        })
    };
    let do_folder: Rc<dyn Fn()> = {
        let config = config.clone();
        let status = status.clone();
        Rc::new(move || {
            let dir = config.borrow().screenshot.resolved_save_dir();
            if let Err(e) = open_folder(&dir) {
                status.set_text(&format!("Could not open folder: {e}"));
            }
        })
    };
    let do_upload: Rc<dyn Fn()> = {
        let state = state.clone();
        let config = config.clone();
        let status = status.clone();
        let btn_upload = btn_upload.clone();
        let window = window.clone();
        Rc::new(move || {
            let client_id = config.borrow().screenshot.imgur_client_id.trim().to_string();
            if client_id.is_empty() {
                status.set_text("Set screenshot.imgur_client_id in ~/.config/rtool/config.json to upload");
                return;
            }
            let png = match surface_to_png(state.borrow().current()) {
                Ok(b) => b,
                Err(e) => {
                    status.set_text(&format!("Upload failed: {e}"));
                    return;
                }
            };
            btn_upload.set_sensitive(false);
            status.set_text("Uploading to Imgur…");
            let status = status.clone();
            let btn = btn_upload.clone();
            let window = window.clone();
            let (tx, rx) = mpsc::channel::<Result<String, String>>();
            std::thread::spawn(move || {
                let _ = tx.send(upload_imgur(&client_id, &png));
            });
            glib::timeout_add_local(Duration::from_millis(100), move || match rx.try_recv() {
                Ok(Ok(link)) => {
                    window.clipboard().set_text(&link);
                    status.set_text(&format!("Uploaded (link copied): {link}"));
                    btn.set_sensitive(true);
                    glib::ControlFlow::Break
                }
                Ok(Err(e)) => {
                    status.set_text(&format!("Upload failed: {e}"));
                    btn.set_sensitive(true);
                    glib::ControlFlow::Break
                }
                Err(mpsc::TryRecvError::Empty) => glib::ControlFlow::Continue,
                Err(mpsc::TryRecvError::Disconnected) => {
                    status.set_text("Upload failed unexpectedly");
                    btn.set_sensitive(true);
                    glib::ControlFlow::Break
                }
            });
        })
    };

    {
        let f = do_undo.clone();
        btn_undo.connect_clicked(move |_| f());
    }
    {
        let f = do_redo.clone();
        btn_redo.connect_clicked(move |_| f());
    }
    {
        let f = do_copy.clone();
        btn_copy.connect_clicked(move |_| f());
    }
    {
        let f = do_save.clone();
        btn_save.connect_clicked(move |_| f());
    }
    {
        let f = do_save_as.clone();
        btn_save_as.connect_clicked(move |_| f());
    }
    {
        let f = do_pin.clone();
        btn_pin.connect_clicked(move |_| f());
    }
    {
        let f = do_upload.clone();
        btn_upload.connect_clicked(move |_| f());
    }
    {
        let f = do_folder.clone();
        btn_folder.connect_clicked(move |_| f());
    }
    {
        let w = window.clone();
        btn_close.connect_clicked(move |_| w.close());
    }

    // ---------------- Editor keyboard shortcuts ----------------
    let key = gtk4::EventControllerKey::new();
    key.set_propagation_phase(gtk4::PropagationPhase::Capture);
    {
        let state = state.clone();
        let tool_buttons = tool_buttons.clone();
        let typing = typing.clone();
        let window = window.clone();
        let do_undo = do_undo.clone();
        let do_redo = do_redo.clone();
        let do_copy = do_copy.clone();
        let do_save = do_save.clone();
        let do_save_as = do_save_as.clone();
        key.connect_key_pressed(move |_, keyval, _, mods| {
            if typing.get() {
                return glib::Propagation::Proceed;
            }
            use gtk4::gdk::{Key, ModifierType};
            let ctrl = mods.contains(ModifierType::CONTROL_MASK);
            let shift = mods.contains(ModifierType::SHIFT_MASK);
            let other = mods.intersects(ModifierType::ALT_MASK | ModifierType::SUPER_MASK);
            if ctrl && !other {
                let lower = keyval.to_lower();
                if lower == Key::c && !shift {
                    do_copy();
                    return glib::Propagation::Stop;
                }
                if lower == Key::s {
                    if shift {
                        do_save_as();
                    } else {
                        do_save();
                    }
                    return glib::Propagation::Stop;
                }
                if lower == Key::z {
                    if shift {
                        do_redo();
                    } else {
                        do_undo();
                    }
                    return glib::Propagation::Stop;
                }
                if lower == Key::y && !shift {
                    do_redo();
                    return glib::Propagation::Stop;
                }
                return glib::Propagation::Proceed;
            }
            if other || ctrl {
                return glib::Propagation::Proceed;
            }
            if keyval == Key::Escape {
                window.close();
                return glib::Propagation::Stop;
            }
            let tool = match keyval.to_unicode().map(|c| c.to_ascii_uppercase()) {
                Some('P') => Some(ToolKind::Pencil),
                Some('M') => Some(ToolKind::Marker),
                Some('L') => Some(ToolKind::Line),
                Some('A') => Some(ToolKind::Arrow),
                Some('R') => Some(ToolKind::Rectangle),
                Some('E') => Some(ToolKind::Ellipse),
                Some('T') => Some(ToolKind::Text),
                Some('S') => Some(ToolKind::Sticker),
                Some('B') => Some(ToolKind::Blur),
                Some('X') => Some(ToolKind::Pixelate),
                Some('I') => Some(ToolKind::Invert),
                Some('O') => Some(ToolKind::Crop),
                Some('G') => Some(ToolKind::GrabColor),
                _ => None,
            };
            if let Some(kind) = tool {
                state.borrow_mut().tool = kind;
                for (k, b) in tool_buttons.iter() {
                    if *k == kind {
                        b.add_css_class("screenshot-tool-active");
                    } else {
                        b.remove_css_class("screenshot-tool-active");
                    }
                }
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        });
    }
    window.add_controller(key);

    window.present();
}

/// Pinned copy window. Wayland has no always-on-top API in GTK4, so this is a
/// separate window; on compositors that stack transient windows on top it
/// stays above the editor. Esc closes it.
fn pin_surface(parent: &gtk4::Window, surface: gtk4::cairo::ImageSurface) {
    let w = surface.width().max(1);
    let h = surface.height().max(1);
    let win = gtk4::Window::new();
    win.set_title(Some("rtool — Pinned screenshot (Esc closes)"));
    win.set_transient_for(Some(parent));
    win.set_default_size(w.min(1200), h.min(800));

    let surface = Rc::new(surface);
    let area = gtk4::DrawingArea::new();
    area.set_hexpand(true);
    area.set_vexpand(true);
    {
        let surface = surface.clone();
        area.set_draw_func(move |_, cr, dw, dh| {
            let iw = surface.width() as f64;
            let ih = surface.height() as f64;
            if iw <= 0.0 || ih <= 0.0 {
                return;
            }
            let scale = (dw as f64 / iw).min(dh as f64 / ih);
            let ox = (dw as f64 - iw * scale) / 2.0;
            let oy = (dh as f64 - ih * scale) / 2.0;
            let _ = cr.save();
            let _ = cr.translate(ox, oy);
            let _ = cr.scale(scale, scale);
            let _ = cr.set_source_surface(&*surface, 0.0, 0.0);
            let _ = cr.paint();
            let _ = cr.restore();
        });
    }
    win.set_child(Some(&area));

    let key = gtk4::EventControllerKey::new();
    let win_ref = win.clone();
    key.connect_key_pressed(move |_, keyval, _, _| {
        if keyval == gtk4::gdk::Key::Escape {
            win_ref.close();
            glib::Propagation::Stop
        } else {
            glib::Propagation::Proceed
        }
    });
    win.add_controller(key);
    win.present();
}

fn upload_imgur(client_id: &str, png: &[u8]) -> Result<String, String> {
    let tmp = std::env::temp_dir().join(format!("rtool-upload-{}.png", std::process::id()));
    std::fs::write(&tmp, png).map_err(|e| format!("write temp png: {e}"))?;
    let out = std::process::Command::new("curl")
        .args([
            "-sS",
            "--max-time",
            "30",
            "-X",
            "POST",
            "-H",
            &format!("Authorization: Client-ID {client_id}"),
            "-F",
            &format!("image=@{}", tmp.display()),
            "https://api.imgur.com/3/image",
        ])
        .output();
    let _ = std::fs::remove_file(&tmp);
    let out = out.map_err(|e| format!("start curl: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "curl failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    let body = String::from_utf8_lossy(&out.stdout);
    parse_imgur_link(&body)
}

fn parse_imgur_link(body: &str) -> Result<String, String> {
    let v: serde_json::Value = serde_json::from_str(body).map_err(|e| format!("bad response: {e}"))?;
    if let Some(err) = v.pointer("/data/error") {
        if !err.is_null() {
            let msg = v
                .pointer("/data/error/message")
                .and_then(|m| m.as_str())
                .unwrap_or("Imgur rejected the upload");
            return Err(msg.to_string());
        }
    }
    v.pointer("/data/link")
        .and_then(|l| l.as_str())
        .map(|s| s.to_string())
        .ok_or_else(|| "no link in Imgur response".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn imgur_link_parsed_and_errors_surface() {
        assert_eq!(
            parse_imgur_link(r#"{"data":{"link":"https://i.imgur.com/abc.png"},"success":true}"#),
            Ok("https://i.imgur.com/abc.png".to_string())
        );
        assert!(parse_imgur_link(r#"{"data":{"error":{"message":"Invalid client"}},"success":false}"#)
            .unwrap_err()
            .contains("Invalid client"));
        assert!(parse_imgur_link("not json").is_err());
    }

    #[test]
    fn default_file_name_is_png() {
        let n = default_file_name();
        assert!(n.starts_with("rtool-") && n.ends_with(".png"));
    }
}
