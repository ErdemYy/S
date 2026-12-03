//! Accept-only event bridge server (see `pipe` for the transport rules). Runs on the shell's async runtime.
//! Every connection: verify the client image → read one bounded frame within 2 s → validate → ingest → 1-byte
//! answer → close. At most 8 connections are handled at once; extra connections are closed and counted.
use crate::engine::Engine;
use crate::model::AiBridgeState;
use crate::wire::{Frame, MAX_FRAME};
use std::path::PathBuf;
use std::sync::Arc;

#[cfg(windows)]
pub async fn serve(engine: Arc<Engine>, name: String, sid: String, client_exe: PathBuf) {
    use crate::pipe::{same_path, win};
    use std::os::windows::io::AsRawHandle;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::windows::named_pipe::{NamedPipeServer, PipeMode, ServerOptions};
    use tokio::sync::Semaphore;
    use tokio::time::{Duration, timeout};

    let Some(acl) = win::UserOnly::new(&sid) else {
        engine.set_bridge(AiBridgeState::Unavailable, Some("ai.reason.bridgeAcl"));
        return;
    };
    let create = |first: bool| -> std::io::Result<NamedPipeServer> {
        let mut o = ServerOptions::new();
        o.first_pipe_instance(first)
            .reject_remote_clients(true)
            .pipe_mode(PipeMode::Byte)
            .max_instances(16)
            .in_buffer_size(4096)
            .out_buffer_size(64);
        let attrs = acl.as_ptr();
        // SAFETY: `attrs` points to a valid SECURITY_ATTRIBUTES owned by `acl`, alive for this whole function.
        unsafe { o.create_with_security_attributes_raw(&name, attrs) }
    };
    let mut server = match create(true) {
        Ok(s) => s,
        Err(_) => {
            // another process holds the name (or it is S itself in a second instance): stay off
            engine.set_bridge(AiBridgeState::Unavailable, Some("ai.reason.bridgeTaken"));
            return;
        }
    };
    engine.set_bridge(AiBridgeState::Listening, None);
    let slots = Arc::new(Semaphore::new(8));
    loop {
        if server.connect().await.is_err() {
            match create(false) {
                Ok(s) => server = s,
                Err(_) => {
                    engine.set_bridge(AiBridgeState::Unavailable, Some("ai.reason.bridgeFailed"));
                    return;
                }
            }
            continue;
        }
        let connected_at = win::now_ticks();
        let mut client = server;
        server = match create(false) {
            Ok(s) => s,
            Err(_) => {
                engine.set_bridge(AiBridgeState::Unavailable, Some("ai.reason.bridgeFailed"));
                return;
            }
        };
        let Ok(permit) = slots.clone().try_acquire_owned() else {
            engine.count_dropped();
            drop(client);
            continue;
        };
        let e = engine.clone();
        let expected = client_exe.clone();
        tokio::spawn(async move {
            let _permit = permit;
            let h = windows::Win32::Foundation::HANDLE(client.as_raw_handle());
            let verified = win::client_pid(h)
                .and_then(|pid| win::peer_image(pid, connected_at))
                .is_some_and(|img| same_path(&img, &expected));
            if !verified {
                e.count_rejected();
                return;
            }
            let read = async {
                let mut len = [0u8; 2];
                client.read_exact(&mut len).await.ok()?;
                let n = u16::from_le_bytes(len) as usize;
                if n == 0 || n > MAX_FRAME {
                    return None;
                }
                let mut buf = vec![0u8; n];
                client.read_exact(&mut buf).await.ok()?;
                Some(buf)
            };
            let ok = match timeout(Duration::from_secs(2), read).await {
                Ok(Some(buf)) => match Frame::parse(&buf) {
                    Ok(f) => e.ingest(&f, s_persistence::now_ms()).is_ok(),
                    Err(_) => {
                        e.count_rejected();
                        false
                    }
                },
                _ => {
                    e.count_rejected();
                    false
                }
            };
            let _ = timeout(
                Duration::from_millis(500),
                client.write_all(&[u8::from(!ok)]),
            )
            .await;
            let _ = client.disconnect();
        });
    }
}

#[cfg(not(windows))]
pub async fn serve(engine: Arc<Engine>, _name: String, _sid: String, _client_exe: PathBuf) {
    engine.set_bridge(AiBridgeState::Unavailable, Some("ai.reason.bridgeFailed"));
}
