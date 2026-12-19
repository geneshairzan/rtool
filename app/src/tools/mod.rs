//! Tool registry. A "tool" is one pane in rtool. Adding a tool means
//! implementing [`Tool`] and appending it in [`all`].

pub mod color_picker;
pub mod screenshot;

use std::cell::RefCell;
use std::rc::Rc;

use crate::config::AppConfig;

pub trait Tool {
    fn name(&self) -> &'static str;
    fn icon(&self) -> &'static str;
    fn view(&self) -> gtk4::Widget;
    /// Keyboard shortcut id and the action it triggers, if the tool has one.
    fn shortcut(&self) -> Option<(&'static str, Rc<dyn Fn()>)> {
        None
    }
}

/// Every tool, in sidebar order. New tools go here.
pub fn all(
    window: &libadwaita::ApplicationWindow,
    config: Rc<RefCell<AppConfig>>,
) -> Vec<Box<dyn Tool>> {
    vec![
        Box::new(color_picker::ColorPickerTool::new(window)),
        Box::new(screenshot::ScreenshotTool::new(window, config)),
    ]
}
