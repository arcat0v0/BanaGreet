use std::fs;
use std::path::PathBuf;
use zbus::zvariant::OwnedObjectPath;
use zbus::Proxy;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserInfo {
    pub username: String,
    pub display_name: String,
    pub avatar_path: Option<PathBuf>,
    pub uid: u32,
    pub home_dir: PathBuf,
}

#[derive(Debug, thiserror::Error)]
pub enum UserError {
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("dbus error: {0}")]
    Dbus(String),
}

pub struct UserManager;

impl UserManager {
    pub async fn list_users() -> Result<Vec<UserInfo>, UserError> {
        match list_users_accounts_service().await {
            Ok(users) if !users.is_empty() => Ok(users),
            _ => list_users_passwd(),
        }
    }
}

async fn list_users_accounts_service() -> Result<Vec<UserInfo>, UserError> {
    let connection = zbus::Connection::system()
        .await
        .map_err(|e| UserError::Dbus(e.to_string()))?;
    let proxy = Proxy::new(
        &connection,
        "org.freedesktop.Accounts",
        "/org/freedesktop/Accounts",
        "org.freedesktop.Accounts",
    )
    .await
    .map_err(|e| UserError::Dbus(e.to_string()))?;

    let paths: Vec<OwnedObjectPath> = proxy
        .call("ListCachedUsers", &())
        .await
        .map_err(|e| UserError::Dbus(e.to_string()))?;

    let mut users = Vec::new();
    for path in paths {
        let user_proxy = Proxy::new(
            &connection,
            "org.freedesktop.Accounts",
            path.as_str(),
            "org.freedesktop.Accounts.User",
        )
        .await
        .map_err(|e| UserError::Dbus(e.to_string()))?;

        let username: String = user_proxy
            .get_property("UserName")
            .await
            .map_err(|e| UserError::Dbus(e.to_string()))?;
        let uid: u64 = user_proxy
            .get_property("Uid")
            .await
            .map_err(|e| UserError::Dbus(e.to_string()))?;
        if uid < 1000 {
            continue;
        }
        let real_name: String = user_proxy
            .get_property("RealName")
            .await
            .unwrap_or_else(|_| username.clone());
        let icon_file: String = user_proxy
            .get_property("IconFile")
            .await
            .unwrap_or_default();
        let home_dir: String = user_proxy
            .get_property("HomeDirectory")
            .await
            .unwrap_or_else(|_| format!("/home/{username}"));

        let avatar_path = if icon_file.is_empty() {
            let candidate = PathBuf::from(&home_dir).join(".face");
            candidate.exists().then_some(candidate)
        } else {
            let candidate = PathBuf::from(icon_file);
            candidate.exists().then_some(candidate)
        };

        users.push(UserInfo {
            username,
            display_name: if real_name.trim().is_empty() {
                home_dir.rsplit('/').next().unwrap_or("user").to_string()
            } else {
                real_name
            },
            avatar_path,
            uid: uid as u32,
            home_dir: PathBuf::from(home_dir),
        });
    }

    users.sort_by(|a, b| {
        a.display_name
            .to_lowercase()
            .cmp(&b.display_name.to_lowercase())
    });
    Ok(users)
}

fn list_users_passwd() -> Result<Vec<UserInfo>, UserError> {
    let content = fs::read_to_string("/etc/passwd")?;
    let mut users = parse_passwd(&content);
    users.sort_by(|a, b| {
        a.display_name
            .to_lowercase()
            .cmp(&b.display_name.to_lowercase())
    });
    Ok(users)
}

fn parse_passwd(input: &str) -> Vec<UserInfo> {
    input
        .lines()
        .filter_map(parse_passwd_line)
        .collect::<Vec<UserInfo>>()
}

fn parse_passwd_line(line: &str) -> Option<UserInfo> {
    let mut parts = line.split(':');
    let username = parts.next()?.to_string();
    let _password = parts.next()?;
    let uid: u32 = parts.next()?.parse().ok()?;
    let _gid = parts.next()?;
    let gecos = parts.next().unwrap_or_default();
    let home = parts.next()?.to_string();
    let shell = parts.next().unwrap_or_default().to_string();

    if uid < 1000 {
        return None;
    }
    if shell.ends_with("nologin") || shell.ends_with("false") {
        return None;
    }

    let display_name = if gecos.trim().is_empty() {
        username.clone()
    } else {
        gecos.split(',').next().unwrap_or(&username).to_string()
    };

    let home_dir = PathBuf::from(home);
    let face = home_dir.join(".face");
    let avatar_path = face.exists().then_some(face);

    Some(UserInfo {
        username,
        display_name,
        avatar_path,
        uid,
        home_dir,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_human_users_only() {
        let input = "root:x:0:0:root:/root:/bin/bash\n\
a:x:1000:1000:Alice:/home/a:/bin/bash\n\
daemon:x:1:1:daemon:/usr/sbin:/usr/sbin/nologin\n";
        let users = parse_passwd(input);
        assert_eq!(users.len(), 1);
        assert_eq!(users[0].username, "a");
        assert_eq!(users[0].display_name, "Alice");
    }

    #[test]
    fn filters_non_login_shells() {
        let input = "u:x:1001:1001:User:/home/u:/usr/sbin/nologin\n\
a:x:1002:1002:Alice:/home/a:/bin/false\n";
        assert!(parse_passwd(input).is_empty());
    }

    #[test]
    fn uses_username_if_gecos_missing() {
        let input = "alice:x:1000:1000::/home/alice:/bin/bash\n";
        let users = parse_passwd(input);
        assert_eq!(users[0].display_name, "alice");
    }

    #[test]
    fn handles_malformed_lines() {
        let input = "invalid\nfoo:x:notnum:1:::";
        assert!(parse_passwd(input).is_empty());
    }
}
