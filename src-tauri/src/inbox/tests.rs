use super::*;
use crate::{
    transfer::{SendError, Upload},
    write_settings, Peer, Settings,
};
use std::fs;
use tokio::io::AsyncReadExt;
use tokio_util::sync::CancellationToken;

fn isolated(dir: &std::path::Path) -> AppState {
    let settings = Settings {
        device_name: "Desk".into(),
        download_directory: dir.join("received").to_string_lossy().into_owned(),
        ..Settings::default()
    };
    write_settings(&dir.join("settings.json"), &settings).unwrap();
    AppState::load(dir.into())
}

fn peer(listener: &TcpListener) -> Peer {
    Peer {
        id: "receiver".into(),
        name: "Test receiver".into(),
        host: "127.0.0.1".into(),
        port: listener.local_addr().unwrap().port(),
        platform: "windows".into(),
        last_seen_ms: epoch_ms(),
        is_online: true,
    }
}

#[derive(Clone, Copy)]
enum Mode {
    Accept,
    Overwrite,
    Refuse,
    Expire,
    Cancel,
}

async fn run_case(mode: Mode, data: &[u8]) {
    let dir = tempfile::tempdir().unwrap();
    let state = Arc::new(isolated(dir.path()));
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let receiver = peer(&listener);
    let name = "本地测试 01.txt";
    let src = dir.path().join(name);
    let target = dir.path().join("received").join(name);
    fs::write(&src, data).unwrap();
    if matches!(mode, Mode::Overwrite) {
        fs::write(&target, "old").unwrap();
    }
    let cancel = CancellationToken::new();
    let server_cancel = cancel.clone();
    let server_state = state.clone();
    let server = tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        let deadline = if matches!(mode, Mode::Expire) {
            Duration::from_millis(120)
        } else {
            ACCEPT_TIMEOUT
        };
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        serve(stream, &server_state, deadline, |event| match event {
            Notice::Prompt(payload) => {
                assert_eq!(payload["file_name"], name);
                assert_eq!(payload["sender_name"], "客厅 Mac");
                assert_eq!(payload["has_conflict"], matches!(mode, Mode::Overwrite));
                assert!(payload["expires_at_ms"].as_u64().unwrap() >= epoch_ms());
                let id = payload["id"].as_str().unwrap();
                match mode {
                    Mode::Cancel => server_cancel.cancel(),
                    Mode::Expire => {}
                    _ => server_state
                        .pending
                        .lock()
                        .unwrap()
                        .remove(id)
                        .unwrap()
                        .send((
                            !matches!(mode, Mode::Refuse),
                            matches!(mode, Mode::Overwrite),
                        ))
                        .unwrap(),
                }
            }
            Notice::Aborted(_, reason) => tx.send(reason).unwrap(),
            Notice::Received(_) => tx.send("saved").unwrap(),
            Notice::Chat(_) => panic!("unexpected chat"),
        })
        .await;
        rx.try_recv().ok()
    });
    let settings = Settings {
        device_name: "客厅 Mac".into(),
        ..Settings::default()
    };
    let upload = Upload {
        peer: &receiver,
        path: &src,
        settings: &settings,
        size: data.len() as u64,
    };
    let mut progress = None;
    let result = upload.send(&cancel, |n| progress = Some(n)).await;
    assert_eq!(progress, Some(data.len() as u64));
    let notice = server.await.unwrap();
    assert!(state.pending.lock().unwrap().is_empty());
    match mode {
        Mode::Accept | Mode::Overwrite => {
            result.unwrap();
            assert_eq!(notice, Some("saved"));
            assert_eq!(fs::read(&target).unwrap(), data);
            assert_eq!(state.records.lock().unwrap()[0].file_name, name);
            return;
        }
        Mode::Cancel => {
            assert!(matches!(result, Err(SendError::Cancelled)), "{result:?}");
            assert_eq!(notice, Some("cancelled"));
        }
        Mode::Expire => {
            assert!(
                matches!(result, Err(SendError::AcceptTimeout)),
                "{result:?}"
            );
            assert_eq!(notice, Some("timeout"));
        }
        Mode::Refuse => {
            assert!(matches!(result, Err(SendError::Rejected)), "{result:?}");
            assert_eq!(notice, None);
        }
    }
    assert!(state.records.lock().unwrap().is_empty());
    assert_eq!(
        fs::read_dir(target.parent().unwrap()).unwrap().count(),
        0,
        "unwanted saved or temporary file"
    );
}

