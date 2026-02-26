use std::collections::HashSet;
use std::env;
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionType {
    Wayland,
    X11,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Session {
    pub name: String,
    pub exec: String,
    pub desktop_names: Option<String>,
    pub session_type: SessionType,
    pub slug: String,
}

#[derive(Debug, thiserror::Error)]
pub enum SessionError {
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
}

pub fn discover_sessions() -> Result<Vec<Session>, SessionError> {
    let data_dirs =
        env::var("XDG_DATA_DIRS").unwrap_or_else(|_| "/usr/local/share:/usr/share".to_string());
    let mut sessions = Vec::new();
    for base in data_dirs.split(':').filter(|d| !d.is_empty()) {
        sessions.extend(discover_in_base(Path::new(base), SessionType::Wayland)?);
        sessions.extend(discover_in_base(Path::new(base), SessionType::X11)?);
    }

    sessions.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    let mut seen = HashSet::new();
    sessions.retain(|session| seen.insert(session.slug.clone()));
    Ok(sessions)
}

fn discover_in_base(base: &Path, session_type: SessionType) -> Result<Vec<Session>, SessionError> {
    let folder = match session_type {
        SessionType::Wayland => "wayland-sessions",
        SessionType::X11 => "xsessions",
    };
    let dir = base.join(folder);
    if !dir.exists() {
        return Ok(Vec::new());
    }

    let mut out = Vec::new();
    for entry in fs::read_dir(&dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("desktop") {
            continue;
        }
        if let Some(session) = parse_desktop_file(&path, session_type.clone())? {
            out.push(session);
        }
    }
    Ok(out)
}

fn parse_desktop_file(
    path: &Path,
    session_type: SessionType,
) -> Result<Option<Session>, SessionError> {
    let content = fs::read_to_string(path)?;
    let mut in_desktop_entry = false;
    let mut name: Option<String> = None;
    let mut exec: Option<String> = None;
    let mut desktop_names: Option<String> = None;
    let mut hidden = false;
    let mut no_display = false;
    let mut try_exec: Option<String> = None;

    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            in_desktop_entry = line == "[Desktop Entry]";
            continue;
        }
        if !in_desktop_entry {
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        let key = k.trim();
        let value = v.trim();
        match key {
            "Name" => name = Some(value.to_string()),
            "Exec" => exec = Some(strip_exec_field_codes(value)),
            "DesktopNames" => desktop_names = Some(value.to_string()),
            "Hidden" => hidden = value.eq_ignore_ascii_case("true"),
            "NoDisplay" => no_display = value.eq_ignore_ascii_case("true"),
            "TryExec" => try_exec = Some(value.to_string()),
            _ => {}
        }
    }

    if hidden || no_display {
        return Ok(None);
    }
    if let Some(bin) = try_exec {
        if !binary_in_path(&bin) {
            return Ok(None);
        }
    }

    let Some(name) = name else { return Ok(None) };
    let Some(exec) = exec else { return Ok(None) };
    let slug = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("unknown")
        .to_string();

    Ok(Some(Session {
        name,
        exec,
        desktop_names,
        session_type,
        slug,
    }))
}

