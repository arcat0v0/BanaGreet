use zbus::Proxy;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PowerAction {
    Shutdown,
    Reboot,
    Suspend,
}

#[derive(Debug, thiserror::Error)]
pub enum PowerError {
    #[error("dbus error: {0}")]
    Dbus(String),
}

#[derive(Clone)]
pub struct PowerManager {
    connection: zbus::Connection,
}

impl PowerManager {
    pub async fn new() -> Result<Self, PowerError> {
        let connection = zbus::Connection::system()
            .await
            .map_err(|e| PowerError::Dbus(e.to_string()))?;
        Ok(Self { connection })
    }

    pub async fn can_perform(&self, action: PowerAction) -> bool {
        let method = match action {
            PowerAction::Shutdown => "CanPowerOff",
            PowerAction::Reboot => "CanReboot",
            PowerAction::Suspend => "CanSuspend",
        };

        let proxy = match self.proxy().await {
            Ok(proxy) => proxy,
            Err(_) => return false,
        };

        let value = proxy.call::<_, _, String>(method, &()).await;
        match value {
            Ok(v) => v == "yes" || v == "challenge",
            Err(_) => false,
        }
    }

    pub async fn perform(&self, action: PowerAction) -> Result<(), PowerError> {
        let method = match action {
            PowerAction::Shutdown => "PowerOff",
            PowerAction::Reboot => "Reboot",
            PowerAction::Suspend => "Suspend",
        };
        let proxy = self.proxy().await?;
        proxy
            .call_method(method, &(false))
            .await
            .map_err(|e| PowerError::Dbus(e.to_string()))?;
        Ok(())
    }

    async fn proxy(&self) -> Result<Proxy<'_>, PowerError> {
        Proxy::new(
            &self.connection,
            "org.freedesktop.login1",
            "/org/freedesktop/login1",
            "org.freedesktop.login1.Manager",
        )
        .await
        .map_err(|e| PowerError::Dbus(e.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn graceful_when_unavailable() {
        let manager = PowerManager::new().await;
        if let Ok(m) = manager {
            let _ = m.can_perform(PowerAction::Shutdown).await;
        }
    }
}
