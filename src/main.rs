use adw::prelude::*;
use banagreet::session;
use banagreet::session::Session;
use banagreet::ui;
use banagreet::ui::window::WallpaperMode;
use banagreet::users;
use banagreet::users::UserInfo;
use clap::Parser;
use std::path::PathBuf;

#[derive(Debug, Clone, Parser)]
#[command(name = "banagreet")]
#[command(about = "GTK4 + Adwaita greetd greeter with Sonoma-like layout")]
struct Args {
    #[arg(long, help = "Run without greetd, use mocked auth/users/sessions")]
    demo: bool,

    #[arg(long, help = "Auto-exit after N milliseconds")]
    exit_after_ms: Option<u64>,

    #[arg(long, help = "Path to wallpaper image (jpg/png/webp)")]
    wallpaper: Option<PathBuf>,

    #[arg(
        long,
        default_value = "fill",
        help = "Wallpaper scaling: fill, fit, center, stretch"
    )]
    wallpaper_mode: String,
}

fn main() {
    let args = Args::parse();

    tracing_subscriber::fmt().with_target(false).init();

    std::env::set_var("GTK_USE_PORTAL", "0");
    std::env::set_var("GDK_DEBUG", "no-portals");

    let app = adw::Application::builder()
        .application_id("io.github.banagreet")
        .build();

    app.connect_activate(move |app| {
        let users = if args.demo {
            demo_users()
        } else {
            match tokio::runtime::Runtime::new() {
                Ok(rt) => rt
                    .block_on(async { users::UserManager::list_users().await })
                    .unwrap_or_else(|_| demo_users()),
                Err(_) => demo_users(),
            }
        };
        let sessions = if args.demo {
            demo_sessions()
        } else {
            session::discover_sessions().unwrap_or_else(|_| demo_sessions())
        };

        let window = ui::window::build(
            app,
            ui::window::WindowConfig {
                demo: args.demo,
                users,
                sessions,
                wallpaper: args.wallpaper.clone(),
                wallpaper_mode: parse_wallpaper_mode(&args.wallpaper_mode),
            },
        );

        if let Some(ms) = args.exit_after_ms {
            let app = app.clone();
            gtk::glib::timeout_add_local_once(std::time::Duration::from_millis(ms), move || {
                app.quit();
            });
        }

        window.present();
    });

    app.run_with_args::<&str>(&[]);
}

fn parse_wallpaper_mode(s: &str) -> WallpaperMode {
    match s.to_lowercase().as_str() {
        "fit" => WallpaperMode::Fit,
        "center" => WallpaperMode::Center,
        "stretch" => WallpaperMode::Stretch,
        _ => WallpaperMode::Fill,
    }
}

fn demo_users() -> Vec<UserInfo> {
    vec![
        UserInfo {
            username: "alice".to_string(),
            display_name: "Alice".to_string(),
            avatar_path: None,
            uid: 1000,
            home_dir: "/home/alice".into(),
        },
        UserInfo {
            username: "bob".to_string(),
            display_name: "Bob".to_string(),
            avatar_path: None,
            uid: 1001,
            home_dir: "/home/bob".into(),
        },
        UserInfo {
            username: "carol".to_string(),
            display_name: "Carol".to_string(),
            avatar_path: None,
            uid: 1002,
            home_dir: "/home/carol".into(),
        },
    ]
}

fn demo_sessions() -> Vec<Session> {
    vec![
        Session {
            name: "Sway".to_string(),
            exec: "sway".to_string(),
            desktop_names: Some("sway".to_string()),
            session_type: session::SessionType::Wayland,
            slug: "sway".to_string(),
        },
        Session {
            name: "GNOME".to_string(),
            exec: "gnome-shell".to_string(),
            desktop_names: Some("GNOME".to_string()),
            session_type: session::SessionType::Wayland,
            slug: "gnome".to_string(),
        },
        Session {
            name: "KDE Plasma".to_string(),
            exec: "startplasma-wayland".to_string(),
            desktop_names: Some("KDE".to_string()),
            session_type: session::SessionType::Wayland,
            slug: "plasma".to_string(),
        },
    ]
}