fn strip_exec_field_codes(exec: &str) -> String {
    let mut out = exec.to_string();
    for token in [
        "%f", "%F", "%u", "%U", "%d", "%D", "%n", "%N", "%i", "%c", "%k", "%v", "%m",
    ] {
        out = out.replace(token, "");
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn binary_in_path(bin: &str) -> bool {
    let path = Path::new(bin);
    if path.is_absolute() {
        return path.exists();
    }
    let path_env = env::var_os("PATH").unwrap_or_default();
    env::split_paths(&path_env).any(|dir| dir.join(bin).exists())
}

pub fn session_env(session: &Session) -> Vec<String> {
    let session_type = match session.session_type {
        SessionType::Wayland => "wayland",
        SessionType::X11 => "x11",
    };
    let current_desktop = session
        .desktop_names
        .clone()
        .unwrap_or_else(|| session.slug.clone());
    vec![
        format!("XDG_SESSION_TYPE={session_type}"),
        format!("XDG_SESSION_DESKTOP={}", session.slug),
        format!("DESKTOP_SESSION={}", session.slug),
        format!("XDG_CURRENT_DESKTOP={current_desktop}"),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn write_desktop(base: &Path, subdir: &str, file: &str, body: &str) {
        let dir = base.join(subdir);
        fs::create_dir_all(&dir).expect("create session dir");
        fs::write(dir.join(file), body).expect("write desktop file");
    }

    #[test]
    fn parses_and_filters_sessions() {
        let dir = TempDir::new().expect("temp dir");
        write_desktop(
            dir.path(),
            "wayland-sessions",
            "sway.desktop",
            "[Desktop Entry]\nName=Sway\nExec=sway %u\n",
        );
        write_desktop(
            dir.path(),
            "wayland-sessions",
            "hidden.desktop",
            "[Desktop Entry]\nName=Hidden\nExec=hidden\nHidden=true\n",
        );
        std::env::set_var("XDG_DATA_DIRS", dir.path());

        let sessions = discover_sessions().expect("discover sessions");
        assert_eq!(sessions.len(), 1);
        assert_eq!(sessions[0].name, "Sway");
        assert_eq!(sessions[0].exec, "sway");
    }

    #[test]
    fn strips_field_codes() {
        assert_eq!(strip_exec_field_codes("foo %u --bar %F"), "foo --bar");
    }

    #[test]
    fn builds_session_env() {
        let session = Session {
            name: "Sway".to_string(),
            exec: "sway".to_string(),
            desktop_names: Some("sway".to_string()),
            session_type: SessionType::Wayland,
            slug: "sway".to_string(),
        };
        let vars = session_env(&session);
        assert!(vars.iter().any(|v| v == "XDG_SESSION_TYPE=wayland"));
        assert!(vars.iter().any(|v| v == "DESKTOP_SESSION=sway"));
    }

    #[test]
    fn no_display_is_filtered() {
        let dir = TempDir::new().expect("temp dir");
        write_desktop(
            dir.path(),
            "xsessions",
            "x.desktop",
            "[Desktop Entry]\nName=X\nExec=startx\nNoDisplay=true\n",
        );
        std::env::set_var("XDG_DATA_DIRS", dir.path());
        let sessions = discover_sessions().expect("discover sessions");
        assert!(sessions.is_empty());
    }

    #[test]
    fn deduplicates_same_slug() {
        let dir1 = TempDir::new().expect("temp dir1");
        let dir2 = TempDir::new().expect("temp dir2");
        write_desktop(
            dir1.path(),
            "wayland-sessions",
            "gnome.desktop",
            "[Desktop Entry]\nName=GNOME\nExec=gnome-shell\n",
        );
        write_desktop(
            dir2.path(),
            "wayland-sessions",
            "gnome.desktop",
            "[Desktop Entry]\nName=GNOME Alt\nExec=gnome-shell\n",
        );
        std::env::set_var(
            "XDG_DATA_DIRS",
            format!("{}:{}", dir1.path().display(), dir2.path().display()),
        );
        let sessions = discover_sessions().expect("discover sessions");
        assert_eq!(sessions.len(), 1);
        assert_eq!(sessions[0].slug, "gnome");
    }

    #[test]
    fn missing_dirs_are_ok() {
        let dir = TempDir::new().expect("temp dir");
        let missing = dir.path().join("missing");
        std::env::set_var("XDG_DATA_DIRS", &missing);
        let sessions = discover_sessions().expect("discover sessions");
        assert!(sessions.is_empty());
    }

    #[test]
    fn try_exec_missing_binary_filtered() {
        let dir = TempDir::new().expect("temp dir");
        write_desktop(
            dir.path(),
            "wayland-sessions",
            "custom.desktop",
            "[Desktop Entry]\nName=Custom\nExec=custom-wm\nTryExec=/this/does/not/exist\n",
        );
        std::env::set_var("XDG_DATA_DIRS", dir.path());
        let sessions = discover_sessions().expect("discover sessions");
        assert!(sessions.is_empty());
    }

    #[test]
    fn parses_desktop_names() {
        let dir = TempDir::new().expect("temp dir");
        write_desktop(
            dir.path(),
            "wayland-sessions",
            "river.desktop",
            "[Desktop Entry]\nName=River\nExec=river\nDesktopNames=river;wlroots\n",
        );
        std::env::set_var("XDG_DATA_DIRS", dir.path());
        let sessions = discover_sessions().expect("discover sessions");
        assert_eq!(sessions[0].desktop_names.as_deref(), Some("river;wlroots"));
    }
}
