//! Tool registry. A "tool" is one pane in rtool. Adding a tool means
//! implementing [`Tool`] and appending it in [`all`].

pub mod color_picker;

pub trait Tool {
    fn name(&self) -> &'static str;
    fn icon(&self) -> &'static str;
    fn view(&self) -> gtk4::Widget;
}

/// Every tool, in sidebar order. New tools go here.
pub fn all(window: &libadwaita::ApplicationWindow) -> Vec<Box<dyn Tool>> {
    vec![Box::new(color_picker::ColorPickerTool::new(window))]
}