fn check(mode: Mode, data: &[u8]) {
    tauri::async_runtime::block_on(async {
        timeout(Duration::from_secs(5), run_case(mode, data))
            .await
            .expect("loopback transfer stalled")
    })
}

#[test]
fn loopback_sends_multiple_chunks_and_empty_file() {
    check(Mode::Accept, &vec![0x5a; 512 * 1024 + 1]);
    check(Mode::Accept, &[]);
    check(Mode::Overwrite, b"new");
}

#[test]
fn declining_and_expiry_remove_pending_decisions_and_temp_files() {
    check(Mode::Refuse, b"decline");
    check(Mode::Expire, b"timeout");
}

#[test]
fn cancellation_while_waiting_dismisses_the_remote_prompt() {
    check(Mode::Cancel, b"cancel");
    check(Mode::Cancel, &[]);
}

#[test]
fn cancelled_or_interrupted_body_never_reaches_confirmation() {
    tauri::async_runtime::block_on(async {
        let dir = tempfile::tempdir().unwrap();
        let state = isolated(dir.path());
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let mut client = TcpStream::connect(listener.local_addr().unwrap())
            .await
            .unwrap();
        let (server, _) = listener.accept().await.unwrap();
        client.write_all(b"POST /api/inbox HTTP/1.1\r\nHost: localhost\r\nContent-Length: 99\r\nX-File-Name: demo.txt\r\nX-Sender: Mac\r\nX-Sender-Id: mac\r\nConnection: close\r\n\r\nshort").await.unwrap();
        drop(client);
        timeout(
            Duration::from_secs(3),
            serve(server, &state, ACCEPT_TIMEOUT, |_| {
                panic!("unexpected event")
            }),
        )
        .await
        .unwrap();
        assert_eq!(
            fs::read_dir(dir.path().join("received")).unwrap().count(),
            0
        );
        assert!(state.pending.lock().unwrap().is_empty());
    });
}

#[test]
fn mac_chat_format_works_and_duplicate_id_is_ignored() {
    tauri::async_runtime::block_on(async {
        let dir = tempfile::tempdir().unwrap();
        let state = Arc::new(isolated(dir.path()));
        let packet=json!({"type":"osbridge:chat","id":"example","senderId":"mac","senderName":"Office","text":"你好","at":1800000000000u64}).to_string();
        for _ in 0..2 {
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let mut client = TcpStream::connect(listener.local_addr().unwrap())
                .await
                .unwrap();
            let (server, _) = listener.accept().await.unwrap();
            let request=format!("POST /api/chat HTTP/1.1\r\nHost: localhost\r\nContent-Length: {}\r\nX-Sender: Office\r\nX-Sender-Id: mac\r\nConnection: close\r\n\r\n{packet}",packet.len());
            client.write_all(request.as_bytes()).await.unwrap();
            timeout(
                Duration::from_secs(2),
                serve(server, &state, ACCEPT_TIMEOUT, |event| {
                    assert!(matches!(event, Notice::Chat(_)))
                }),
            )
            .await
            .unwrap();
            let mut response = String::new();
            client.read_to_string(&mut response).await.unwrap();
            assert!(response.starts_with("HTTP/1.1 200"));
        }
        assert_eq!(state.chat_messages.lock().unwrap().len(), 1);
        assert_eq!(*state.unread_chat_count.lock().unwrap(), 1);
    });
}

