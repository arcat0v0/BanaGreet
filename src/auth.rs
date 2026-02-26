use crate::client::{AuthMessageType, ErrorType, Response};
use async_trait::async_trait;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuthState {
    Idle,
    WaitingForInput {
        message: String,
        message_type: AuthMessageType,
    },
    Authenticated,
    Failed {
        error: String,
    },
    FatalError {
        error: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuthEvent {
    StartAuth { username: String },
    SubmitResponse { response: String },
    Cancel,
    StartSession { cmd: Vec<String>, env: Vec<String> },
}

#[derive(Debug, thiserror::Error)]
pub enum AuthError {
    #[error("backend error: {0}")]
    Backend(String),
    #[error("invalid event for current state")]
    InvalidEvent,
}

#[async_trait]
pub trait AuthClient {
    async fn create_session(&mut self, username: &str) -> Result<Response, String>;
    async fn post_auth_response(&mut self, response: Option<&str>) -> Result<Response, String>;
    async fn start_session(
        &mut self,
        cmd: Vec<String>,
        env: Vec<String>,
    ) -> Result<Response, String>;
    async fn cancel_session(&mut self) -> Result<Response, String>;
}

pub struct AuthManager<C: AuthClient> {
    client: C,
    state: AuthState,
}

impl<C: AuthClient> AuthManager<C> {
    pub fn new(client: C) -> Self {
        Self {
            client,
            state: AuthState::Idle,
        }
    }

    pub fn state(&self) -> &AuthState {
        &self.state
    }

    pub async fn handle_event(&mut self, event: AuthEvent) -> Result<AuthState, AuthError> {
        match event {
            AuthEvent::StartAuth { username } => {
                let response = self
                    .client
                    .create_session(&username)
                    .await
                    .map_err(AuthError::Backend)?;
                self.apply_response(response);
                Ok(self.state.clone())
            }
            AuthEvent::SubmitResponse { response } => {
                if !matches!(self.state, AuthState::WaitingForInput { .. }) {
                    return Err(AuthError::InvalidEvent);
                }
                let response = self
                    .client
                    .post_auth_response(Some(response.as_str()))
                    .await
                    .map_err(AuthError::Backend)?;
                self.apply_response(response);
                Ok(self.state.clone())
            }
            AuthEvent::Cancel => {
                let _ = self.client.cancel_session().await;
                self.state = AuthState::Idle;
                Ok(self.state.clone())
            }
            AuthEvent::StartSession { cmd, env } => {
                if !matches!(self.state, AuthState::Authenticated) {
                    return Err(AuthError::InvalidEvent);
                }
                let response = self
                    .client
                    .start_session(cmd, env)
                    .await
                    .map_err(AuthError::Backend)?;
                self.apply_response(response);
                Ok(self.state.clone())
            }
        }
    }

    fn apply_response(&mut self, response: Response) {
        match response {
            Response::Success => {
                self.state = AuthState::Authenticated;
            }
            Response::AuthMessage {
                auth_message_type,
                auth_message,
            } => {
                self.state = AuthState::WaitingForInput {
                    message: auth_message,
                    message_type: auth_message_type,
                };
            }
            Response::Error {
                error_type,
                description,
            } => match error_type {
                ErrorType::AuthError => {
                    self.state = AuthState::Failed { error: description };
                }
                ErrorType::Error => {
                    self.state = AuthState::FatalError { error: description };
                }
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    #[derive(Default)]
    struct MockClient {
        responses: VecDeque<Response>,
    }

    #[async_trait]
    impl AuthClient for MockClient {
        async fn create_session(&mut self, _username: &str) -> Result<Response, String> {
            self.responses
                .pop_front()
                .ok_or_else(|| "missing response".to_string())
        }

        async fn post_auth_response(
            &mut self,
            _response: Option<&str>,
        ) -> Result<Response, String> {
            self.responses
                .pop_front()
                .ok_or_else(|| "missing response".to_string())
        }

        async fn start_session(
            &mut self,
            _cmd: Vec<String>,
            _env: Vec<String>,
        ) -> Result<Response, String> {
            self.responses
                .pop_front()
                .ok_or_else(|| "missing response".to_string())
        }

        async fn cancel_session(&mut self) -> Result<Response, String> {
            Ok(Response::Success)
        }
    }

    fn mk_manager(responses: Vec<Response>) -> AuthManager<MockClient> {
        AuthManager::new(MockClient {
            responses: VecDeque::from(responses),
        })
    }

    #[tokio::test]
    async fn single_step_password_auth() {
        let mut manager = mk_manager(vec![
            Response::AuthMessage {
                auth_message_type: AuthMessageType::Secret,
                auth_message: "Password:".to_string(),
            },
            Response::Success,
        ]);

        let state = manager
            .handle_event(AuthEvent::StartAuth {
                username: "alice".to_string(),
            })
            .await
            .expect("start auth should succeed");
        assert!(matches!(state, AuthState::WaitingForInput { .. }));

        let state = manager
            .handle_event(AuthEvent::SubmitResponse {
                response: "secret".to_string(),
            })
            .await
            .expect("submit should succeed");
        assert_eq!(state, AuthState::Authenticated);
    }

    #[tokio::test]
    async fn multi_step_pam_auth() {
        let mut manager = mk_manager(vec![
            Response::AuthMessage {
                auth_message_type: AuthMessageType::Secret,
                auth_message: "Password:".to_string(),
            },
            Response::AuthMessage {
                auth_message_type: AuthMessageType::Visible,
                auth_message: "TOTP:".to_string(),
            },
            Response::Success,
        ]);

        manager
            .handle_event(AuthEvent::StartAuth {
                username: "alice".to_string(),
            })
            .await
            .expect("start auth should succeed");
        let state = manager
            .handle_event(AuthEvent::SubmitResponse {
                response: "secret".to_string(),
            })
            .await
            .expect("step 2 should succeed");
        assert!(matches!(
            state,
            AuthState::WaitingForInput {
                message_type: AuthMessageType::Visible,
                ..
            }
        ));

        let state = manager
            .handle_event(AuthEvent::SubmitResponse {
                response: "123456".to_string(),
            })
            .await
            .expect("step 3 should succeed");
        assert_eq!(state, AuthState::Authenticated);
    }

    #[tokio::test]
    async fn auth_error_moves_to_failed() {
        let mut manager = mk_manager(vec![Response::Error {
            error_type: ErrorType::AuthError,
            description: "invalid password".to_string(),
        }]);

        let state = manager
            .handle_event(AuthEvent::StartAuth {
                username: "alice".to_string(),
            })
            .await
            .expect("start auth should return state");

        assert!(matches!(state, AuthState::Failed { .. }));
    }

    #[tokio::test]
    async fn fatal_error_moves_to_fatal_state() {
        let mut manager = mk_manager(vec![Response::Error {
            error_type: ErrorType::Error,
            description: "pam unavailable".to_string(),
        }]);

        let state = manager
            .handle_event(AuthEvent::StartAuth {
                username: "alice".to_string(),
            })
            .await
            .expect("start auth should return state");

        assert!(matches!(state, AuthState::FatalError { .. }));
    }

    #[tokio::test]
    async fn cancel_returns_to_idle() {
        let mut manager = mk_manager(vec![]);
        let state = manager
            .handle_event(AuthEvent::Cancel)
            .await
            .expect("cancel should succeed");
        assert_eq!(state, AuthState::Idle);
    }
}
