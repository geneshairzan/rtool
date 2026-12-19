//! Root window: header bar (the only close affordance), a tool sidebar,
//! and a stack of tool views.

use std::rc::Rc;

use gtk4::prelude::*;
use libadwaita::prelude::*;

use crate::tools;

pub struct MainWindow {
    window: libadwaita::ApplicationWindow,
}

impl MainWindow {
    pub fn new(app: &libadwaita::Application) -> Self {
        let window = libadwaita::ApplicationWindow::new(app);
        window.set_title(Some("Toolbox"));
        window.set_default_size(760, 560);

        let root = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        let header = libadwaita::HeaderBar::new();
        root.append(&header);

        let body = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);

        // Sidebar lists tools; selecting one switches the stack.
        let sidebar = gtk4::ListBox::new();
        sidebar.add_css_class("navigation-sidebar");
        sidebar.set_width_request(160);

        let stack = gtk4::Stack::new();
        stack.set_transition_type(gtk4::StackTransitionType::Crossfade);
        stack.set_hexpand(true);
        stack.set_vexpand(true);

        let tools = tools::all();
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

        // Rule: the window only ever closes via the header-bar close button.
        // Picking a color, switching tools or errors never quit the app.
        window.connect_close_request(move |_| glib::Propagation::Proceed);

        Self { window }
    }

    pub fn present(&self) {
        self.window.present();
    }
}
