#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use chrono::Utc;
use percent_encoding::{percent_decode_str, utf8_percent_encode, NON_ALPHANUMERIC};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs;
use std::net::{IpAddr, Ipv4Addr, UdpSocket};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::{Emitter, Manager, State};
use tauri_plugin_notification::NotificationExt;
use tokio::sync::oneshot;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

mod chat;
mod discovery;
mod inbox;
mod transfer;
mod update;

const DISCOVERY_PORT: u16 = 48922;
const TRANSFER_PORT: u16 = 48921;
const PROTOCOL: &str = "osbridge-lan-v1";
const RELEASES_URL: &str = concat!(env!("CARGO_PKG_REPOSITORY"), "/releases/latest");
const MAX_CHAT_CHARACTERS: usize = 4_000;
const MAX_CHAT_BODY_BYTES: u64 = 16 * 1024;
const MAX_FILE_BYTES: u64 = 8 * 1024 * 1024 * 1024;
const CHAT_BROADCAST_ID: &str = "broadcast";

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
struct Settings {
    device_id: String,
    device_name: String,
    download_directory: String,
    auto_receive: bool,
    launch_at_login: bool,
    keep_in_tray: bool,
    appearance: String,
    language: String,
    known_peer_ids: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        let name = std::env::var("COMPUTERNAME").unwrap_or_else(|_| "Windows PC".into());
        let downloads = dirs::download_dir()
            .unwrap_or_else(|| dirs::home_dir().unwrap_or_default().join("Downloads"));
        Self {
            device_id: Uuid::new_v4().to_string(),
            device_name: name,
            download_directory: downloads.join("Osbridge").to_string_lossy().into_owned(),
            auto_receive: false,
            launch_at_login: false,
            keep_in_tray: false,
            appearance: "system".into(),
            language: "system".into(),
            known_peer_ids: Vec::new(),
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
struct Peer {
    id: String,
    name: String,
    host: String,
    port: u16,
    platform: String,
    last_seen_ms: u64,
    is_online: bool,
}

#[derive(Clone, Serialize, Deserialize)]
struct TransferRecord {
    id: String,
    peer_name: String,
    peer_id: String,
    direction: String,
    file_name: String,
    file_count: u32,
    total_bytes: u64,
    transferred_bytes: u64,
    status: String,
    started_at: String,
    finished_at: Option<String>,
    error_message: Option<String>,
    saved_path: Option<String>,
    source_paths: Vec<String>,
    bytes_per_second: f64,
    local_file_deleted: bool,
    #[serde(default)]
    waiting_for_accept: bool,
}

impl TransferRecord {
    fn finished(&self) -> bool {
        matches!(self.status.as_str(), "completed" | "failed" | "cancelled")
    }
}

#[derive(Clone, Serialize, Deserialize)]
struct ChatMessage {
    id: String,
    sender_id: String,
    sender_name: String,
    text: String,
    sent_at: String,
    is_local: bool,
    status: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    recipient_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    recipient_name: Option<String>,
}

impl ChatMessage {
    fn is_direct(&self) -> bool {
        self.recipient_id.as_ref().is_some_and(|id| !id.is_empty())
    }

    fn conversation_id(&self) -> &str {
        if !self.is_direct() {
            CHAT_BROADCAST_ID
        } else if self.is_local {
            self.recipient_id.as_deref().unwrap_or(CHAT_BROADCAST_ID)
        } else {
            &self.sender_id
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ChatPacket {
    #[serde(rename = "type")]
    kind: String,
    id: String,
    sender_id: String,
    sender_name: String,
    text: String,
    at: i64,
    #[serde(default)]
    recipient_id: Option<String>,
}

#[derive(Serialize)]
struct ClipboardSnapshot {
    kind: String,
    preview: String,
    item_count: usize,
    byte_count: u64,
}

struct AppState {
    root: PathBuf,
    settings: Mutex<Settings>,
    peers: Mutex<HashMap<String, Peer>>,
    records: Mutex<Vec<TransferRecord>>,
    chat_messages: Mutex<Vec<ChatMessage>>,
    unread_chat_count: Mutex<u32>,
    unread_chat_by_conversation: Mutex<HashMap<String, u32>>,
    pending: Mutex<HashMap<String, oneshot::Sender<(bool, bool)>>>,
    receive_gate: Mutex<()>,
    sending: Mutex<Option<CancellationToken>>,
    is_listening: Mutex<bool>,
    network_error: Mutex<Option<String>>,
}

#[derive(Serialize)]
struct StateView {
    settings: Settings,
    peers: Vec<Peer>,
    records: Vec<TransferRecord>,
    chat_messages: Vec<ChatMessage>,
    unread_chat_count: u32,
    unread_chat_by_conversation: HashMap<String, u32>,
    is_listening: bool,
    network_error: Option<String>,
    local_ip: String,
    protocol: &'static str,
    version: &'static str,
}

impl AppState {
    fn create() -> Self {
        let root = dirs::config_dir()
            .unwrap_or_else(|| dirs::home_dir().unwrap_or_default().join("AppData/Roaming"))
            .join("Osbridge");
        Self::load(root)
    }

    fn load(root: PathBuf) -> Self {
        let _ = fs::create_dir_all(&root);
        let settings_path = root.join("settings.json");
        let mut settings = fs::read(&settings_path)
            .ok()
            .and_then(|x| serde_json::from_slice::<Settings>(&x).ok())
            .unwrap_or_default();
        if settings.device_id.is_empty() {
            settings.device_id = Uuid::new_v4().to_string();
        }
        if settings.device_name.trim().is_empty() {
            settings.device_name =
                std::env::var("COMPUTERNAME").unwrap_or_else(|_| "Windows PC".into());
        }
        if !settings_path.exists() {
            // Reuse the advertised ID even if the app exits before the first edit.
            let _ = write_settings(&settings_path, &settings);
        }
        let _ = fs::create_dir_all(&settings.download_directory);
        let records_path = root.join("history.json");
        let mut records = fs::read(records_path)
            .ok()
            .and_then(|x| serde_json::from_slice::<Vec<TransferRecord>>(&x).ok())
            .unwrap_or_default();
        records.retain(TransferRecord::finished);
        records.truncate(200);
        let chat_messages = chat::load_history(&root.join("chat.json"));
        Self {
            root,
            settings: Mutex::new(settings),
            peers: Mutex::new(HashMap::new()),
            records: Mutex::new(records),
            chat_messages: Mutex::new(chat_messages),
            unread_chat_count: Mutex::new(0),
            unread_chat_by_conversation: Mutex::new(HashMap::new()),
            pending: Mutex::new(HashMap::new()),
            receive_gate: Mutex::new(()),
            sending: Mutex::new(None),
            is_listening: Mutex::new(false),
            network_error: Mutex::new(None),
        }
    }
    fn settings_path(&self) -> PathBuf {
        self.root.join("settings.json")
    }
    fn history_path(&self) -> PathBuf {
        self.root.join("history.json")
    }
    fn chat_path(&self) -> PathBuf {
        self.root.join("chat.json")
    }
    fn save_settings(&self) {
        if let Ok(s) = self.settings.lock() {
            let _ = write_settings(&self.settings_path(), &s);
        }
    }
    fn save_records(&self) {
        if let Ok(mut r) = self.records.lock() {
            let mut finished = 0;
            r.retain(|record| {
                if record.finished() {
                    finished += 1;
                    finished <= 200
                } else {
                    true
                }
            });
            let history = r
                .iter()
                .filter(|record| record.finished())
                .collect::<Vec<_>>();
            let _ = fs::write(
                self.history_path(),
                serde_json::to_vec_pretty(&history).unwrap_or_default(),
            );
        }
    }
    fn emit_records(&self, app: &tauri::AppHandle) {
        if let Ok(r) = self.records.lock() {
            let _ = app.emit("history-updated", r.clone());
        }
    }
    fn save_chat(&self) {
        if let Ok(mut messages) = self.chat_messages.lock() {
            chat::save_history(&self.chat_path(), &mut messages);
        }
    }
    fn emit_chat(&self, app: &tauri::AppHandle) {
        let messages = self
            .chat_messages
            .lock()
            .map(|x| x.clone())
            .unwrap_or_default();
        let unread_chat_count = self
            .unread_chat_count
            .lock()
            .map(|x| *x)
            .unwrap_or_default();
        let unread_chat_by_conversation = self
            .unread_chat_by_conversation
            .lock()
            .map(|x| x.clone())
            .unwrap_or_default();
        let _ = app.emit(
            "chat-updated",
            json!({"messages":messages,"unread_chat_count":unread_chat_count,"unread_chat_by_conversation":unread_chat_by_conversation}),
        );
    }
    fn peer_list(&self) -> Vec<Peer> {
        let now = epoch_ms();
        self.peers
            .lock()
            .map(|p| {
                p.values()
                    .cloned()
                    .map(|mut x| {
                        x.is_online = now.saturating_sub(x.last_seen_ms) < 12_000;
                        x
                    })
                    .collect()
            })
            .unwrap_or_default()
    }
}

fn epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}
fn now_iso() -> String {
    Utc::now().to_rfc3339()
}

#[tauri::command]
fn get_state(state: State<'_, Arc<AppState>>) -> StateView {
    StateView {
        settings: state.settings.lock().map(|x| x.clone()).unwrap_or_default(),
        peers: state.peer_list(),
        records: state.records.lock().map(|x| x.clone()).unwrap_or_default(),
        chat_messages: state
            .chat_messages
            .lock()
            .map(|x| x.clone())
            .unwrap_or_default(),
        unread_chat_count: state
            .unread_chat_count
            .lock()
            .map(|x| *x)
            .unwrap_or_default(),
        unread_chat_by_conversation: state
            .unread_chat_by_conversation
            .lock()
            .map(|x| x.clone())
            .unwrap_or_default(),
        is_listening: *state.is_listening.lock().unwrap_or_else(|e| e.into_inner()),
        network_error: state.network_error.lock().ok().and_then(|x| x.clone()),
        local_ip: local_ipv4().to_string(),
        protocol: PROTOCOL,
        version: env!("CARGO_PKG_VERSION"),
    }
}

#[tauri::command]
fn file_info(path: String) -> Result<Value, String> {
    let p = Path::new(&path);
    let metadata = fs::metadata(p).map_err(|e| e.to_string())?;
    if !metadata.is_file() {
        return Err("选择的项目不是文件".into());
    }
    Ok(json!({"name": p.file_name().unwrap_or_default().to_string_lossy(), "size": metadata.len()}))
}

#[tauri::command]
fn is_directory(path: String) -> bool {
    Path::new(&path).is_dir()
}

#[tauri::command]
fn collect_files(path: String) -> Result<Vec<Value>, String> {
    fn visit(path: &Path, output: &mut Vec<Value>) -> Result<(), String> {
        let metadata = fs::metadata(path).map_err(|e| e.to_string())?;
        if metadata.is_file() {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            output.push(json!({"path":path.to_string_lossy(),"name":name,"size":metadata.len()}));
        } else if metadata.is_dir() {
            let entries = fs::read_dir(path).map_err(|e| e.to_string())?;
            for entry in entries {
                let entry = entry.map_err(|e| e.to_string())?;
                if entry.file_type().map_err(|e| e.to_string())?.is_symlink() {
                    continue;
                }
                let child = entry.path();
                if child
                    .file_name()
                    .is_some_and(|n| !n.to_string_lossy().starts_with('.'))
                {
                    visit(&child, output)?;
                }
            }
        }
        Ok(())
    }
    let mut output = Vec::new();
    visit(Path::new(&path), &mut output)?;
    Ok(output)
}

fn write_settings(path: &Path, settings: &Settings) -> std::io::Result<()> {
    let mut file = tempfile::NamedTempFile::new_in(path.parent().unwrap_or(Path::new(".")))?;
    serde_json::to_writer_pretty(&mut file, settings)?;
    file.as_file().sync_all()?;
    file.persist(path).map_err(|e| e.error)?;
    Ok(())
}

fn rename_device(path: &Path, settings: &Mutex<Settings>, name: &str) -> Result<String, String> {
    let clean = name.trim();
    if clean.is_empty() {
        return Err("设备名称不能为空".into());
    }
    let mut current = settings.lock().map_err(|_| "设置不可用")?;
    let mut next = current.clone();
    next.device_name = clean.chars().take(80).collect();
    write_settings(path, &next).map_err(|err| format!("无法保存设备名称：{err}"))?;
    *current = next;
    Ok(current.device_name.clone())
}

#[tauri::command]
fn set_device_name(
    name: String,
    state: State<'_, Arc<AppState>>,
    app: tauri::AppHandle,
) -> Result<String, String> {
    let saved = rename_device(&state.settings_path(), &state.settings, &name)?;
    broadcast_hello(&app, &state);
    Ok(saved)
}

#[tauri::command]
fn set_download_directory(path: String, state: State<'_, Arc<AppState>>) -> Result<(), String> {
    let p = PathBuf::from(path);
    fs::create_dir_all(&p).map_err(|e| e.to_string())?;
    state
        .settings
        .lock()
        .map_err(|_| "设置不可用")?
        .download_directory = p.to_string_lossy().into_owned();
    state.save_settings();
    Ok(())
}

#[tauri::command]
fn set_setting(key: String, value: String, state: State<'_, Arc<AppState>>) -> Result<(), String> {
    let mut s = state.settings.lock().map_err(|_| "设置不可用")?;
    match key.as_str() {
        "appearance" if ["system", "light", "dark"].contains(&value.as_str()) => {
            s.appearance = value
        }
        "language" if ["system", "zh-Hans", "en"].contains(&value.as_str()) => s.language = value,
        "auto_receive" => s.auto_receive = value == "true",
        "launch_at_login" => {
            let enable = value == "true";
            set_launch_at_login(enable, &s.device_name)?;
            s.launch_at_login = enable;
        }
        "keep_in_tray" => s.keep_in_tray = value == "true",
        _ => return Err("不支持的设置".into()),
    }
    drop(s);
    state.save_settings();
    Ok(())
}

#[tauri::command]
fn rescan(app: tauri::AppHandle, state: State<'_, Arc<AppState>>) {
    broadcast_hello(&app, &state);
}

#[tauri::command]
fn resolve_receive(
    request_id: String,
    accept: bool,
    overwrite: bool,
    state: State<'_, Arc<AppState>>,
) -> Result<(), String> {
    let tx = state
        .pending
        .lock()
        .map_err(|_| "接收请求不可用")?
        .remove(&request_id)
        .ok_or("接收请求已过期")?;
    tx.send((accept, overwrite))
        .map_err(|_| "接收请求已关闭".to_string())
}

#[tauri::command]
async fn send_files(
    peer_id: String,
    paths: Vec<String>,
    state: State<'_, Arc<AppState>>,
    app: tauri::AppHandle,
) -> Result<Value, String> {
    if paths.is_empty() {
        return Err("请先添加文件".into());
    }
    let peer = state
        .peer_list()
        .into_iter()
        .find(|p| p.id == peer_id && p.is_online)
        .ok_or("目标设备已离线，请重新选择设备。")?;
    // Check each source as it is opened, so a missing file cannot block the queue.
    run_send_files(peer, Some(paths), state.inner().clone(), app).await
}

#[tauri::command]
fn mark_chat_read(conversation_id: String, state: State<'_, Arc<AppState>>, app: tauri::AppHandle) {
    if let Ok(mut conversations) = state.unread_chat_by_conversation.lock() {
        conversations.remove(&conversation_id);
        if let Ok(mut total) = state.unread_chat_count.lock() {
            *total = conversations.values().copied().sum();
        }
    }
    state.emit_chat(&app);
}

fn chat_recipients(peers: Vec<Peer>, recipient_id: Option<&str>) -> Vec<Peer> {
    peers
        .into_iter()
        .filter(|peer| {
            peer.is_online && recipient_id.map_or(true, |recipient| peer.id == recipient)
        })
        .collect()
}

#[tauri::command]
fn send_chat_message(
    text: String,
    recipient_id: Option<String>,
    state: State<'_, Arc<AppState>>,
    app: tauri::AppHandle,
) -> Result<(), String> {
    let text = text.trim().to_string();
    if text.is_empty() {
        return Err("消息不能为空".into());
    }
    if text.chars().count() > MAX_CHAT_CHARACTERS {
        return Err("消息不能超过 4000 个字符".into());
    }
    if text.len() > MAX_CHAT_BODY_BYTES as usize {
        return Err("消息太长".into());
    }
    let peers = chat_recipients(state.peer_list(), recipient_id.as_deref());
    if recipient_id.is_some() && peers.is_empty() {
        return Err("目标设备已离线，请重新选择设备。".into());
    }
    let settings = state.settings.lock().map_err(|_| "设置不可用")?.clone();
    let id = Uuid::new_v4().to_string();
    let packet = json!({
        "type":"osbridge:chat",
        "id":id,
        "senderId":settings.device_id,
        "senderName":settings.device_name,
        "text":text,
        "at":epoch_ms(),
        "recipientId":recipient_id
    });
    if packet.to_string().len() > MAX_CHAT_BODY_BYTES as usize {
        return Err("消息编码后不能超过 16 KiB".into());
    }
    let message = ChatMessage {
        id: id.clone(),
        sender_id: settings.device_id,
        sender_name: settings.device_name,
        text,
        sent_at: now_iso(),
        is_local: true,
        status: "sending".into(),
        recipient_id,
        recipient_name: peers.first().map(|peer| peer.name.clone()),
    };
    {
        let mut messages = state.chat_messages.lock().map_err(|_| "聊天记录不可用")?;
        if messages.iter().any(|m| m.is_local && m.status == "sending") {
            return Err("上一条消息正在发送，请稍后再试。".into());
        }
        messages.push(message.clone());
    }
    state.save_chat();
    state.emit_chat(&app);
    if peers.is_empty() {
        if let Ok(mut messages) = state.chat_messages.lock() {
            if let Some(message) = messages.iter_mut().find(|message| message.id == id) {
                message.status = "failed".into();
            }
        }
        state.save_chat();
        state.emit_chat(&app);
        return Err("暂时没有在线设备".into());
    }

    let state = state.inner().clone();
    tauri::async_runtime::spawn(async move {
        let result = chat::deliver(peers, &message, &packet).await;
        if let Ok(mut messages) = state.chat_messages.lock() {
            if let Some(local) = messages.iter_mut().find(|item| item.id == id) {
                local.status = result.status().into();
            }
        }
        state.save_chat();
        state.emit_chat(&app);
        if let Some(notice) = result.notice() {
            let _ = app.emit("chat-delivery", notice);
        }
    });
    Ok(())
}

#[tauri::command]
async fn get_clipboard_snapshot() -> Result<ClipboardSnapshot, String> {
    tauri::async_runtime::spawn_blocking(|| read_clipboard_payload().map(|p| p.snapshot()))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn send_clipboard(
    peer_id: String,
    state: State<'_, Arc<AppState>>,
    app: tauri::AppHandle,
) -> Result<Value, String> {
    let peer = state
        .peer_list()
        .into_iter()
        .find(|p| p.id == peer_id && p.is_online)
        .ok_or("目标设备已离线，请重新选择设备。")?;
    run_send_files(peer, None, state.inner().clone(), app).await
}

enum ClipboardPayload {
    Empty,
    Files(Vec<PathBuf>),
    Pdf(Vec<u8>),
    Image(Vec<u8>),
    Text(String),
    Unsupported,
}

impl ClipboardPayload {
    fn snapshot(&self) -> ClipboardSnapshot {
        match self {
            Self::Empty => ClipboardSnapshot {
                kind: "empty".into(),
                preview: String::new(),
                item_count: 0,
                byte_count: 0,
            },
            Self::Files(paths) => {
                let existing = clipboard_file_paths(paths);
                let byte_count = existing
                    .iter()
                    .filter_map(|path| fs::metadata(path).ok())
                    .map(|metadata| metadata.len())
                    .sum();
                let names: Vec<String> = existing
                    .iter()
                    .take(3)
                    .map(|path| {
                        path.file_name()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .into_owned()
                    })
                    .collect();
                let preview = if existing.len() > 3 {
                    format!("{}…", names.join("、"))
                } else {
                    names.join("、")
                };
                ClipboardSnapshot {
                    kind: if existing.is_empty() {
                        "unsupported"
                    } else {
                        "files"
                    }
                    .into(),
                    preview,
                    item_count: existing.len(),
                    byte_count,
                }
            }
            Self::Pdf(bytes) => ClipboardSnapshot {
                kind: "pdf".into(),
                preview: "PDF".into(),
                item_count: 1,
                byte_count: bytes.len() as u64,
            },
            Self::Image(bytes) => ClipboardSnapshot {
                kind: "image".into(),
                preview: "BMP".into(),
                item_count: 1,
                byte_count: bytes.len() as u64,
            },
            Self::Text(text) => {
                let flattened = text
                    .replace("\r\n", "\n")
                    .replace('\n', " ")
                    .trim()
                    .to_string();
                let preview: String = flattened.chars().take(80).collect();
                ClipboardSnapshot {
                    kind: "text".into(),
                    preview: if flattened.chars().count() > 80 {
                        format!("{preview}…")
                    } else {
                        preview
                    },
                    item_count: 1,
                    byte_count: text.len() as u64,
                }
            }
            Self::Unsupported => ClipboardSnapshot {
                kind: "unsupported".into(),
                preview: String::new(),
                item_count: 0,
                byte_count: 0,
            },
        }
    }

    fn materialize(self, directory: &Path) -> Result<Vec<String>, String> {
        fs::create_dir_all(directory).map_err(|e| e.to_string())?;
        match self {
            Self::Files(paths) => {
                let files: Vec<String> = clipboard_file_paths(&paths)
                    .into_iter()
                    .map(|path| path.to_string_lossy().into_owned())
                    .collect();
                if files.is_empty() {
                    return Err("剪贴板中的文件已不存在".into());
                }
                Ok(files)
            }
            Self::Pdf(bytes) => {
                let path = unique_clipboard_path(directory, "pdf");
                fs::write(&path, bytes).map_err(|e| e.to_string())?;
                Ok(vec![path.to_string_lossy().into_owned()])
            }
            Self::Image(dib) => {
                let path = unique_clipboard_path(directory, "bmp");
                fs::write(&path, dib_to_bmp(&dib)?).map_err(|e| e.to_string())?;
                Ok(vec![path.to_string_lossy().into_owned()])
            }
            Self::Text(text) => {
                if text.trim().is_empty() {
                    return Err("剪贴板没有可发送的内容".into());
                }
                let path = unique_clipboard_path(directory, "txt");
                fs::write(&path, text.as_bytes()).map_err(|e| e.to_string())?;
                Ok(vec![path.to_string_lossy().into_owned()])
            }
            Self::Empty => Err("剪贴板为空".into()),
            Self::Unsupported => Err("剪贴板内容格式暂不支持".into()),
        }
    }
}

fn clipboard_file_paths(paths: &[PathBuf]) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for path in paths {
        if path.is_file() {
            files.push(path.clone());
        } else if path.is_dir() {
            if let Ok(items) = collect_files(path.to_string_lossy().into_owned()) {
                files.extend(items.into_iter().filter_map(|item| {
                    item.get("path").and_then(Value::as_str).map(PathBuf::from)
                }));
            }
        }
    }
    files
}

fn unique_clipboard_path(directory: &Path, extension: &str) -> PathBuf {
    directory.join(format!(
        "Clipboard-{}-{}.{}",
        Utc::now().format("%Y%m%d-%H%M%S"),
        Uuid::new_v4().simple(),
        extension
    ))
}

#[cfg(windows)]
fn read_clipboard_payload() -> Result<ClipboardPayload, String> {
    use std::ptr::null_mut;
    use windows_sys::Win32::System::DataExchange::{
        CloseClipboard, EnumClipboardFormats, GetClipboardData, IsClipboardFormatAvailable,
        OpenClipboard, RegisterClipboardFormatW,
    };
    use windows_sys::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
    use windows_sys::Win32::UI::Shell::DragQueryFileW;

    const CF_DIB: u32 = 8;
    const CF_HDROP: u32 = 15;
    const CF_UNICODETEXT: u32 = 13;
    const CF_DIBV5: u32 = 17;

    struct ClipboardGuard;
    impl Drop for ClipboardGuard {
        fn drop(&mut self) {
            unsafe { CloseClipboard() };
        }
    }

    unsafe fn bytes_for_format(format: u32) -> Option<Vec<u8>> {
        let handle = GetClipboardData(format);
        if handle.is_null() {
            return None;
        }
        let size = GlobalSize(handle);
        if size == 0 {
            return None;
        }
        let pointer = GlobalLock(handle);
        if pointer.is_null() {
            return None;
        }
        let result = std::slice::from_raw_parts(pointer.cast::<u8>(), size).to_vec();
        GlobalUnlock(handle);
        Some(result)
    }

    unsafe {
        if OpenClipboard(null_mut()) == 0 {
            return Err("剪贴板当前不可用，请稍后重试".into());
        }
        let _guard = ClipboardGuard;

        if IsClipboardFormatAvailable(CF_HDROP) != 0 {
            let handle = GetClipboardData(CF_HDROP);
            if !handle.is_null() {
                let drop = handle.cast();
                let count = DragQueryFileW(drop, u32::MAX, null_mut(), 0);
                let mut paths = Vec::with_capacity(count as usize);
                for index in 0..count {
                    let length = DragQueryFileW(drop, index, null_mut(), 0);
                    let mut buffer = vec![0u16; length as usize + 1];
                    let written =
                        DragQueryFileW(drop, index, buffer.as_mut_ptr(), buffer.len() as u32);
                    if written > 0 {
                        let path = String::from_utf16_lossy(&buffer[..written as usize]);
                        paths.push(PathBuf::from(path));
                    }
                }
                if !paths.is_empty() {
                    return Ok(ClipboardPayload::Files(paths));
                }
            }
        }

        for name in ["application/pdf", "Portable Document Format", "PDF"] {
            let wide: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
            let format = RegisterClipboardFormatW(wide.as_ptr());
            if format != 0 && IsClipboardFormatAvailable(format) != 0 {
                if let Some(bytes) = bytes_for_format(format) {
                    if !bytes.is_empty() {
                        return Ok(ClipboardPayload::Pdf(bytes));
                    }
                }
            }
        }
        for format in [CF_DIBV5, CF_DIB] {
            if IsClipboardFormatAvailable(format) != 0 {
                if let Some(bytes) = bytes_for_format(format) {
                    if !bytes.is_empty() {
                        return Ok(ClipboardPayload::Image(bytes));
                    }
                }
            }
        }
        if IsClipboardFormatAvailable(CF_UNICODETEXT) != 0 {
            if let Some(bytes) = bytes_for_format(CF_UNICODETEXT) {
                let words: Vec<u16> = bytes
                    .chunks_exact(2)
                    .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
                    .take_while(|word| *word != 0)
                    .collect();
                let text = String::from_utf16_lossy(&words);
                if !text.trim().is_empty() {
                    return Ok(ClipboardPayload::Text(text));
                }
            }
        }
        if EnumClipboardFormats(0) == 0 {
            Ok(ClipboardPayload::Empty)
        } else {
            Ok(ClipboardPayload::Unsupported)
        }
    }
}

#[cfg(not(windows))]
fn read_clipboard_payload() -> Result<ClipboardPayload, String> {
    Ok(ClipboardPayload::Unsupported)
}

fn dib_to_bmp(dib: &[u8]) -> Result<Vec<u8>, String> {
    if dib.len() < 40 {
        return Err("剪贴板中的图片格式无效".into());
    }
    let header_size = u32::from_le_bytes(dib[0..4].try_into().unwrap()) as usize;
    if header_size < 40 || header_size > dib.len() {
        return Err("剪贴板中的图片格式无效".into());
    }
    let bit_depth = u16::from_le_bytes(dib[14..16].try_into().unwrap());
    let compression = u32::from_le_bytes(dib[16..20].try_into().unwrap());
    let colors_used = u32::from_le_bytes(dib[32..36].try_into().unwrap());
    let masks_len = if header_size == 40 && compression == 3 {
        12
    } else if header_size == 40 && compression == 6 {
        16
    } else {
        0
    };
    let palette_count = if colors_used != 0 {
        colors_used as usize
    } else if bit_depth <= 8 {
        1usize << bit_depth
    } else {
        0
    };
    let pixel_offset = 14usize
        .checked_add(header_size)
        .and_then(|value| value.checked_add(masks_len))
        .and_then(|value| value.checked_add(palette_count.saturating_mul(4)))
        .ok_or("剪贴板中的图片过大")?;
    let file_size = 14usize
        .checked_add(dib.len())
        .and_then(|value| u32::try_from(value).ok())
        .ok_or("剪贴板中的图片过大")?;
    let pixel_offset = u32::try_from(pixel_offset).map_err(|_| "剪贴板中的图片格式无效")?;
    if pixel_offset as usize > 14 + dib.len() {
        return Err("剪贴板中的图片格式无效".into());
    }
    let mut bmp = Vec::with_capacity(file_size as usize);
    bmp.extend_from_slice(b"BM");
    bmp.extend_from_slice(&file_size.to_le_bytes());
    bmp.extend_from_slice(&[0; 4]);
    bmp.extend_from_slice(&pixel_offset.to_le_bytes());
    bmp.extend_from_slice(dib);
    Ok(bmp)
}

#[tauri::command]
fn cancel_send(state: State<'_, Arc<AppState>>) -> Result<(), String> {
    if let Some(token) = state.sending.lock().map_err(|_| "发送状态不可用")?.as_ref() {
        token.cancel();
    }
    Ok(())
}

fn publish_progress(app: &tauri::AppHandle, state: &AppState, record: &TransferRecord) {
    let mut records = state.records.lock().unwrap_or_else(|e| e.into_inner());
    match records.iter_mut().find(|r| r.id == record.id) {
        Some(active) => *active = record.clone(),
        None => records.insert(0, record.clone()),
    }
    drop(records);
    if record.finished() {
        state.save_records();
        state.emit_records(app);
    } else {
        let _ = app.emit("send-progress", record);
    }
}

struct SendGuard<'a>(&'a AppState);

impl Drop for SendGuard<'_> {
    fn drop(&mut self) {
        self.0
            .sending
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take();
    }
}

async fn run_send_files(
    peer: Peer,
    paths: Option<Vec<String>>,
    state: Arc<AppState>,
    app: tauri::AppHandle,
) -> Result<Value, String> {
    use transfer::SendError;
    let cancel = CancellationToken::new();
    {
        let mut sending = state.sending.lock().map_err(|_| "发送状态不可用")?;
        if sending.is_some() {
            return Err("已有传输任务正在运行".into());
        }
        *sending = Some(cancel.clone());
    }
    let _guard = SendGuard(&state);
    let paths = match paths {
        Some(files) => files,
        None => {
            let directory = state.root.join("Clipboard");
            tauri::async_runtime::spawn_blocking(move || {
                read_clipboard_payload()?.materialize(&directory)
            })
            .await
            .map_err(|e| e.to_string())??
        }
    };
    let mut completed_paths = Vec::new();
    let count = paths.len();
    let mut timed_out = false;
    let mut rejected = false;
    for path in paths {
        if cancel.is_cancelled() {
            break;
        }
        let p = Path::new(&path);
        let name = p
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let size = match tokio::fs::metadata(p).await {
            Ok(metadata) => metadata.len(),
            Err(err) => {
                let record = TransferRecord {
                    id: Uuid::new_v4().to_string(),
                    peer_name: peer.name.clone(),
                    peer_id: peer.id.clone(),
                    direction: "sending".into(),
                    file_name: name,
                    file_count: 1,
                    total_bytes: 0,
                    transferred_bytes: 0,
                    status: "failed".into(),
                    started_at: now_iso(),
                    finished_at: Some(now_iso()),
                    error_message: Some(format!("无法读取文件，请重新选择。({err})")),
                    saved_path: None,
                    source_paths: vec![path.clone()],
                    bytes_per_second: 0.0,
                    local_file_deleted: false,
                    waiting_for_accept: false,
                };
                publish_progress(&app, &state, &record);
                continue;
            }
        };
        if size > MAX_FILE_BYTES {
            let record = TransferRecord {
                id: Uuid::new_v4().to_string(),
                peer_name: peer.name.clone(),
                peer_id: peer.id.clone(),
                direction: "sending".into(),
                file_name: name,
                file_count: 1,
                total_bytes: size,
                transferred_bytes: 0,
                status: "failed".into(),
                started_at: now_iso(),
                finished_at: Some(now_iso()),
                error_message: Some("文件超过单文件 8 GB 上限。".into()),
                saved_path: None,
                source_paths: vec![path.clone()],
                bytes_per_second: 0.0,
                local_file_deleted: false,
                waiting_for_accept: false,
            };
            publish_progress(&app, &state, &record);
            continue;
        }
        let mut record = TransferRecord {
            id: Uuid::new_v4().to_string(),
            peer_name: peer.name.clone(),
            peer_id: peer.id.clone(),
            direction: "sending".into(),
            file_name: name,
            file_count: 1,
            total_bytes: size,
            transferred_bytes: 0,
            status: "transferring".into(),
            started_at: now_iso(),
            finished_at: None,
            error_message: None,
            saved_path: None,
            source_paths: vec![path.clone()],
            bytes_per_second: 0.0,
            local_file_deleted: false,
            waiting_for_accept: false,
        };
        publish_progress(&app, &state, &record);
        let settings = state
            .settings
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        let start = std::time::Instant::now();
        let upload = transfer::Upload {
            peer: &peer,
            path: p,
            settings: &settings,
            size,
        };
        let result = upload
            .send(&cancel, |sent| {
                record.transferred_bytes = sent;
                record.bytes_per_second = sent as f64 / start.elapsed().as_secs_f64().max(0.001);
                record.waiting_for_accept = sent == size;
                publish_progress(&app, &state, &record);
            })
            .await;
        record.waiting_for_accept = false;
        record.finished_at = Some(now_iso());
        match result {
            Ok(()) => {
                completed_paths.push(path);
                record.status = "completed".into();
                notify(
                    &app,
                    "Osbridge",
                    &format!("{} 已发送到 {}", record.file_name, peer.name),
                );
            }
            Err(SendError::Cancelled) => {
                record.status = "cancelled".into();
                record.error_message = Some(SendError::Cancelled.message());
            }
            Err(error) => {
                timed_out = matches!(error, SendError::AcceptTimeout);
                rejected |= matches!(error, SendError::Rejected);
                record.status = "failed".into();
                record.error_message = Some(error.message());
                notify(
                    &app,
                    "发送失败",
                    &format!("{} · {}", record.file_name, error.message()),
                );
            }
        }
        publish_progress(&app, &state, &record);
        if timed_out || cancel.is_cancelled() {
            break;
        }
    }
    let ok = completed_paths.len() == count;
    // The initiating command owns completion. Progress events are optional.
    Ok(json!({
        "ok":ok, "completed_paths":completed_paths,
        "cancelled":!ok && cancel.is_cancelled(), "timed_out":timed_out, "rejected":rejected
    }))
}

#[tauri::command]
fn open_receive_folder(state: State<'_, Arc<AppState>>) -> Result<(), String> {
    let p = state
        .settings
        .lock()
        .map_err(|_| "设置不可用")?
        .download_directory
        .clone();
    open_path(&p, false)
}

#[tauri::command]
fn open_saved_file(record_id: String, state: State<'_, Arc<AppState>>) -> Result<(), String> {
    let path = state
        .records
        .lock()
        .map_err(|_| "记录不可用")?
        .iter()
        .find(|r| r.id == record_id)
        .and_then(|r| r.saved_path.clone())
        .ok_or("找不到文件路径")?;
    open_file(&path)
}

#[tauri::command]
fn open_received_folder_for_record(
    record_id: String,
    state: State<'_, Arc<AppState>>,
) -> Result<(), String> {
    let path = state
        .records
        .lock()
        .map_err(|_| "记录不可用")?
        .iter()
        .find(|record| record.id == record_id)
        .and_then(|record| record.saved_path.clone())
        .ok_or("找不到文件路径")?;
    reveal_received_path(&path)
}

#[tauri::command]
fn delete_record(
    record_id: String,
    state: State<'_, Arc<AppState>>,
    app: tauri::AppHandle,
) -> Result<(), String> {
    state
        .records
        .lock()
        .map_err(|_| "记录不可用")?
        .retain(|r| r.id != record_id || !r.finished());
    state.save_records();
    state.emit_records(&app);
    Ok(())
}

#[tauri::command]
fn clear_history(state: State<'_, Arc<AppState>>, app: tauri::AppHandle) -> Result<(), String> {
    state
        .records
        .lock()
        .map_err(|_| "记录不可用")?
        .retain(|r| !r.finished());
    state.save_records();
    state.emit_records(&app);
    Ok(())
}

#[tauri::command]
fn delete_local_file(
    record_id: String,
    state: State<'_, Arc<AppState>>,
    app: tauri::AppHandle,
) -> Result<String, String> {
    let mut records = state.records.lock().map_err(|_| "记录不可用")?;
    let r = records
        .iter_mut()
        .find(|r| r.id == record_id)
        .ok_or("找不到传输记录")?;
    let path = r.saved_path.clone().ok_or("找不到本地文件路径")?;
    let result = match fs::remove_file(path) {
        Ok(()) => "deleted",
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => "missing",
        Err(e) => return Err(e.to_string()),
    };
    r.local_file_deleted = true;
    drop(records);
    state.save_records();
    state.emit_records(&app);
    Ok(result.into())
}

#[tauri::command]
fn open_firewall_settings() -> Result<(), String> {
    std::process::Command::new("control.exe")
        .arg("/name")
        .arg("Microsoft.WindowsFirewall")
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn check_update() -> Result<update::UpdateResult, String> {
    update::check().await
}

#[tauri::command]
fn open_url(url: String) -> Result<(), String> {
    if url != RELEASES_URL {
        return Err("链接无效".into());
    }
    open_with_default_app(&url)
}

fn set_launch_at_login(enabled: bool, name: &str) -> Result<(), String> {
    #[cfg(windows)]
    {
        use winreg::enums::*;
        use winreg::RegKey;
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let (key, _) = hkcu
            .create_subkey("Software\\Microsoft\\Windows\\CurrentVersion\\Run")
            .map_err(|e| e.to_string())?;
        if enabled {
            let exe = std::env::current_exe().map_err(|e| e.to_string())?;
            key.set_value("Osbridge", &format!("\"{}\"", exe.display()))
                .map_err(|e| e.to_string())?;
        } else {
            let _ = key.delete_value("Osbridge");
        }
        let _ = name;
    }
    #[cfg(not(windows))]
    {
        let _ = (enabled, name);
    }
    Ok(())
}

fn open_path(path: &str, select_file: bool) -> Result<(), String> {
    #[cfg(windows)]
    {
        let mut c = std::process::Command::new("explorer.exe");
        if select_file {
            c.arg(format!("/select,{}", path));
        } else {
            c.arg(path);
        }
        c.spawn().map(|_| ()).map_err(|e| e.to_string())
    }
    #[cfg(not(windows))]
    {
        let _ = (path, select_file);
        Ok(())
    }
}

fn uri_component(value: &str) -> String {
    utf8_percent_encode(value, NON_ALPHANUMERIC).to_string()
}
fn decode_component(value: &str) -> String {
    percent_decode_str(value).decode_utf8_lossy().into_owned()
}

fn safe_filename(raw: &str) -> Option<String> {
    let decoded = decode_component(raw).replace('\\', "/");
    let name = decoded.rsplit('/').next()?.trim();
    if name.is_empty()
        || name == "."
        || name == ".."
        || name.contains(':')
        || name.contains('\0')
        || name
            .chars()
            .any(|c| c.is_control() || "<>\"|?*".contains(c))
    {
        None
    } else {
        Some(name.to_string())
    }
}

fn is_lan(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v) => v.is_loopback() || v.is_private() || v.is_link_local(),
        IpAddr::V6(v) => v.is_loopback() || v.is_unique_local() || v.is_unicast_link_local(),
    }
}

fn local_ipv4() -> Ipv4Addr {
    discovery::Networks::detect().primary()
}

fn hello_packet(settings: &Settings, host: Ipv4Addr) -> Vec<u8> {
    serde_json::to_vec(&json!({
        "type": "osbridge:hello",
        "id": settings.device_id,
        "name": settings.device_name,
        "host": host,
        "port": TRANSFER_PORT,
        "platform": "windows",
        "at": epoch_ms()
    }))
    .unwrap_or_default()
}

fn announce_lan(state: &AppState) -> discovery::Networks {
    let result = discovery::Networks::detect();
    let settings = state
        .settings
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    result.announce(&settings);
    result
}

fn broadcast_hello(app: &tauri::AppHandle, state: &AppState) {
    let networks = announce_lan(state);
    let _ = app.emit("local-address", networks.primary().to_string());
}

fn start_network(app: tauri::AppHandle, state: Arc<AppState>) {
    let udp_state = state.clone();
    let udp_app = app.clone();
    thread::spawn(move || {
        let socket = match UdpSocket::bind((Ipv4Addr::UNSPECIFIED, DISCOVERY_PORT)) {
            Ok(s) => s,
            Err(e) => {
                let msg = format!("发现服务未启动：{e}");
                *udp_state.network_error.lock().unwrap() = Some(msg.clone());
                let _ = udp_app.emit("network-status", json!({"error":msg}));
                return;
            }
        };
        let _ = socket.set_read_timeout(Some(Duration::from_millis(500)));
        let mut networks = announce_lan(&udp_state);
        let mut last_send = std::time::Instant::now();
        let mut buf = vec![0u8; 8192];
        loop {
            if last_send.elapsed() >= Duration::from_secs(3) {
                networks = announce_lan(&udp_state);
                last_send = std::time::Instant::now();
            }
            match socket.recv_from(&mut buf) {
                Ok((n, remote)) => {
                    if !networks.accepts(remote.ip()) {
                        continue;
                    }
                    let bytes = if buf[..n].starts_with(&[0xEF, 0xBB, 0xBF]) {
                        &buf[3..n]
                    } else {
                        &buf[..n]
                    };
                    let Ok(v) = serde_json::from_slice::<Value>(bytes) else {
                        continue;
                    };
                    let typ = v.get("type").and_then(Value::as_str).unwrap_or("");
                    if !["osbridge:hello", "hello", "osbridge-hello"]
                        .iter()
                        .any(|x| typ.eq_ignore_ascii_case(x))
                    {
                        continue;
                    }
                    let get = |a: &str, b: &str| v.get(a).or_else(|| v.get(b));
                    let id = get("id", "Id")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string();
                    if id.is_empty() {
                        continue;
                    }
                    let self_id = udp_state.settings.lock().unwrap().device_id.clone();
                    if id == self_id {
                        continue;
                    }
                    let port = discovery::transfer_port(get("port", "Port"));
                    let name = get("name", "Name")
                        .and_then(Value::as_str)
                        .filter(|x| !x.is_empty())
                        .unwrap_or("Osbridge Device")
                        .to_string();
                    let platform = get("platform", "Platform")
                        .and_then(Value::as_str)
                        .unwrap_or("unknown")
                        .to_string();
                    let peer = Peer {
                        id: id.clone(),
                        name,
                        host: remote.ip().to_string(),
                        port,
                        platform,
                        last_seen_ms: epoch_ms(),
                        is_online: true,
                    };
                    if let Ok(mut peers) = udp_state.peers.lock() {
                        peers.insert(id.clone(), peer);
                    }
                    if let Ok(mut settings) = udp_state.settings.lock() {
                        if !settings.known_peer_ids.contains(&id) {
                            settings.known_peer_ids.push(id);
                            drop(settings);
                            udp_state.save_settings();
                        }
                    }
                    let _ = udp_app.emit("peers-updated", udp_state.peer_list());
                }
                Err(e)
                    if e.kind() == std::io::ErrorKind::WouldBlock
                        || e.kind() == std::io::ErrorKind::TimedOut => {}
                Err(_) => {}
            }
            if let Ok(mut peers) = udp_state.peers.lock() {
                peers.retain(|_, p| epoch_ms().saturating_sub(p.last_seen_ms) < 24_000);
            }
        }
    });
    tauri::async_runtime::spawn(inbox::listen(app, state));
}

fn unique_target(path: &Path) -> PathBuf {
    let parent = path.parent().unwrap_or(Path::new("."));
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    let ext = path
        .extension()
        .map(|x| format!(".{}", x.to_string_lossy()))
        .unwrap_or_default();
    for i in 1.. {
        let p = parent.join(format!("{stem} ({i}){ext}"));
        if !p.exists() {
            return p;
        }
    }
    unreachable!()
}

fn notify(app: &tauri::AppHandle, title: &str, body: &str) {
    use tauri_plugin_notification::NotificationExt;
    let _ = app.notification().builder().title(title).body(body).show();
}

fn notify_received_file(
    app: &tauri::AppHandle,
    record_id: &str,
    path: &Path,
    sender: &str,
    file_name: &str,
) {
    use tauri_plugin_notification::NotificationExt;
    let title = format!("来自 {sender} 的文件已保存");
    let _ = app
        .notification()
        .builder()
        .title(title)
        .body(file_name)
        .extra("record_id", record_id)
        .extra("received_path", path.to_string_lossy().to_string())
        .show();
}

fn notify_chat_message(app: &tauri::AppHandle, message: &ChatMessage) {
    let _ = app
        .notification()
        .builder()
        .title(&message.sender_name)
        .body(&message.text)
        .extra("chat_message_id", &message.id)
        .show();
}

fn reveal_received_path(path: &str) -> Result<(), String> {
    let file = Path::new(path);
    if file.exists() {
        return open_path(path, true);
    }
    if let Some(parent) = file.parent().filter(|parent| parent.exists()) {
        return open_path(&parent.to_string_lossy(), false);
    }
    Err("接收文件及其所在文件夹都不存在".into())
}

fn open_file(path: &str) -> Result<(), String> {
    if !Path::new(path).is_file() {
        return reveal_received_path(path);
    }
    open_with_default_app(path)
}

fn open_with_default_app(path: &str) -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::ptr::{null, null_mut};
        use windows_sys::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};
        let wide: Vec<_> = path.encode_utf16().chain([0]).collect();
        // Pass the path as a single UTF-16 value, without any command interpreter.
        let result = unsafe {
            ShellExecuteW(
                null_mut(),
                windows_sys::w!("open"),
                wide.as_ptr(),
                null(),
                null(),
                SW_SHOWNORMAL,
            )
        };
        if result as isize <= 32 {
            return Err(format!("Windows 无法打开该项目（{}）", result as isize));
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        open_path(path, true)
    }
}

