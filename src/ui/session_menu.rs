use crate::session::Session;
use gtk::prelude::*;
use std::rc::Rc;

pub fn build_session_menu<F>(sessions: &[Session], on_select: F) -> gtk::Box
where
    F: Fn(usize) + 'static,
{
    let container = gtk::Box::new(gtk::Orientation::Vertical, 4);
    container.add_css_class("banagreet-session-menu");
    container.set_halign(gtk::Align::Start);
    container.set_valign(gtk::Align::End);

    if sessions.is_empty() {
        container.append(&gtk::Label::new(Some("No session found")));
        return container;
    }

    let names = sessions
        .iter()
        .map(|s| s.name.as_str())
        .collect::<Vec<&str>>();
    let dropdown = gtk::DropDown::from_strings(&names);
    dropdown.set_selected(0);

    let cb: Rc<dyn Fn(usize)> = Rc::new(on_select);
    dropdown.connect_selected_notify(move |d| {
        cb(d.selected() as usize);
    });

    container.append(&dropdown);
    container
}
