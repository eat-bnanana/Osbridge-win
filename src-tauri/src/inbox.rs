use super::{
    decode_component, epoch_ms, is_lan, now_iso, safe_filename,
    transfer::{ACCEPT_TIMEOUT, IO_TIMEOUT},
    unique_target, AppState, ChatMessage, ChatPacket, TransferRecord, MAX_CHAT_BODY_BYTES,
    MAX_CHAT_CHARACTERS, TRANSFER_PORT,
};
use http_body_util::{BodyExt, Full, Limited};
use hyper::{
    body::{Bytes, Incoming},
    server::conn::http1,
    service::service_fn,
    Method, Request, Response,
};
use hyper_util::rt::{TokioIo, TokioTimer};
use serde_json::{json, Value};
use std::{convert::Infallible, net::Ipv4Addr, path::PathBuf, sync::Arc, time::Duration};
use tauri::Emitter;
use tokio::{
    io::AsyncWriteExt,
    net::{TcpListener, TcpStream},
    sync::{oneshot, Semaphore},
    time::timeout,
};
use uuid::Uuid;

#[cfg(test)]
mod tests;

enum Notice<'a> {
    Prompt(Value),
    Aborted(&'a str, &'static str),
    Received(&'a TransferRecord),
    Chat(&'a ChatMessage),
}

type Reply = Result<(u16, Value), (u16, &'static str)>;

pub async fn listen(app: tauri::AppHandle, state: Arc<AppState>) {
    let server = match TcpListener::bind((Ipv4Addr::UNSPECIFIED, TRANSFER_PORT)).await {
        Ok(listener) => listener,
        Err(error) => {
            let msg = format!("接收服务未启动：{error}");
            *state.network_error.lock().unwrap() = Some(msg.clone());
            let _ = app.emit("network-status", json!({"error":msg}));
            return;
        }
    };
    *state.is_listening.lock().unwrap() = true;
    let _ = app.emit(
        "network-status",
        json!({"error":state.network_error.lock().ok().and_then(|e| e.clone())}),
    );
    let slots = Arc::new(Semaphore::new(64));
    loop {
        let Ok((stream, remote)) = server.accept().await else {
            tokio::time::sleep(Duration::from_millis(200)).await;
            continue;
        };
        if !is_lan(remote.ip()) {
            continue;
        }
        let Ok(slot) = slots.clone().try_acquire_owned() else {
            continue;
        };
        let app = app.clone();
        let state = state.clone();
        tokio::spawn(async move {
            let _slot = slot;
            serve(stream, &state, ACCEPT_TIMEOUT, |event| match event {
                Notice::Prompt(payload) => {
                    let _ = app.emit("incoming-request", &payload);
                    super::notify(&app, &format!("{} 想发送文件", payload["sender_name"].as_str().unwrap_or("Osbridge")), payload["file_name"].as_str().unwrap_or_default());
                }
                Notice::Aborted(id, reason) => {
                    let _ = app.emit("incoming-aborted", json!({"id":id,"reason":reason}));
                }
                Notice::Received(record) => {
                    state.emit_records(&app);
                    let _ = app.emit("received-file", json!({"record_id":record.id,"path":record.saved_path,"name":record.file_name}));
                    if let Some(path) = &record.saved_path {
                        super::notify_received_file(&app, &record.id, std::path::Path::new(path), &record.peer_name, &record.file_name);
                    }
                }
                Notice::Chat(message) => {
                    state.emit_chat(&app);
                    super::notify_chat_message(&app, message);
                }
            }).await;
        });
    }
}

async fn serve(
    stream: TcpStream,
    state: &AppState,
    limit: Duration,
    event: impl Fn(Notice<'_>) + Sync,
) {
    let service = service_fn(|req| async {
        let result = handle(req, state, limit, &event).await;
        let expired = matches!(result, Err((403, "timeout")));
        let (status, body) =
            result.unwrap_or_else(|(status, reason)| (status, json!({"ok":false,"error":reason})));
        let mut response = Response::builder()
            .status(status)
            .header("Content-Type", "application/json; charset=utf-8");
        if expired {
            response = response.header("X-Osbridge-Reason", "timeout");
        }
        Ok::<_, Infallible>(
            response
                .body(Full::new(Bytes::from(body.to_string())))
                .unwrap(),
        )
    });
    // Keep half-close detection enabled. On EOF hyper drops the in-flight
    // future, including its pending prompt and temporary file.
    let _ = http1::Builder::new()
        .timer(TokioTimer::new())
        .header_read_timeout(IO_TIMEOUT)
        .half_close(false)
        .keep_alive(false)
        .serve_connection(TokioIo::new(stream), service)
        .await;
}

async fn handle(
    req: Request<Incoming>,
    state: &AppState,
    limit: Duration,
    event: &impl Fn(Notice<'_>),
) -> Reply {
    let (head, mut body) = req.into_parts();
    let path = head.uri.path();
    if head.method != Method::POST || !matches!(path, "/api/inbox" | "/api/chat") {
        return Err((404, "not found"));
    }
    let header = |key: &str| head.headers.get(key).and_then(|v| v.to_str().ok());
    let length = header("Content-Length")
        .and_then(|v| v.parse::<u64>().ok())
        .ok_or((400, "missing content length"))?;
    let sender_id = header("X-Sender-Id").ok_or((400, "missing sender id"))?;
    if path == "/api/inbox" && length > crate::MAX_FILE_BYTES {
        return Err((413, "file exceeds the 8 GB limit"));
    }
    if path == "/api/chat" {
        if length > MAX_CHAT_BODY_BYTES {
            return Err((413, "too large"));
        }
        let bytes = timeout(
            IO_TIMEOUT,
            Limited::new(body, MAX_CHAT_BODY_BYTES as usize).collect(),
        )
        .await
        .map_err(|_| (408, "incomplete"))?
        .map_err(|_| (400, "incomplete"))?
        .to_bytes();
        if bytes.len() as u64 != length {
            return Err((400, "incomplete"));
        }
        return chat(
            &bytes,
            sender_id,
            header("X-Sender").unwrap_or_default(),
            state,
            event,
        );
    }
    let name = header("X-File-Name")
        .and_then(safe_filename)
        .ok_or((400, "invalid filename"))?;
    let mut sender = decode_component(header("X-Sender").ok_or((400, "missing sender"))?);
    if sender.is_empty() {
        sender = "LAN device".into()
    }
    let settings = state
        .settings
        .lock()
        .map_err(|_| (500, "settings unavailable"))?
        .clone();
    let dir = PathBuf::from(&settings.download_directory);
    tokio::fs::create_dir_all(&dir)
        .await
        .map_err(|_| (500, "receive folder unavailable"))?;
    let (temp, temp_path) = tempfile::Builder::new()
        .prefix(".osbridge-")
        .suffix(".part")
        .tempfile_in(&dir)
        .map_err(|_| (500, "temporary file failed"))?
        .into_parts();
    let mut file = tokio::fs::File::from_std(temp);
    let mut copied = 0;
    while let Some(chunk) = timeout(IO_TIMEOUT, body.frame())
        .await
        .map_err(|_| (408, "incomplete"))?
    {
        let frame = chunk.map_err(|_| (400, "incomplete"))?;
        if let Some(data) = frame.data_ref() {
            file.write_all(data)
                .await
                .map_err(|_| (500, "write failed"))?;
            copied += data.len() as u64;
        }
    }
    if copied != length {
        return Err((400, "incomplete"));
    }
    file.flush().await.map_err(|_| (500, "write failed"))?;
    drop(file);

    let existing = dir.join(&name);
    let conflict = existing.exists();
    let known = state.peers.lock().ok().is_some_and(|peers| {
        peers
            .get(sender_id)
            .is_some_and(|peer| epoch_ms().saturating_sub(peer.last_seen_ms) < 12_000)
    });
    let overwrite = if settings.auto_receive && known {
        false
    } else {
        let id = Uuid::new_v4().to_string();
        let (tx, rx) = oneshot::channel();
        state
            .pending
            .lock()
            .map_err(|_| (500, "inbox unavailable"))?
            .insert(id.clone(), tx);
        let mut guard = Pending {
            id: &id,
            state,
            event,
            reason: Some("cancelled"),
        };
        let deadline = tokio::time::Instant::now() + limit;
        event(Notice::Prompt(json!({
            "id":id,"file_name":name,"size":length,"sender_name":sender,"sender_id":sender_id,
            "save_directory":settings.download_directory,"has_conflict":conflict,
            "expires_at_ms":epoch_ms()+limit.as_millis() as u64
        })));
        let Ok(Ok((accept, overwrite))) = tokio::time::timeout_at(deadline, rx).await else {
            guard.reason = Some("timeout");
            return Err((403, "timeout"));
        };
        guard.reason = None;
        if !accept {
            return Err((403, "rejected"));
        }
        overwrite && conflict
    };

    // Only serialize the commit, so each simultaneous prompt has its own deadline.
    let target = {
        let _gate = state
            .receive_gate
            .lock()
            .map_err(|_| (500, "inbox unavailable"))?;
        if overwrite {
            temp_path
                .persist(&existing)
                .map_err(|_| (500, "save failed"))?;
            existing
        } else {
            let path = if existing.exists() {
                unique_target(&existing)
            } else {
                existing
            };
            temp_path
                .persist_noclobber(&path)
                .map_err(|_| (500, "save failed"))?;
            path
        }
    };
    let stored_name = target
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    let record = TransferRecord {
        id: Uuid::new_v4().to_string(),
        peer_name: sender,
        peer_id: sender_id.into(),
        direction: "receiving".into(),
        file_name: stored_name.clone(),
        file_count: 1,
        total_bytes: length,
        transferred_bytes: length,
        status: "completed".into(),
        started_at: now_iso(),
        finished_at: Some(now_iso()),
        error_message: None,
        saved_path: Some(target.to_string_lossy().into_owned()),
        source_paths: Vec::new(),
        bytes_per_second: 0.0,
        local_file_deleted: false,
        waiting_for_accept: false,
    };
    if let Ok(mut records) = state.records.lock() {
        records.insert(0, record.clone())
    }
    state.save_records();
    event(Notice::Received(&record));
    Ok((201, json!({"ok":true,"name":stored_name,"size":length})))
}

struct Pending<'a, F: Fn(Notice<'_>)> {
    id: &'a str,
    state: &'a AppState,
    event: &'a F,
    reason: Option<&'static str>,
}

impl<F: Fn(Notice<'_>)> Drop for Pending<'_, F> {
    fn drop(&mut self) {
        if let Ok(mut pending) = self.state.pending.lock() {
            pending.remove(self.id);
        }
        if let Some(reason) = self.reason {
            (self.event)(Notice::Aborted(self.id, reason));
        }
    }
}

fn chat(
    body: &[u8],
    sender_id_header: &str,
    sender_name_header: &str,
    state: &AppState,
    event: &impl Fn(Notice<'_>),
) -> Reply {
    let Ok(packet) = serde_json::from_slice::<ChatPacket>(body) else {
        return Err((400, "invalid chat"));
    };
    let text = packet.text.trim();
    if !["osbridge:chat", "chat"].contains(&packet.kind.as_str())
        || packet.id.trim().is_empty()
        || packet.sender_id.trim().is_empty()
        || packet.sender_id != sender_id_header
        || (packet.sender_name.trim().is_empty() && sender_name_header.is_empty())
        || text.is_empty()
        || text.chars().count() > MAX_CHAT_CHARACTERS
        || packet.sender_id
            == state
                .settings
                .lock()
                .map(|settings| settings.device_id.clone())
                .unwrap_or_default()
    {
        return Err((400, "invalid chat"));
    }

    let sender_name = if packet.sender_name.trim().is_empty() {
        decode_component(sender_name_header)
    } else {
        packet.sender_name.trim().to_string()
    };
    let recipient_id = packet
        .recipient_id
        .as_deref()
        .map(str::trim)
        .filter(|recipient| !recipient.is_empty())
        .map(str::to_string);
    let local_device_id = state
        .settings
        .lock()
        .map(|settings| settings.device_id.clone())
        .unwrap_or_default();
    if recipient_id
        .as_ref()
        .is_some_and(|recipient| recipient != &local_device_id)
    {
        return Ok((200, json!({"ok":true,"id":packet.id})));
    }
    let message = ChatMessage {
        id: packet.id.trim().to_string(),
        sender_id: packet.sender_id,
        sender_name,
        text: text.to_string(),
        sent_at: chrono::DateTime::<chrono::Utc>::from_timestamp_millis(packet.at)
            .map(|date| date.to_rfc3339())
            .unwrap_or_else(now_iso),
        is_local: false,
        status: "sent".into(),
        recipient_name: recipient_id.as_ref().map(|_| {
            state
                .settings
                .lock()
                .map(|settings| settings.device_name.clone())
                .unwrap_or_default()
        }),
        recipient_id,
    };
    let inserted = if let Ok(mut messages) = state.chat_messages.lock() {
        if messages.iter().any(|existing| existing.id == message.id) {
            false
        } else {
            messages.push(message.clone());
            true
        }
    } else {
        false
    };
    if inserted {
        if let Ok(mut conversations) = state.unread_chat_by_conversation.lock() {
            let count = conversations
                .entry(message.conversation_id().to_string())
                .or_default();
            *count = count.saturating_add(1);
            if let Ok(mut total) = state.unread_chat_count.lock() {
                *total = conversations.values().copied().sum();
            }
        }
        state.save_chat();
        event(Notice::Chat(&message));
    }
    Ok((200, json!({"ok":true,"id":message.id})))
}
