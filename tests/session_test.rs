use banagreet::session::{discover_sessions, session_env, Session, SessionType};
use std::fs;
use tempfile::TempDir;

#[test]
fn discovers_wayland_sessions_from_xdg_data_dirs() {
    let dir = TempDir::new().expect("tempdir");
    let sessions_dir = dir.path().join("wayland-sessions");
    fs::create_dir_all(&sessions_dir).expect("create session dir");
    fs::write(
        sessions_dir.join("sway.desktop"),
        "[Desktop Entry]\nName=Sway\nExec=sway %u\n",
    )
    .expect("write desktop");

    std::env::set_var("XDG_DATA_DIRS", dir.path());
    let sessions = discover_sessions().expect("discover");
    assert_eq!(sessions.len(), 1);
    assert_eq!(sessions[0].exec, "sway");
}

#[test]
fn session_env_contains_required_keys() {
    let session = Session {
        name: "Sway".into(),
        exec: "sway".into(),
        desktop_names: None,
        session_type: SessionType::Wayland,
        slug: "sway".into(),
    };
    let env = session_env(&session);
    assert!(env.iter().any(|v| v.starts_with("XDG_SESSION_TYPE=")));
    assert!(env.iter().any(|v| v.starts_with("XDG_SESSION_DESKTOP=")));
    assert!(env.iter().any(|v| v.starts_with("DESKTOP_SESSION=")));
    assert!(env.iter().any(|v| v.starts_with("XDG_CURRENT_DESKTOP=")));
}
