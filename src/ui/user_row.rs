use crate::users::UserInfo;
use adw::Avatar;
use gtk::prelude::*;
use std::rc::Rc;

pub fn build_user_row<F>(users: &[UserInfo], on_select: F) -> gtk::Box
where
    F: Fn(String) + 'static,
{
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 16);
    row.add_css_class("banagreet-user-row");
    row.set_halign(gtk::Align::Center);

    let callback: Rc<dyn Fn(String)> = Rc::new(on_select);

    for user in users {
        let item = gtk::Box::new(gtk::Orientation::Vertical, 8);
        item.set_halign(gtk::Align::Center);

        let avatar = Avatar::new(64, Some(&user.display_name), true);
        avatar.add_css_class("banagreet-avatar");

        if let Some(path) = &user.avatar_path {
            if let Ok(texture) = gtk::gdk::Texture::from_file(&gtk::gio::File::for_path(path)) {
                avatar.set_custom_image(Some(&texture));
            }
        }

        let label = gtk::Label::new(Some(&user.display_name));
        label.add_css_class("banagreet-username");

        let button = gtk::Button::new();
        button.set_child(Some(&avatar));
        button.set_has_frame(false);
        button.add_css_class("flat");

        {
            let username = user.username.clone();
            let cb = callback.clone();
            button.connect_clicked(move |_| cb(username.clone()));
        }

        item.append(&button);
        item.append(&label);
        row.append(&item);
    }

    row
}
