use super::*;
use tokio::net::TcpListener;

fn run(check: impl std::future::Future<Output = ()>) {
    tauri::async_runtime::block_on(async {
        timeout(Duration::from_secs(5), check)
            .await
            .expect("transfer did not end")
    })
}

async fn loopback() -> (Peer, TcpListener) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    (
        Peer {
            id: "mac".into(),
            name: "Test Mac".into(),
            host: "127.0.0.1".into(),
            port: listener.local_addr().unwrap().port(),
            platform: "darwin".into(),
            last_seen_ms: 0,
            is_online: true,
        },
        listener,
    )
}

#[test]
fn silent_receiver_causes_a_bounded_confirmation_timeout() {
    run(async {
        let (peer, listener) = loopback().await;
        let file = tempfile::NamedTempFile::new().unwrap();
        let settings = Settings::default();
        let upload = Upload {
            peer: &peer,
            path: file.path(),
            settings: &settings,
            size: 0,
        };
        let mut waiting = false;
        let result = upload
            .upload(
                |sent| {
                    assert_eq!(sent, 0);
                    waiting = true
                },
                Duration::from_millis(100),
            )
            .await;
        assert!(waiting);
        assert!(
            matches!(result, Err(SendError::AcceptTimeout)),
            "{result:?}"
        );
        drop(listener);
    });
}

#[test]
fn cancellation_interrupts_a_stalled_upload_without_waiting_for_io_timeout() {
    run(async {
        let (peer, listener) = loopback().await;
        let file = tempfile::NamedTempFile::new().unwrap();
        let size = 128 * 1024 * 1024;
        file.as_file().set_len(size).unwrap();
        let settings = Settings::default();
        let upload = Upload {
            peer: &peer,
            path: file.path(),
            settings: &settings,
            size,
        };
        let token = CancellationToken::new();
        let abort = token.clone();
        let receiver = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut start = [0; 4096];
            socket.read_exact(&mut start).await.unwrap();
            abort.cancel();
            socket
        });
        let result = upload.send(&token, |_| {}).await;
        assert!(matches!(result, Err(SendError::Cancelled)), "{result:?}");
        drop(receiver.await.unwrap());
    })
}

#[test]
fn valid_ack_does_not_require_the_receiver_to_close() {
    run(async {
        let (peer, listener) = loopback().await;
        let client = TcpStream::connect((peer.host.as_str(), peer.port))
            .await
            .unwrap();
        let (mut stream, _) = listener.accept().await.unwrap();
        stream
            .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n{}")
            .await
            .unwrap();
        response(client).await.unwrap();
        drop(stream)
    });
}