#[test]
fn direct_chat_is_stored_only_for_its_recipient_and_has_separate_unread_count() {
    let dir = tempfile::tempdir().unwrap();
    let state = isolated(dir.path());
    let device_id = state.settings.lock().unwrap().device_id.clone();
    let packet = |id: &str, recipient: &str| {
        serde_json::to_vec(&json!({
            "type":"osbridge:chat", "id":id, "senderId":"mac",
            "senderName":"Office Mac", "text":"私聊 👋", "at":1800000000000u64,
            "recipientId":recipient
        }))
        .unwrap()
    };
    let noticed = std::cell::Cell::new(0);
    let accepted = chat(
        &packet("direct-1", &device_id),
        "mac",
        "Office Mac",
        &state,
        &|notice| {
            assert!(matches!(notice, Notice::Chat(_)));
            noticed.set(noticed.get() + 1);
        },
    )
    .unwrap();
    assert_eq!(accepted.0, 200);
    let ignored = chat(
        &packet("direct-2", "another-device"),
        "mac",
        "Office Mac",
        &state,
        &|_| panic!("messages for another device must not be displayed"),
    )
    .unwrap();
    assert_eq!(ignored.0, 200);
    assert_eq!(noticed.get(), 1);
    assert_eq!(state.chat_messages.lock().unwrap().len(), 1);
    assert_eq!(state.unread_chat_by_conversation.lock().unwrap()["mac"], 1);
    assert_eq!(*state.unread_chat_count.lock().unwrap(), 1);
}

#[test]
fn clipboard_text_and_chat_reach_the_same_peer_over_http() {
    tauri::async_runtime::block_on(async {
        let dir = tempfile::tempdir().unwrap();
        let state = Arc::new(isolated(dir.path()));
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let receiver = peer(&listener);
        let settings = Settings {
            device_name: "书房 PC".into(),
            ..Settings::default()
        };
        let mut sender = receiver.clone();
        sender.id = settings.device_id.clone();
        state.settings.lock().unwrap().auto_receive = true;
        state
            .peers
            .lock()
            .unwrap()
            .insert(sender.id.clone(), sender);
        let server_state = state.clone();
        let server = tokio::spawn(async move {
            for _ in 0..2 {
                let (stream, _) = listener.accept().await.unwrap();
                serve(stream, &server_state, ACCEPT_TIMEOUT, |event| {
                    assert!(matches!(event, Notice::Received(_) | Notice::Chat(_)))
                })
                .await;
            }
        });
        let text = "文件与聊天 👋 + 100%";
        let paths = crate::ClipboardPayload::Text(text.into())
            .materialize(&dir.path().join("Clipboard"))
            .unwrap();
        let path = std::path::Path::new(&paths[0]);
        let upload = Upload {
            peer: &receiver,
            path,
            settings: &settings,
            size: text.len() as u64,
        };
        timeout(
            Duration::from_secs(5),
            upload.send(&CancellationToken::new(), |_| {}),
        )
        .await
        .unwrap()
        .unwrap();
        let saved = dir.path().join("received").join(path.file_name().unwrap());
        assert_eq!(fs::read(saved).unwrap(), text.as_bytes());
        let message = ChatMessage {
            id: "chat-id".into(),
            sender_id: settings.device_id,
            sender_name: settings.device_name,
            text: text.into(),
            sent_at: now_iso(),
            is_local: true,
            status: "sending".into(),
            recipient_id: None,
            recipient_name: None,
        };
        let packet = json!({
            "type":"osbridge:chat","id":message.id,"senderId":message.sender_id,
            "senderName":message.sender_name,"text":message.text,"at":epoch_ms()
        });
        let delivery = crate::chat::deliver(vec![receiver], &message, &packet).await;
        assert_eq!(delivery.status(), "sent");
        server.await.unwrap();
        let messages = state.chat_messages.lock().unwrap();
        assert_eq!(messages.len(), 1);
        assert_eq!(messages[0].text, text);
        assert_eq!(messages[0].sender_name, "书房 PC");
    });
}
