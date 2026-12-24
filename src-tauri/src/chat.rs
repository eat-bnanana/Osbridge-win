use super::{is_lan, uri_component, ChatMessage, Peer};
use reqwest::{redirect::Policy, Client, StatusCode};
use serde_json::Value;
use std::fs;
use std::net::{IpAddr, SocketAddr};
use std::path::Path;
use std::time::Duration;
use tokio::task::JoinSet;

const MAX_HISTORY: usize = 500;
const MAX_IN_FLIGHT: usize = 32;
const CHAT_TIMEOUT: Duration = Duration::from_secs(6);

pub fn load_history(path: &Path) -> Vec<ChatMessage> {
    let mut history: Vec<ChatMessage> = fs::read(path)
        .ok()
        .and_then(|data| serde_json::from_slice(&data).ok())
        .unwrap_or_default();
    let mut changed = history.len() > MAX_HISTORY;
    for item in &mut history {
        if item.is_local && item.status == "sending" {
            item.status = "failed".into();
            changed = true;
        }
    }
    if changed {
        save_history(path, &mut history);
    }
    history
}

pub fn save_history(path: &Path, history: &mut Vec<ChatMessage>) {
    history.drain(..history.len().saturating_sub(MAX_HISTORY));
    if let Ok(bytes) = serde_json::to_vec_pretty(history) {
        let _ = fs::write(path, bytes);
    }
}

#[derive(Debug, Default)]
pub struct Delivery {
    total: usize,
    delivered: usize,
    unsupported: usize,
}

impl Delivery {
    pub fn status(&self) -> &'static str {
        if self.delivered > 0 {
            "sent"
        } else {
            "failed"
        }
    }

    pub fn notice(&self) -> Option<&'static str> {
        if self.delivered == self.total {
            None
        } else if self.delivered > 0 {
            Some("partial")
        } else if self.unsupported == self.total {
            Some("unsupported")
        } else {
            Some("failed")
        }
    }
}

pub async fn deliver(peers: Vec<Peer>, message: &ChatMessage, packet: &Value) -> Delivery {
    let mut result = Delivery {
        total: peers.len(),
        ..Delivery::default()
    };
    let Ok(client) = Client::builder()
        .no_proxy()
        .redirect(Policy::none())
        .connect_timeout(Duration::from_secs(3))
        .timeout(CHAT_TIMEOUT)
        .build()
    else {
        return result;
    };
    let sender = uri_component(&message.sender_name);
    let mut requests = peers.into_iter().filter_map(|peer| {
        let ip = peer.host.parse::<IpAddr>().ok().filter(|ip| is_lan(*ip))?;
        let target = SocketAddr::new(ip, peer.port);
        Some(
            client
                .post(format!("http://{target}/api/chat"))
                .header("X-Sender", &sender)
                .header("X-Sender-Id", &message.sender_id)
                .json(packet),
        )
    });
    // Limit both the number of open sockets and time spent waiting for a group.
    // Dropping the JoinSet aborts any remaining requests at the deadline.
    let mut pending = JoinSet::new();
    let deadline = tokio::time::Instant::now() + CHAT_TIMEOUT;
    loop {
        while pending.len() < MAX_IN_FLIGHT {
            let Some(request) = requests.next() else {
                break;
            };
            pending.spawn(async move { request.send().await.map(|r| r.status()) });
        }
        let Ok(Some(reply)) = tokio::time::timeout_at(deadline, pending.join_next()).await else {
            break;
        };
        if let Ok(Ok(status)) = reply {
            if status.is_success() {
                result.delivered += 1;
            } else if status == StatusCode::NOT_FOUND {
                result.unsupported += 1;
            }
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    fn message() -> ChatMessage {
        ChatMessage {
            id: "chat-1".into(),
            sender_id: "test".into(),
            sender_name: "Test PC".into(),
            text: "你好".into(),
            sent_at: "2026-12-22T00:00:00Z".into(),
            is_local: true,
            status: "sending".into(),
            recipient_id: None,
            recipient_name: None,
        }
    }

    #[test]
    fn interrupted_local_chats_are_marked_failed_on_disk() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("chat.json");
        let mut history = vec![message(), message(), message()];
        history[1].status = "sent".into();
        history[2].is_local = false;
        save_history(&path, &mut history);
        let recovered = load_history(&path);
        let stored: Vec<ChatMessage> = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        for messages in [recovered, stored] {
            assert_eq!(messages[0].status, "failed");
            assert_eq!(messages[1].status, "sent");
            assert_eq!(messages[2].status, "sending");
        }
    }

    async fn local_receiver() -> (TcpListener, Peer) {
        let server = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let peer = Peer {
            id: "p1".into(),
            name: "Receiver".into(),
            host: "127.0.0.1".into(),
            port: server.local_addr().unwrap().port(),
            platform: "windows".into(),
            last_seen_ms: 0,
            is_online: true,
        };
        (server, peer)
    }

    #[test]
    fn silent_receivers_share_a_single_deadline() {
        tauri::async_runtime::block_on(async {
            let (_server, peer) = local_receiver().await;
            let payload = json!({"text":"你好"});
            let result = tokio::time::timeout(
                CHAT_TIMEOUT + Duration::from_secs(2),
                deliver(vec![peer; MAX_IN_FLIGHT + 1], &message(), &payload),
            )
            .await
            .expect("extra receivers must not extend the send deadline");
            assert_eq!(result.status(), "failed");
            assert_eq!(result.notice(), Some("failed"));
        });
    }

    #[test]
    fn online_peers_receive_concurrently_and_any_2xx_counts() {
        tauri::async_runtime::block_on(async {
            let (server, peer) = local_receiver().await;
            let sender = tokio::spawn(async move {
                deliver(
                    vec![peer.clone(), peer],
                    &message(),
                    &json!({"text":"你好"}),
                )
                .await
            });
            // Neither device replies until both have received a complete request.
            tokio::time::timeout(Duration::from_secs(3), async {
                let mut sockets = Vec::new();
                for _ in 0..2 {
                    let (mut socket, _) = server.accept().await.unwrap();
                    let mut request = Vec::new();
                    while !request.ends_with("你好\"}".as_bytes()) {
                        assert_ne!(socket.read_buf(&mut request).await.unwrap(), 0);
                    }
                    let request = String::from_utf8(request).unwrap().to_lowercase();
                    assert!(request.starts_with("post /api/chat "));
                    assert!(request.contains("x-sender: test%20pc"));
                    assert!(request.contains("x-sender-id: test"));
                    sockets.push(socket);
                }
                for (socket, status) in sockets.iter_mut().zip(["204 No Content", "404 Not Found"])
                {
                    socket
                        .write_all(
                            format!("HTTP/1.1 {status}\r\nContent-Length: 0\r\n\r\n").as_bytes(),
                        )
                        .await
                        .unwrap();
                }
                let result = sender.await.unwrap();
                assert_eq!(result.status(), "sent");
                assert_eq!(result.notice(), Some("partial"));
                assert_eq!((result.delivered, result.unsupported), (1, 1));
            })
            .await
            .expect("both peers should receive before one peer times out");
        });
    }
}
