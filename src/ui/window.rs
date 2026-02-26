use crate::auth::{AuthClient, AuthEvent, AuthManager, AuthState};
use crate::client::{AuthMessageType, GreetdClient, Response};
use crate::power::PowerManager;
use crate::session::{session_env, Session};
use crate::ui::{clock, login_form::LoginForm, power_menu, session_menu, user_row};
use crate::users::UserInfo;
use adw::prelude::*;
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

/// How the wallpaper image is scaled to fit the screen.
#[derive(Debug, Clone, Default)]
pub enum WallpaperMode {
    /// Scale to fill the entire screen, cropping if needed (default).
    #[default]
    Fill,
    /// Scale to fit within the screen, preserving aspect ratio (may letterbox).
    Fit,
    /// Display at original size, centered.
    Center,
    /// Stretch to fill, ignoring aspect ratio.
    Stretch,
}

pub struct WindowConfig {
    pub demo: bool,
    pub users: Vec<UserInfo>,
    pub sessions: Vec<Session>,
    pub wallpaper: Option<PathBuf>,
    pub wallpaper_mode: WallpaperMode,
}

pub fn build(app: &adw::Application, config: WindowConfig) -> adw::ApplicationWindow {
    let window = adw::ApplicationWindow::new(app);
    window.set_title(Some("BanaGreet"));
    window.set_decorated(false);
    window.fullscreen();

    load_css();

    let toast_overlay = adw::ToastOverlay::new();
    let overlay = gtk::Overlay::new();
    toast_overlay.set_child(Some(&overlay));

    let background = gtk::Picture::new();
    background.set_hexpand(true);
    background.set_vexpand(true);
    match config.wallpaper_mode {
        WallpaperMode::Fill => {
            background.set_can_shrink(true);
            background.set_keep_aspect_ratio(false);
        }
        WallpaperMode::Fit => {
            background.set_can_shrink(true);
            background.set_keep_aspect_ratio(true);
        }
        WallpaperMode::Center => {
            background.set_can_shrink(false);
            background.set_keep_aspect_ratio(true);
        }
        WallpaperMode::Stretch => {
            background.set_can_shrink(true);
            background.set_keep_aspect_ratio(false);
        }
    }
    if let Some(texture) = load_wallpaper(&config.wallpaper, &config.wallpaper_mode) {
        background.set_paintable(Some(&texture));
    }
    background.add_css_class("banagreet-background");
    overlay.set_child(Some(&background));

    let content = gtk::Box::new(gtk::Orientation::Vertical, 16);
    content.set_hexpand(true);
    content.set_vexpand(true);
    content.set_margin_top(32);
    content.set_margin_bottom(24);
    content.set_margin_start(24);
    content.set_margin_end(24);
    overlay.add_overlay(&content);

    let clock_widget = clock::build_clock();
    content.append(&clock_widget);

    let center = gtk::Box::new(gtk::Orientation::Vertical, 8);
    center.set_vexpand(true);
    center.set_valign(gtk::Align::Center);
    center.set_halign(gtk::Align::Center);
    content.append(&center);

    let login_form = Rc::new(LoginForm::new());
    center.append(&login_form.revealer);

    let selected_session = Rc::new(RefCell::new(0_usize));
    let session_menu_widget = {
        let selected_session = selected_session.clone();
        session_menu::build_session_menu(&config.sessions, move |idx| {
            *selected_session.borrow_mut() = idx;
        })
    };
    overlay.add_overlay(&session_menu_widget);

    let selected_user = Rc::new(RefCell::new(String::new()));
    let runtime = Rc::new(tokio::runtime::Runtime::new().expect("create tokio runtime"));
    let auth_backend: Rc<RefCell<Option<AuthBackend>>> = Rc::new(RefCell::new(None));

    let user_row_widget = {
        let login_form = login_form.clone();
        let selected_user = selected_user.clone();
        let auth_backend = auth_backend.clone();
        let runtime = runtime.clone();
        let toast_overlay = toast_overlay.clone();
        let sessions = config.sessions.clone();
        let selected_session = selected_session.clone();
        let app = app.clone();
        let demo = config.demo;

        user_row::build_user_row(&config.users, move |username| {
            *selected_user.borrow_mut() = username.clone();
            *auth_backend.borrow_mut() = Some(if demo {
                AuthBackend::Demo(AuthManager::new(DemoAuthClient::default()))
            } else {
                AuthBackend::Real(AuthManager::new(RealAuthClient::default()))
            });

            if let Some(backend) = auth_backend.borrow_mut().as_mut() {
                let result = runtime.block_on(async {
                    backend
                        .handle_event(AuthEvent::StartAuth {
                            username: username.clone(),
                        })
                        .await
                });
                match result {
                    Ok(state) => {
                        apply_state(&login_form, &state);
                        if matches!(state, AuthState::Authenticated) {
                            let idx = *selected_session.borrow();
                            if let Some(session) = sessions.get(idx) {
                                let session_state = runtime.block_on(async {
                                    backend
                                        .handle_event(AuthEvent::StartSession {
                                            cmd: vec![session.exec.clone()],
                                            env: session_env(session),
                                        })
                                        .await
                                });
                                if session_state.is_ok() && !demo {
                                    app.quit();
                                }
                            }
                        }
                    }
                    Err(err) => {
                        toast_overlay
                            .add_toast(adw::Toast::new(&format!("Auth init failed: {err}")));
                        login_form.show_error("Authentication failed");
                    }
                }
            }
            login_form.show();
        })
    };
    content.append(&user_row_widget);

    {
        let auth_backend = auth_backend.clone();
        let login_form = login_form.clone();
        let login_form_for_submit = login_form.clone();
        let login_form_for_submit_error = login_form.clone();
        let selected_session = selected_session.clone();
        let sessions = config.sessions.clone();
        let runtime = runtime.clone();
        let toast_overlay = toast_overlay.clone();
        let app = app.clone();
        let demo = config.demo;
        login_form.connect_submit(move |answer| {
            if let Some(backend) = auth_backend.borrow_mut().as_mut() {
                let result = runtime.block_on(async {
                    backend
                        .handle_event(AuthEvent::SubmitResponse { response: answer })
                        .await
                });

                match result {
                    Ok(state) => {
                        apply_state(&login_form_for_submit, &state);
                        if matches!(state, AuthState::Authenticated) {
                            let idx = *selected_session.borrow();
                            if let Some(session) = sessions.get(idx) {
                                let start = runtime.block_on(async {
                                    backend
                                        .handle_event(AuthEvent::StartSession {
                                            cmd: vec![session.exec.clone()],
                                            env: session_env(session),
                                        })
                                        .await
                                });
                                match start {
                                    Ok(_) if demo => {
                                        toast_overlay.add_toast(adw::Toast::new(
                                            "Demo mode: session start simulated",
                                        ));
                                    }
                                    Ok(_) => app.quit(),
                                    Err(err) => {
                                        toast_overlay.add_toast(adw::Toast::new(&format!(
                                            "Start session failed: {err}"
                                        )));
                                    }
                                }
                            }
                        }
                    }
                    Err(err) => {
                        login_form_for_submit_error.show_error("Invalid credentials");
                        toast_overlay.add_toast(adw::Toast::new(&format!("Auth failed: {err}")));
                    }
                }
            }
        });
    }

    {
        let auth_backend = auth_backend.clone();
        let login_form = login_form.clone();
        let login_form_for_cancel = login_form.clone();
        let runtime = runtime.clone();
        login_form.connect_cancel(move || {
            if let Some(backend) = auth_backend.borrow_mut().as_mut() {
                let _ = runtime.block_on(async { backend.handle_event(AuthEvent::Cancel).await });
            }
            login_form_for_cancel.hide();
        });
    }

    {
        let toast_overlay = toast_overlay.clone();
        let runtime = runtime.clone();
        let demo = config.demo;
        let power_manager = runtime.block_on(async { PowerManager::new().await.ok() });
        let button = power_menu::build_power_menu(move |action| {
            if demo {
                toast_overlay.add_toast(adw::Toast::new(&format!("Demo: {action:?}")));
                return;
            }

            let Some(manager) = power_manager.clone() else {
                toast_overlay.add_toast(adw::Toast::new("Power manager unavailable"));
                return;
            };
            let can = runtime.block_on(async { manager.can_perform(action).await });
            if !can {
                toast_overlay.add_toast(adw::Toast::new("Action not allowed"));
                return;
            }
            if let Err(err) = runtime.block_on(async { manager.perform(action).await }) {
                toast_overlay.add_toast(adw::Toast::new(&format!("Power action failed: {err}")));
            }
        });
        overlay.add_overlay(&button);
    }

    window.set_content(Some(&toast_overlay));
    window
}

