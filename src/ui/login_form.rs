use crate::client::AuthMessageType;
use gtk::prelude::*;

pub struct LoginForm {
    pub revealer: gtk::Revealer,
    prompt_label: gtk::Label,
    password_entry: gtk::PasswordEntry,
    text_entry: gtk::Entry,
    stack: gtk::Stack,
    error_label: gtk::Label,
    submit_btn: gtk::Button,
    back_btn: gtk::Button,
}

impl Default for LoginForm {
    fn default() -> Self {
        Self::new()
    }
}

impl LoginForm {
    pub fn new() -> Self {
        let revealer = gtk::Revealer::new();
        revealer.set_transition_type(gtk::RevealerTransitionType::SlideUp);
        revealer.set_transition_duration(220);
        revealer.set_halign(gtk::Align::Center);

        let container = gtk::Box::new(gtk::Orientation::Vertical, 8);
        container.add_css_class("banagreet-login-form");

        let prompt_label = gtk::Label::new(Some("Password:"));
        prompt_label.set_halign(gtk::Align::Start);

        let stack = gtk::Stack::new();
        let password_entry = gtk::PasswordEntry::new();
        password_entry.add_css_class("banagreet-password-entry");
        password_entry.set_show_peek_icon(true);
        password_entry.set_placeholder_text(Some("Password"));

        let text_entry = gtk::Entry::new();
        text_entry.add_css_class("banagreet-password-entry");
        text_entry.set_placeholder_text(Some("Input"));

        stack.add_named(&password_entry, Some("secret"));
        stack.add_named(&text_entry, Some("visible"));
        stack.set_visible_child_name("secret");

        let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let submit_btn = gtk::Button::with_label("Login");
        let back_btn = gtk::Button::with_label("Back");
        buttons.append(&submit_btn);
        buttons.append(&back_btn);

        let error_label = gtk::Label::new(None);
        error_label.add_css_class("banagreet-error");
        error_label.set_halign(gtk::Align::Start);
        error_label.set_visible(false);

        container.append(&prompt_label);
        container.append(&stack);
        container.append(&buttons);
        container.append(&error_label);
        revealer.set_child(Some(&container));

        Self {
            revealer,
            prompt_label,
            password_entry,
            text_entry,
            stack,
            error_label,
            submit_btn,
            back_btn,
        }
    }

    pub fn show(&self) {
        self.revealer.set_reveal_child(true);
        self.password_entry.grab_focus();
    }

    pub fn hide(&self) {
        self.revealer.set_reveal_child(false);
        self.error_label.set_visible(false);
        self.clear();
    }

    pub fn set_prompt(&self, text: &str, kind: AuthMessageType) {
        self.prompt_label.set_text(text);
        match kind {
            AuthMessageType::Secret => {
                self.stack.set_visible_child_name("secret");
                self.password_entry.grab_focus();
            }
            AuthMessageType::Visible => {
                self.stack.set_visible_child_name("visible");
                self.text_entry.grab_focus();
            }
            AuthMessageType::Info | AuthMessageType::Error => {
                self.stack.set_visible_child_name("visible");
                self.text_entry.set_text("");
            }
        }
    }

    pub fn show_error(&self, text: &str) {
        self.error_label.set_text(text);
        self.error_label.set_visible(true);
        self.revealer.add_css_class("banagreet-shake");
        let revealer = self.revealer.clone();
        gtk::glib::timeout_add_local_once(std::time::Duration::from_millis(520), move || {
            revealer.remove_css_class("banagreet-shake");
        });
    }

    pub fn clear(&self) {
        self.password_entry.set_text("");
        self.text_entry.set_text("");
    }

    pub fn connect_submit<F>(&self, on_submit: F)
    where
        F: Fn(String) + Clone + 'static,
    {
        let callback = on_submit.clone();
        let stack = self.stack.clone();
        let password_entry = self.password_entry.clone();
        let text_entry = self.text_entry.clone();
        self.submit_btn.connect_clicked(move |_| {
            if stack.visible_child_name().as_deref() == Some("secret") {
                callback(password_entry.text().to_string());
            } else {
                callback(text_entry.text().to_string());
            }
        });

        let callback = on_submit.clone();
        let stack = self.stack.clone();
        let text_entry = self.text_entry.clone();
        self.password_entry.connect_activate(move |entry| {
            if stack.visible_child_name().as_deref() == Some("secret") {
                callback(entry.text().to_string());
            } else {
                callback(text_entry.text().to_string());
            }
        });

        let callback = on_submit;
        let stack = self.stack.clone();
        let password_entry = self.password_entry.clone();
        self.text_entry.connect_activate(move |entry| {
            if stack.visible_child_name().as_deref() == Some("visible") {
                callback(entry.text().to_string());
            } else {
                callback(password_entry.text().to_string());
            }
        });
    }

    pub fn connect_cancel<F>(&self, on_cancel: F)
    where
        F: Fn() + Clone + 'static,
    {
        let on_cancel_click = on_cancel.clone();
        self.back_btn.connect_clicked(move |_| on_cancel_click());

        let on_cancel_key = on_cancel;
        let key_controller = gtk::EventControllerKey::new();
        key_controller.connect_key_pressed(move |_, key, _, _| {
            if key == gtk::gdk::Key::Escape {
                on_cancel_key();
                gtk::glib::Propagation::Stop
            } else {
                gtk::glib::Propagation::Proceed
            }
        });
        self.revealer.add_controller(key_controller);
    }
}