fn setup_tray(app: &tauri::App) -> tauri::Result<()> {
    use tauri::menu::{Menu, MenuItem};
    use tauri::tray::TrayIconBuilder;
    let show = MenuItem::with_id(app, "show", "打开 Osbridge", true, None::<&str>)?;
    let send = MenuItem::with_id(app, "send", "发送文件", true, None::<&str>)?;
    let folder = MenuItem::with_id(app, "folder", "打开接收文件夹", true, None::<&str>)?;
    let update = MenuItem::with_id(app, "update", "检查更新", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "退出 Osbridge", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show, &send, &folder, &update, &quit])?;
    let mut tray = TrayIconBuilder::with_id("osbridge-tray")
        .menu(&menu)
        .tooltip("Osbridge")
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show" => {
                if let Some(w) = app.get_webview_window("main") {
                    let _ = w.show();
                    let _ = w.set_focus();
                }
            }
            "send" => {
                if let Some(w) = app.get_webview_window("main") {
                    let _ = w.show();
                    let _ = w.set_focus();
                    let _ = w.emit("navigate", "send");
                }
            }
            "folder" => {
                if let Some(s) = app.try_state::<Arc<AppState>>() {
                    let p = s.settings.lock().unwrap().download_directory.clone();
                    let _ = open_path(&p, false);
                }
            }
            "update" => {
                if let Some(w) = app.get_webview_window("main") {
                    let _ = w.show();
                    let _ = w.set_focus();
                }
                let _ = app.emit("tray-check-update", ());
            }
            "quit" => app.exit(0),
            _ => {}
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    let _tray = tray.build(app)?;
    Ok(())
}