fn load_css() {
    let provider = gtk::CssProvider::new();
    provider.load_from_data(include_str!("../style.css"));
    if let Some(display) = gtk::gdk::Display::default() {
        gtk::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
}

fn load_wallpaper(wallpaper: &Option<PathBuf>, mode: &WallpaperMode) -> Option<gtk::gdk::Texture> {
    let source = wallpaper.as_ref()?;
    if !source.exists() {
        tracing::warn!("wallpaper not found: {}", source.display());
        return None;
    }
    let img = image::open(source).ok()?;
    let processed = match mode {
        WallpaperMode::Fill | WallpaperMode::Fit | WallpaperMode::Stretch => img.blur(16.0),
        WallpaperMode::Center => img.blur(16.0),
    };
    let out_path = std::env::temp_dir().join("banagreet-wallpaper.png");
    processed.save(&out_path).ok()?;
    gtk::gdk::Texture::from_file(&gtk::gio::File::for_path(out_path)).ok()
}

fn apply_state(login_form: &LoginForm, state: &AuthState) {
    match state {
        AuthState::Idle => login_form.hide(),
        AuthState::WaitingForInput {
            message,
            message_type,
        } => {
            login_form.set_prompt(message, message_type.clone());
            login_form.clear();
            login_form.show();
        }
        AuthState::Authenticated => {
            login_form.clear();
        }
        AuthState::Failed { error } => {
            login_form.clear();
            login_form.show_error(error);
        }
        AuthState::FatalError { error } => {
            login_form.show_error(error);
        }
    }
}

enum AuthBackend {
    Demo(AuthManager<DemoAuthClient>),
    Real(AuthManager<RealAuthClient>),
}

impl AuthBackend {
    async fn handle_event(
        &mut self,
        event: AuthEvent,
    ) -> Result<AuthState, crate::auth::AuthError> {
        match self {
            AuthBackend::Demo(manager) => manager.handle_event(event).await,
            AuthBackend::Real(manager) => manager.handle_event(event).await,
        }
    }
}

#[derive(Default)]
struct DemoAuthClient {
    started: bool,
}

#[async_trait::async_trait]
impl AuthClient for DemoAuthClient {
    async fn create_session(&mut self, _username: &str) -> Result<Response, String> {
        self.started = true;
        Ok(Response::AuthMessage {
            auth_message_type: AuthMessageType::Secret,
            auth_message: "Password:".to_string(),
        })
    }

    async fn post_auth_response(&mut self, response: Option<&str>) -> Result<Response, String> {
        if !self.started {
            return Err("session not started".to_string());
        }
        if response == Some("demo") {
            Ok(Response::Success)
        } else {
            Ok(Response::Error {
                error_type: crate::client::ErrorType::AuthError,
                description: "Invalid password".to_string(),
            })
        }
    }

    async fn start_session(
        &mut self,
        _cmd: Vec<String>,
        _env: Vec<String>,
    ) -> Result<Response, String> {
        Ok(Response::Success)
    }

    async fn cancel_session(&mut self) -> Result<Response, String> {
        self.started = false;
        Ok(Response::Success)
    }
}

#[derive(Default)]
struct RealAuthClient {
    client: Option<GreetdClient>,
}

#[async_trait::async_trait]
impl AuthClient for RealAuthClient {
    async fn create_session(&mut self, username: &str) -> Result<Response, String> {
        if self.client.is_none() {
            self.client = Some(GreetdClient::new().await.map_err(|e| e.to_string())?);
        }
        let client = self
            .client
            .as_mut()
            .ok_or_else(|| "client unavailable".to_string())?;
        client
            .create_session(username)
            .await
            .map_err(|e| e.to_string())
    }

    async fn post_auth_response(&mut self, response: Option<&str>) -> Result<Response, String> {
        let client = self
            .client
            .as_mut()
            .ok_or_else(|| "client unavailable".to_string())?;
        client
            .post_auth_response(response)
            .await
            .map_err(|e| e.to_string())
    }

    async fn start_session(
        &mut self,
        cmd: Vec<String>,
        env: Vec<String>,
    ) -> Result<Response, String> {
        let client = self
            .client
            .as_mut()
            .ok_or_else(|| "client unavailable".to_string())?;
        client
            .start_session(cmd, env)
            .await
            .map_err(|e| e.to_string())
    }

    async fn cancel_session(&mut self) -> Result<Response, String> {
        if let Some(client) = self.client.as_mut() {
            client.cancel_session().await.map_err(|e| e.to_string())
        } else {
            Ok(Response::Success)
        }
    }
}
