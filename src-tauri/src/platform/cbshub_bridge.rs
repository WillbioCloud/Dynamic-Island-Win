use crate::platform::notifications_winrt::{IslandNotification, NotificationState};
use serde::{Deserialize, Serialize};
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter};

pub const CBSHUB_BRIDGE_ADDR: &str = "127.0.0.1:47821";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CbsHubParticipant {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub avatar: Option<String>,
    #[serde(default)]
    pub speaking: bool,
    #[serde(default)]
    pub muted: bool,
    #[serde(default)]
    pub deafened: bool,
    #[serde(default)]
    pub screen_sharing: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CbsHubRingingCall {
    pub id: String,
    pub peer_name: String,
    #[serde(default)]
    pub avatar_color: Option<String>,
    #[serde(default)]
    pub with_video: bool,
    #[serde(default)]
    pub channel_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CbsHubMessagePreview {
    pub sender: String,
    pub text: String,
    #[serde(default)]
    pub channel: Option<String>,
    #[serde(default)]
    pub timestamp: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CbsHubState {
    #[serde(default)]
    pub connected: bool,
    #[serde(default)]
    pub in_call: bool,
    #[serde(default)]
    pub room_name: String,
    #[serde(default)]
    pub muted: bool,
    #[serde(default)]
    pub deafened: bool,
    #[serde(default)]
    pub screen_sharing: bool,
    #[serde(default)]
    pub participants: Vec<CbsHubParticipant>,
    #[serde(default)]
    pub last_message: Option<CbsHubMessagePreview>,
    #[serde(default)]
    pub incoming_call: Option<CbsHubRingingCall>,
    #[serde(default)]
    pub outgoing_call: Option<CbsHubRingingCall>,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum IncomingPacket {
    State {
        #[serde(default)]
        in_call: bool,
        #[serde(default)]
        room_name: String,
        #[serde(default)]
        muted: bool,
        #[serde(default)]
        deafened: bool,
        #[serde(default)]
        screen_sharing: bool,
        #[serde(default)]
        participants: Vec<CbsHubParticipant>,
        #[serde(default)]
        incoming_call: Option<CbsHubRingingCall>,
        #[serde(default)]
        outgoing_call: Option<CbsHubRingingCall>,
    },
    Message {
        sender: String,
        text: String,
        #[serde(default)]
        channel: Option<String>,
        #[serde(default)]
        timestamp: u64,
    },
    Ping,
}

#[derive(Debug, Serialize)]
struct OutgoingCommand<'a> {
    #[serde(rename = "type")]
    kind: &'static str,
    action: &'a str,
}

pub struct CbsHubBridgeState {
    state: Mutex<CbsHubState>,
    writer: Mutex<Option<TcpStream>>,
    active_conn_id: AtomicU64,
    msg_seq: AtomicU64,
}

impl CbsHubBridgeState {
    pub fn new() -> Self {
        Self {
            state: Mutex::new(CbsHubState::default()),
            writer: Mutex::new(None),
            active_conn_id: AtomicU64::new(0),
            msg_seq: AtomicU64::new(1),
        }
    }

    pub fn snapshot(&self) -> CbsHubState {
        self.state.lock().unwrap().clone()
    }

    pub fn is_connected(&self) -> bool {
        self.state.lock().unwrap().connected
    }

    pub fn send_command(&self, action: &str) -> Result<(), String> {
        match action {
            "toggle_mute"
            | "toggle_deafen"
            | "leave_call"
            | "focus_window"
            | "toggle_screen_share"
            | "accept_call"
            | "reject_call"
            | "cancel_call" => {}
            _ => return Err(format!("Ação cbsHUB inválida: {action}")),
        }

        let payload = serde_json::to_string(&OutgoingCommand {
            kind: "command",
            action,
        })
        .map_err(|e| e.to_string())?;

        let mut guard = self.writer.lock().unwrap();
        if let Some(ref mut stream) = *guard {
            stream
                .write_all(format!("{payload}\n").as_bytes())
                .and_then(|_| stream.flush())
                .map_err(|e| format!("Falha ao enviar comando ao cbsHUB: {e}"))?;
            Ok(())
        } else {
            Err("cbsHUB não está conectado".into())
        }
    }

    fn send_pong(&self) {
        let mut guard = self.writer.lock().unwrap();
        if let Some(ref mut stream) = *guard {
            let _ = stream.write_all(b"{\"type\":\"pong\"}\n");
            let _ = stream.flush();
        }
    }
}

/// Servidor TCP local leve em `127.0.0.1:47821` (NDJSON, zero polling, 0.0% CPU em idle).
/// Recebe eventos de estado/chamadas/chat do app Electron `cbsHUB` e devolve comandos bidirecionais.
pub fn spawn_cbshub_bridge(
    app: AppHandle,
    bridge: Arc<CbsHubBridgeState>,
    notifications: Arc<NotificationState>,
) {
    std::thread::Builder::new()
        .name("cbshub-local-bridge".into())
        .spawn(move || {
            let listener = match TcpListener::bind(CBSHUB_BRIDGE_ADDR) {
                Ok(l) => l,
                Err(e) => {
                    eprintln!("[cbsHUB Bridge] Falha ao abrir {CBSHUB_BRIDGE_ADDR}: {e}");
                    return;
                }
            };

            #[cfg(debug_assertions)]
            eprintln!("[cbsHUB Bridge] Escutando em {CBSHUB_BRIDGE_ADDR}");

            for stream in listener.incoming().flatten() {
                let conn_id = bridge.active_conn_id.fetch_add(1, Ordering::SeqCst) + 1;
                let app_conn = app.clone();
                let bridge_conn = bridge.clone();
                let notif_conn = notifications.clone();

                let _ = std::thread::Builder::new()
                    .name(format!("cbshub-client-{conn_id}"))
                    .spawn(move || {
                        handle_client(stream, conn_id, app_conn, bridge_conn, notif_conn)
                    });
            }
        })
        .expect("Falha ao iniciar ponte local do cbsHUB");
}

fn handle_client(
    stream: TcpStream,
    conn_id: u64,
    app: AppHandle,
    bridge: Arc<CbsHubBridgeState>,
    notifications: Arc<NotificationState>,
) {
    let _ = stream.set_nodelay(true);

    if let Ok(write_half) = stream.try_clone() {
        *bridge.writer.lock().unwrap() = Some(write_half);
    }

    {
        let mut st = bridge.state.lock().unwrap();
        st.connected = true;
        let _ = app.emit("cbshub-updated", st.clone());
    }

    let mut reader = BufReader::new(stream);
    let mut line = String::new();

    loop {
        line.clear();
        match reader.read_line(&mut line) {
            Ok(0) | Err(_) => break,
            Ok(_) => {
                let trimmed = line.trim();
                if trimmed.is_empty() {
                    continue;
                }

                match serde_json::from_str::<IncomingPacket>(trimmed) {
                    Ok(IncomingPacket::State {
                        in_call,
                        room_name,
                        muted,
                        deafened,
                        screen_sharing,
                        participants,
                        incoming_call,
                        outgoing_call,
                    }) => {
                        let snapshot = {
                            let mut st = bridge.state.lock().unwrap();
                            st.connected = true;
                            st.in_call = in_call;
                            st.room_name = room_name;
                            st.muted = muted;
                            st.deafened = deafened;
                            st.screen_sharing = screen_sharing;
                            st.participants = participants;
                            st.incoming_call = incoming_call;
                            st.outgoing_call = outgoing_call;
                            st.clone()
                        };
                        let _ = app.emit("cbshub-updated", snapshot);
                    }
                    Ok(IncomingPacket::Message {
                        sender,
                        text,
                        channel,
                        timestamp,
                    }) => {
                        let now_ts = if timestamp > 0 {
                            timestamp
                        } else {
                            SystemTime::now()
                                .duration_since(UNIX_EPOCH)
                                .map(|d| d.as_secs())
                                .unwrap_or(0)
                        };

                        let preview = CbsHubMessagePreview {
                            sender: sender.clone(),
                            text: text.clone(),
                            channel: channel.clone(),
                            timestamp: now_ts,
                        };
                        let snapshot = {
                            let mut st = bridge.state.lock().unwrap();
                            st.connected = true;
                            st.last_message = Some(preview.clone());
                            st.clone()
                        };
                        let _ = app.emit("cbshub-message", preview);
                        let _ = app.emit("cbshub-updated", snapshot);

                        let seq = bridge.msg_seq.fetch_add(1, Ordering::Relaxed);
                        let app_label = match channel.as_deref() {
                            Some(ch) if !ch.is_empty() && ch != "cbsHUB" => {
                                format!("cbsHUB • {ch}")
                            }
                            _ => "cbsHUB".to_string(),
                        };
                        let notif = IslandNotification {
                            id: format!("cbshub-msg-{now_ts}-{seq}"),
                            winrt_id: None,
                            source: "cbshub".to_string(),
                            kind: "notification".to_string(),
                            app_name: app_label,
                            aumid: "com.will.cbshub".to_string(),
                            title: sender,
                            body: text,
                            icon_base64: None,
                            timestamp: now_ts,
                            can_accept_decline: false,
                            accept_label: None,
                            decline_label: None,
                        };
                        notifications.push_and_emit(&app, notif);
                    }
                    Ok(IncomingPacket::Ping) => {
                        bridge.send_pong();
                    }
                    Err(_) => {}
                }
            }
        }
    }

    // Só limpa o estado se esta ainda for a conexão ativa mais recente
    if bridge.active_conn_id.load(Ordering::SeqCst) == conn_id {
        *bridge.writer.lock().unwrap() = None;
        let snapshot = {
            let mut st = bridge.state.lock().unwrap();
            *st = CbsHubState::default();
            st.clone()
        };
        let _ = app.emit("cbshub-updated", snapshot);
    }
}
