use crate::power::PowerAction;
use gtk::prelude::*;
use std::rc::Rc;

pub fn build_power_menu<F>(on_action: F) -> gtk::MenuButton
where
    F: Fn(PowerAction) + 'static,
{
    let menu_button = gtk::MenuButton::new();
    menu_button.set_icon_name("system-shutdown-symbolic");
    menu_button.add_css_class("banagreet-power-btn");
    menu_button.set_halign(gtk::Align::End);
    menu_button.set_valign(gtk::Align::Start);

    let popover = gtk::Popover::new();
    let box_ = gtk::Box::new(gtk::Orientation::Vertical, 6);

    let callback: Rc<dyn Fn(PowerAction)> = Rc::new(on_action);

    box_.append(&action_button(
        "Shutdown",
        PowerAction::Shutdown,
        callback.clone(),
    ));
    box_.append(&action_button(
        "Reboot",
        PowerAction::Reboot,
        callback.clone(),
    ));
    box_.append(&action_button("Suspend", PowerAction::Suspend, callback));

    popover.set_child(Some(&box_));
    menu_button.set_popover(Some(&popover));
    menu_button
}

fn action_button(
    label: &str,
    action: PowerAction,
    callback: Rc<dyn Fn(PowerAction)>,
) -> gtk::Button {
    let button = gtk::Button::with_label(label);
    button.set_halign(gtk::Align::Fill);
    button.connect_clicked(move |_| callback(action));
    button
}
