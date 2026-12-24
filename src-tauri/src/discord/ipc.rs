use serde_json::{json, Value};
use std::time::Duration;
use thiserror::Error;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

const OP_HANDSHAKE: u32 = 0;
const OP_FRAME: u32 = 1;
const OP_CLOSE: u32 = 2;
const OP_PING: u32 = 3;
const OP_PONG: u32 = 4;

#[derive(Error, Debug)]
pub enum IpcError {
    #[error("no discord client found")] NoDiscord,
    #[error("connection failed: {0}")] Connect(String),
    #[error("handshake failed: {0}")] Handshake(String),
    #[error("io error: {0}")] Io(String),
    #[error("protocol error: {0}")] Protocol(String),
}

trait Stream: AsyncRead + AsyncWrite + Unpin + Send {}
impl<T: AsyncRead + AsyncWrite + Unpin + Send> Stream for T {}

pub struct DiscordConnection {
    stream: Box<dyn Stream>,
    pub username: String,
}

impl DiscordConnection {
    pub async fn set_activity(&mut self, activity: Value) -> Result<(), IpcError> {
        let payload = json!({
            "cmd": "SET_ACTIVITY",
            "args": {"pid": std::process::id(), "activity": activity},
            "nonce": uuid::Uuid::new_v4().to_string(),
        });
        self.write_frame(OP_FRAME, &payload).await?;
        let _ = self.read_response().await?;
        Ok(())
    }

    pub async fn clear_activity(&mut self) -> Result<(), IpcError> {
        let payload = json!({
            "cmd": "SET_ACTIVITY",
            "args": {"pid": std::process::id()},
            "nonce": uuid::Uuid::new_v4().to_string(),
        });
        self.write_frame(OP_FRAME, &payload).await?;
        let _ = self.read_response().await?;
        Ok(())
    }

    async fn handshake(&mut self, app_id: &str) -> Result<(), IpcError> {
        let payload = json!({"v": 1, "client_id": app_id});
        self.write_frame(OP_HANDSHAKE, &payload).await?;
        let (op, json) = self.read_frame().await?;
        if op == OP_CLOSE {
            return Err(IpcError::Handshake(format!(
                "discord closed: {}",
                json.get("message").and_then(|v| v.as_str()).unwrap_or("unknown")
            )));
        }
        if let Some(user) = json.pointer("/data/user/username").and_then(|v| v.as_str()) {
            self.username = user.to_string();
        }
        Ok(())
    }

    async fn write_frame(&mut self, opcode: u32, payload: &Value) -> Result<(), IpcError> {
        let bytes = serde_json::to_vec(payload)
            .map_err(|e| IpcError::Protocol(e.to_string()))?;
        let mut header = [0u8; 8];
        header[0..4].copy_from_slice(&opcode.to_le_bytes());
        header[4..8].copy_from_slice(&(bytes.len() as u32).to_le_bytes());
        self.stream.write_all(&header).await.map_err(|e| IpcError::Io(e.to_string()))?;
        self.stream.write_all(&bytes).await.map_err(|e| IpcError::Io(e.to_string()))?;
        self.stream.flush().await.map_err(|e| IpcError::Io(e.to_string()))?;
        Ok(())
    }

    async fn read_frame(&mut self) -> Result<(u32, Value), IpcError> {
        let mut header = [0u8; 8];
        tokio::time::timeout(Duration::from_secs(5), self.stream.read_exact(&mut header))
            .await
            .map_err(|_| IpcError::Io("read timed out".into()))?
            .map_err(|e| IpcError::Io(e.to_string()))?;

        let opcode = u32::from_le_bytes(header[0..4].try_into().unwrap());
        let length = u32::from_le_bytes(header[4..8].try_into().unwrap()) as usize;
        if length > 1024 * 1024 {
            return Err(IpcError::Protocol("frame too large".into()));
        }

        let mut body = vec![0u8; length];
        tokio::time::timeout(Duration::from_secs(5), self.stream.read_exact(&mut body))
            .await
            .map_err(|_| IpcError::Io("read timed out".into()))?
            .map_err(|e| IpcError::Io(e.to_string()))?;

        let json: Value = serde_json::from_slice(&body)
            .map_err(|e| IpcError::Protocol(e.to_string()))?;
        Ok((opcode, json))
    }

    async fn read_response(&mut self) -> Result<Value, IpcError> {
        loop {
            let (op, json) = self.read_frame().await?;
            match op {
                OP_FRAME => {
                    if json.get("evt").and_then(|v| v.as_str()) == Some("ERROR") {
                        return Err(IpcError::Protocol(format!("{}", json)));
                    }
                    return Ok(json);
                }
                OP_PING => {
                    let _ = self.write_frame(OP_PONG, &json).await;
                }
                OP_PONG => continue,
                OP_CLOSE => return Err(IpcError::Io("discord closed connection".into())),
                _ => continue,
            }
        }
    }
}

pub async fn connect(app_id: &str) -> Result<DiscordConnection, IpcError> {
    let stream = connect_stream().await?;
    let mut conn = DiscordConnection {
        stream,
        username: String::new(),
    };
    tokio::time::timeout(Duration::from_secs(5), conn.handshake(app_id))
        .await
        .map_err(|_| IpcError::Handshake("handshake timed out".into()))??;
    Ok(conn)
}

#[cfg(unix)]
async fn connect_stream() -> Result<Box<dyn Stream>, IpcError> {
    use tokio::net::UnixStream;
    let runtime_dir = std::env::var("XDG_RUNTIME_DIR").ok();
    let fallback = std::env::var("TMPDIR").unwrap_or_else(|_| "/tmp".to_string());

    for i in 0..10 {
        let path = match &runtime_dir {
            Some(dir) => format!("{}/discord-ipc-{}", dir, i),
            None => format!("{}/discord-ipc-{}", fallback, i),
        };
        if let Ok(stream) = UnixStream::connect(&path).await {
            return Ok(Box::new(stream));
        }
    }
    Err(IpcError::NoDiscord)
}

#[cfg(windows)]
async fn connect_stream() -> Result<Box<dyn Stream>, IpcError> {
    use tokio::net::windows::named_pipe::ClientOptions;
    for i in 0..10 {
        let pipe = format!(r"\\.\pipe\discord-ipc-{}", i);
        let opts = ClientOptions::new();
        if let Ok(stream) = opts.open(&pipe) {
            return Ok(Box::new(stream));
        }
    }
    Err(IpcError::NoDiscord)
}