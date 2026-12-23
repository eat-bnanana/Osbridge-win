use super::{is_lan, uri_component, Peer, Settings, TRANSFER_PORT};
use std::{io, net::SocketAddr, path::Path, time::Duration};
use tokio::fs::File;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;
use tokio::time::{timeout, Instant};
use tokio_util::sync::CancellationToken;

#[cfg(test)]
mod tests;

pub const ACCEPT_TIMEOUT: Duration = Duration::from_secs(60);
const RESPONSE_TIMEOUT: Duration = Duration::from_secs(ACCEPT_TIMEOUT.as_secs() + 5);
pub const IO_TIMEOUT: Duration = Duration::from_secs(30);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Debug)]
pub enum SendError {
    Cancelled,
    AcceptTimeout,
    Rejected,
    Failed(String),
}

impl SendError {
    pub fn message(&self) -> String {
        match self {
            Self::Cancelled => "已取消发送。".into(),
            Self::AcceptTimeout => "对方长时间未接收，发送已停止。".into(),
            Self::Rejected => "对方拒绝了这次传输。".into(),
            Self::Failed(msg) => msg.clone(),
        }
    }
}

impl From<io::Error> for SendError {
    fn from(err: io::Error) -> Self {
        Self::Failed(err.to_string())
    }
}

async fn write_all(stream: &mut TcpStream, mut bytes: &[u8]) -> Result<(), SendError> {
    while !bytes.is_empty() {
        let n = timeout(IO_TIMEOUT, stream.write(bytes))
            .await
            .map_err(|_| SendError::Failed("发送超时，请检查网络后重试。".into()))??;
        if n == 0 {
            return Err(io::Error::from(io::ErrorKind::WriteZero).into());
        }
        bytes = &bytes[n..];
    }
    Ok(())
}

// Read just the bounded response head. A peer can leave the connection open
// after acknowledging the file, so waiting for EOF would lose valid receipts.
async fn response(stream: TcpStream) -> Result<(), SendError> {
    let start = Instant::now();
    let mut lines = BufReader::new(stream.take(16 * 1024)).lines();
    let first = lines.next_line().await?.unwrap_or_default();
    let mut parts = first.split_ascii_whitespace();
    if !matches!(parts.next(), Some("HTTP/1.0" | "HTTP/1.1")) {
        return Err(SendError::Failed("未收到有效的接收响应。".into()));
    }
    let status = parts.next();
    let mut expired = false;
    loop {
        let Some(line) = lines.next_line().await? else {
            return Err(SendError::Failed("接收响应不完整。".into()));
        };
        if line.is_empty() {
            break;
        }
        if let Some((key, value)) = line.split_once(':') {
            if key.eq_ignore_ascii_case("X-Osbridge-Reason") && value.trim() == "timeout" {
                expired = true;
            }
        }
    }
    match status {
        Some("200" | "201") => Ok(()),
        // macOS 1.5.2 returns the same 403 for an explicit decline and an expired prompt.
        Some("403") if expired || start.elapsed() >= ACCEPT_TIMEOUT => {
            Err(SendError::AcceptTimeout)
        }
        Some("403") => Err(SendError::Rejected),
        Some("400") => Err(SendError::Failed(
            "对方无法识别文件，请检查文件名和客户端版本。".into(),
        )),
        Some("404") => Err(SendError::Failed(
            "对方不支持文件接收，请检查客户端版本。".into(),
        )),
        Some("408") => Err(SendError::Failed("对方接收超时，请检查网络后重试。".into())),
        Some("500") => Err(SendError::Failed(
            "对方无法保存文件，请检查接收目录权限和剩余空间。".into(),
        )),
        _ => Err(SendError::Failed("传输中断，请检查网络后重试。".into())),
    }
}

pub struct Upload<'a> {
    pub peer: &'a Peer,
    pub path: &'a Path,
    pub settings: &'a Settings,
    pub size: u64,
}

impl Upload<'_> {
    pub async fn send(
        &self,
        cancel: &CancellationToken,
        progress: impl FnMut(u64),
    ) -> Result<(), SendError> {
        // Dropping the pending future closes this transfer's socket, including
        // while connecting, writing, or waiting for a receive decision.
        cancel
            .run_until_cancelled(self.upload(progress, RESPONSE_TIMEOUT))
            .await
            .unwrap_or(Err(SendError::Cancelled))
    }

    async fn upload(
        &self,
        mut progress: impl FnMut(u64),
        response_timeout: Duration,
    ) -> Result<(), SendError> {
        let ip = self
            .peer
            .host
            .parse()
            .ok()
            .filter(|ip| is_lan(*ip))
            .ok_or_else(|| SendError::Failed("无效的局域网设备地址。".into()))?;
        let target = SocketAddr::new(
            ip,
            if self.peer.port == 0 {
                TRANSFER_PORT
            } else {
                self.peer.port
            },
        );
        let name = self
            .path
            .file_name()
            .ok_or_else(|| SendError::Failed("文件名无效".into()))?
            .to_string_lossy();
        let mut file = File::open(self.path)
            .await
            .map_err(|err| match err.kind() {
                io::ErrorKind::NotFound => {
                    SendError::Failed("文件已被移动或删除，请重新选择。".into())
                }
                io::ErrorKind::PermissionDenied => {
                    SendError::Failed("无法读取文件，请检查访问权限。".into())
                }
                _ => err.into(),
            })?;
        if file.metadata().await?.len() != self.size {
            return Err(SendError::Failed("文件大小已更改，请重试。".into()));
        }
        let mut stream = timeout(CONNECT_TIMEOUT, TcpStream::connect(target))
            .await
            .map_err(|_| {
                SendError::Failed(format!("连接 {target} 超时，请检查对方网络和防火墙。"))
            })?
            .map_err(|e| {
                SendError::Failed(format!(
                    "无法连接 {target}，请确认对方已启动 Osbridge。({e})"
                ))
            })?;
        let headers = format!(
            "POST /api/inbox HTTP/1.1\r\nHost: {target}\r\nContent-Type: application/octet-stream\r\nContent-Length: {}\r\nX-File-Name: {}\r\nX-Sender: {}\r\nX-Sender-Id: {}\r\nConnection: close\r\n\r\n",
            self.size, uri_component(&name), uri_component(&self.settings.device_name), self.settings.device_id);
        write_all(&mut stream, headers.as_bytes()).await?;
        let mut buf = vec![0u8; 256 * 1024];
        let mut sent = 0;
        let mut last_event = Instant::now();
        while sent < self.size {
            let count = (self.size - sent).min(buf.len() as u64) as usize;
            let n = file.read(&mut buf[..count]).await?;
            if n == 0 {
                return Err(io::Error::from(io::ErrorKind::UnexpectedEof).into());
            }
            write_all(&mut stream, &buf[..n]).await?;
            sent += n as u64;
            if sent < self.size && last_event.elapsed() >= Duration::from_millis(200) {
                progress(sent);
                last_event = Instant::now();
            }
        }
        progress(sent);
        timeout(response_timeout, response(stream))
            .await
            .map_err(|_| SendError::AcceptTimeout)?
    }
}
