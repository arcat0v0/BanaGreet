use chrono::Local;
use gtk::prelude::*;

pub fn build_clock() -> gtk::Box {
    let container = gtk::Box::new(gtk::Orientation::Vertical, 4);
    container.set_halign(gtk::Align::Center);

    let time_label = gtk::Label::new(None);
    time_label.add_css_class("banagreet-clock");
    let date_label = gtk::Label::new(None);
    date_label.add_css_class("banagreet-date");

    update_time(&time_label, &date_label);

    {
        let time_label = time_label.clone();
        let date_label = date_label.clone();
        gtk::glib::timeout_add_seconds_local(1, move || {
            update_time(&time_label, &date_label);
            gtk::glib::ControlFlow::Continue
        });
    }

    container.append(&time_label);
    container.append(&date_label);
    container
}

fn update_time(time_label: &gtk::Label, date_label: &gtk::Label) {
    let now = Local::now();
    time_label.set_text(&now.format("%H:%M").to_string());
    date_label.set_text(&now.format("%A, %B %d").to_string());
}
