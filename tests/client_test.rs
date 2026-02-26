use banagreet::client::{AuthMessageType, ErrorType, GreetdClient, Request, Response};
use serde_json::json;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::UnixListener;

#[tokio::test]
async fn client_roundtrip_single_step() {
    let path = socket_path("single");
    let _ = std::fs::remove_file(&path);
    let listener = UnixListener::bind(&path).expect("bind socket");

    tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.expect("accept");

        let req = read_request(&mut stream).await;
        assert_eq!(req["type"], "create_session");
        write_response(
            &mut stream,
            json!({
                "type": "auth_message",
                "auth_message_type": "secret",
                "auth_message": "Password:"
            }),
        )
        .await;

        let req = read_request(&mut stream).await;
        assert_eq!(req["type"], "post_auth_message_response");
        write_response(&mut stream, json!({"type": "success"})).await;
    });

    let mut client = GreetdClient::connect_path(&path)
        .await
        .expect("connect client");
    let first = client
        .create_session("alice")
        .await
        .expect("create session");
    assert_eq!(
        first,
        Response::AuthMessage {
            auth_message_type: AuthMessageType::Secret,
            auth_message: "Password:".to_string(),
        }
    );

    let second = client
        .post_auth_response(Some("secret"))
        .await
        .expect("post auth response");
    assert_eq!(second, Response::Success);
}

#[tokio::test]
async fn client_handles_error_response() {
    let path = socket_path("error");
    let _ = std::fs::remove_file(&path);
    let listener = UnixListener::bind(&path).expect("bind socket");

    tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.expect("accept");
        let _ = read_request(&mut stream).await;
        write_response(
            &mut stream,
            json!({
                "type": "error",
                "error_type": "auth_error",
                "description": "bad password"
            }),
        )
        .await;
    });

    let mut client = GreetdClient::connect_path(&path)
        .await
        .expect("connect client");
    let response = client.create_session("alice").await.expect("response");
    assert_eq!(
        response,
        Response::Error {
            error_type: ErrorType::AuthError,
            description: "bad password".to_string(),
        }
    );
}

#[tokio::test]
async fn request_enum_serializes_expected_format() {
    let req = Request::StartSession {
        cmd: vec!["sway".to_string()],
        env: vec!["XDG_SESSION_TYPE=wayland".to_string()],
    };
    let value = serde_json::to_value(req).expect("serialize request");
    assert_eq!(value["type"], "start_session");
    assert_eq!(value["cmd"][0], "sway");
}

fn socket_path(suffix: &str) -> String {
    format!("/tmp/banagreet-test-{suffix}-{}.sock", std::process::id())
}

async fn read_request(stream: &mut tokio::net::UnixStream) -> serde_json::Value {
    let len = stream.read_u32_le().await.expect("read len") as usize;
    let mut buf = vec![0_u8; len];
    stream.read_exact(&mut buf).await.expect("read payload");
    serde_json::from_slice(&buf).expect("parse request json")
}

async fn write_response(stream: &mut tokio::net::UnixStream, value: serde_json::Value) {
    let payload = serde_json::to_vec(&value).expect("serialize response");
    stream
        .write_u32_le(payload.len() as u32)
        .await
        .expect("write len");
    stream.write_all(&payload).await.expect("write payload");
    stream.flush().await.expect("flush");
}