fn main() {
    let state = Arc::new(AppState::create());
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .manage(state.clone())
        .setup(move |app| {
            let handle = app.handle().clone();
            start_network(handle.clone(), state.clone());
            let _ = setup_tray(app);
            let action_app = app.handle().clone();
            let _ = app.notification().on_action(move |action| {
                if action.action_id() != "tap" {
                    return;
                }
                let extra = action
                    .notification()
                    .map(|notification| notification.extra());
                let path = extra
                    .and_then(|values| values.get("received_path"))
                    .and_then(Value::as_str)
                    .map(str::to_string);
                let chat_message = extra
                    .and_then(|values| values.get("chat_message_id"))
                    .and_then(Value::as_str)
                    .map(str::to_string);
                if let Some(path) = path {
                    if let Some(window) = action_app.get_webview_window("main") {
                        let _ = window.show();
                        let _ = window.set_focus();
                    }
                    let _ = reveal_received_path(&path);
                } else if chat_message.is_some() {
                    if let Some(window) = action_app.get_webview_window("main") {
                        let _ = window.show();
                        let _ = window.set_focus();
                        let _ = window.emit("navigate", "chat");
                    }
                }
            });
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                if let Some(s) = window.try_state::<Arc<AppState>>() {
                    if s.settings.lock().map(|x| x.keep_in_tray).unwrap_or(false) {
                        api.prevent_close();
                        let _ = window.hide();
                    }
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_state,
            file_info,
            is_directory,
            collect_files,
            set_device_name,
            set_download_directory,
            set_setting,
            rescan,
            resolve_receive,
            send_files,
            cancel_send,
            send_chat_message,
            mark_chat_read,
            get_clipboard_snapshot,
            send_clipboard,
            open_receive_folder,
            open_saved_file,
            open_received_folder_for_record,
            delete_record,
            clear_history,
            delete_local_file,
            open_firewall_settings,
            check_update,
            open_url
        ])
        .run(tauri::generate_context!())
        .expect("failed to run Osbridge");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explicitly_chosen_dotfile_is_added_but_not_collected_from_a_directory() {
        let root = tempfile::tempdir().unwrap();
        let file = root.path().join(".notes");
        fs::write(&file, "你好").unwrap();
        assert_eq!(
            collect_files(file.to_string_lossy().into_owned()).unwrap()[0]["size"],
            6
        );
        assert!(collect_files(root.path().to_string_lossy().into_owned())
            .unwrap()
            .is_empty());
    }

    #[test]
    fn rename_is_durable_and_advertised_with_the_same_device_id() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("settings.json");
        let settings = Settings {
            device_name: "Old name".into(),
            download_directory: root.path().join("incoming").to_string_lossy().into_owned(),
            ..Settings::default()
        };
        write_settings(&path, &settings).unwrap();
        let state = AppState::load(root.path().into());
        assert!(rename_device(&path, &state.settings, "  ").is_err());
        let saved = rename_device(&path, &state.settings, "  书房 PC 🖥  ").unwrap();
        assert_eq!(saved, "书房 PC 🖥");
        assert!(rename_device(root.path(), &state.settings, "not written").is_err());
        assert_eq!(state.settings.lock().unwrap().device_name, saved);
        let restored = AppState::load(root.path().into())
            .settings
            .into_inner()
            .unwrap();
        assert_eq!(restored.device_name, saved);
        assert_eq!(restored.download_directory, settings.download_directory);
        let packet: Value =
            serde_json::from_slice(&hello_packet(&restored, Ipv4Addr::LOCALHOST)).unwrap();
        assert_eq!(packet["id"], settings.device_id);
        assert_eq!(packet["name"], saved);
    }

    #[test]
    fn filename_is_decoded_and_reduced_to_a_basename() {
        assert_eq!(
            safe_filename("project%20notes.txt").as_deref(),
            Some("project notes.txt")
        );
        assert_eq!(
            safe_filename("..%2Fprivate%2Freport.pdf").as_deref(),
            Some("report.pdf")
        );
        assert!(safe_filename("%2E%2E").is_none());
        assert!(safe_filename("drive%3Afile.txt").is_none());
    }

    #[test]
    fn outbound_values_are_uri_component_encoded() {
        assert_eq!(uri_component("project notes.txt"), "project%20notes%2Etxt");
        assert_eq!(decode_component(&uri_component("文件.zip")), "文件.zip");
    }

    #[test]
    fn only_loopback_and_private_network_addresses_are_allowed() {
        assert!(is_lan("127.0.0.1".parse().unwrap()));
        assert!(is_lan("192.168.1.24".parse().unwrap()));
        assert!(is_lan("fd12::4".parse().unwrap()));
        assert!(!is_lan("8.8.8.8".parse().unwrap()));
    }

    #[test]
    fn chat_payload_uses_the_upstream_camel_case_protocol() {
        let packet: ChatPacket = serde_json::from_value(json!({
            "type":"osbridge:chat",
            "id":"message-1",
            "senderId":"device-1",
            "senderName":"MacBook",
            "text":"你好",
            "at":1_800_000_000_000i64
        }))
        .unwrap();
        assert_eq!(packet.kind, "osbridge:chat");
        assert_eq!(packet.sender_id, "device-1");
        assert_eq!(packet.sender_name, "MacBook");
        assert_eq!(packet.text.chars().count(), 2);
    }

    #[test]
    fn direct_chat_targets_only_the_selected_online_device() {
        let peer = |id: &str, is_online| Peer {
            id: id.into(),
            name: id.into(),
            host: "192.168.1.2".into(),
            port: TRANSFER_PORT,
            platform: "macos".into(),
            last_seen_ms: 0,
            is_online,
        };
        let peers = vec![
            peer("mac-a", true),
            peer("mac-b", true),
            peer("mac-c", false),
        ];
        assert_eq!(
            chat_recipients(peers.clone(), Some("mac-b"))
                .iter()
                .map(|peer| peer.id.as_str())
                .collect::<Vec<_>>(),
            ["mac-b"]
        );
        assert!(chat_recipients(peers, Some("mac-c")).is_empty());
    }

    #[test]
    fn clipboard_dib_is_wrapped_in_a_valid_bitmap_file_header() {
        let mut dib = vec![0u8; 44];
        dib[0..4].copy_from_slice(&40u32.to_le_bytes());
        dib[4..8].copy_from_slice(&1i32.to_le_bytes());
        dib[8..12].copy_from_slice(&1i32.to_le_bytes());
        dib[12..14].copy_from_slice(&1u16.to_le_bytes());
        dib[14..16].copy_from_slice(&24u16.to_le_bytes());
        let bmp = dib_to_bmp(&dib).unwrap();
        assert_eq!(&bmp[0..2], b"BM");
        assert_eq!(u32::from_le_bytes(bmp[2..6].try_into().unwrap()), 58);
        assert_eq!(u32::from_le_bytes(bmp[10..14].try_into().unwrap()), 54);
        assert_eq!(&bmp[14..], dib.as_slice());
    }

    #[test]
    fn clipboard_text_snapshot_preserves_size_and_compacts_preview() {
        let text = format!("{}", "x".repeat(90));
        let snapshot = ClipboardPayload::Text(text.clone()).snapshot();
        assert_eq!(snapshot.kind, "text");
        assert_eq!(snapshot.byte_count, text.len() as u64);
        assert_eq!(snapshot.preview.chars().count(), 81);
        assert!(snapshot.preview.ends_with('…'));
    }
}
