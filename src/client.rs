use serde::{Deserialize, Serialize};
use std::env;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::UnixStream;

#[derive(Debug, thiserror::Error)]
pub enum ClientError {
    #[error("GREETD_SOCK is not set")]
    MissingSocketPath,
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("invalid protocol response")]
    InvalidResponse,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Request {
    CreateSession { username: String },
    PostAuthMessageResponse { response: Option<String> },
    StartSession { cmd: Vec<String>, env: Vec<String> },
    CancelSession,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorType {
    AuthError,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AuthMessageType {
    Visible,
    Secret,
    Info,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Response {
    Success,
    Error {
        error_type: ErrorType,
        description: String,
    },
    AuthMessage {
        auth_message_type: AuthMessageType,
        auth_message: String,
    },
}

#[derive(Debug)]
pub struct GreetdClient {
    stream: UnixStream,
}

impl GreetdClient {
    pub async fn new() -> Result<Self, ClientError> {
        let socket_path = env::var("GREETD_SOCK").map_err(|_| ClientError::MissingSocketPath)?;
        Self::connect_path(&socket_path).await
    }

    pub async fn connect_path(path: &str) -> Result<Self, ClientError> {
        let stream = UnixStream::connect(path).await?;
        Ok(Self { stream })
    }

    pub async fn create_session(&mut self, username: &str) -> Result<Response, ClientError> {
        self.request(Request::CreateSession {
            username: username.to_string(),
        })
        .await
    }

    pub async fn post_auth_response(
        &mut self,
        response: Option<&str>,
    ) -> Result<Response, ClientError> {
        self.request(Request::PostAuthMessageResponse {
            response: response.map(ToOwned::to_owned),
        })
        .await
    }

    pub async fn start_session(
        &mut self,
        cmd: Vec<String>,
        env: Vec<String>,
    ) -> Result<Response, ClientError> {
        self.request(Request::StartSession { cmd, env }).await
    }

    pub async fn cancel_session(&mut self) -> Result<Response, ClientError> {
        self.request(Request::CancelSession).await
    }

    pub async fn request(&mut self, request: Request) -> Result<Response, ClientError> {
        let payload = serde_json::to_vec(&request)?;
        let len = payload.len() as u32;
        self.stream.write_u32_le(len).await?;
        self.stream.write_all(&payload).await?;
        self.stream.flush().await?;

        let response_len = self.stream.read_u32_le().await? as usize;
        if response_len == 0 {
            return Err(ClientError::InvalidResponse);
        }
        let mut response_buf = vec![0_u8; response_len];
        self.stream.read_exact(&mut response_buf).await?;
        let response = serde_json::from_slice::<Response>(&response_buf)?;
        Ok(response)
    }
}
