use base64::Engine;
use serde::Serialize;
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter};
use windows::Foundation::TypedEventHandler;
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession, GlobalSystemMediaTransportControlsSessionManager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus,
};
use windows::Storage::Streams::{Buffer, DataReader, InputStreamOptions};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};

const TICKS_PER_SECOND: f64 = 10_000_000.0;

#[derive(Debug, Clone, Serialize)]
pub struct MediaInfo {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub is_playing: bool,
    pub app_id: String,
    pub thumbnail_base64: Option<String>,
    pub position_secs: f64,
    pub duration_secs: f64,
}

fn ensure_mta() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
}

fn find_active_session(
    manager: &GlobalSystemMediaTransportControlsSessionManager,
) -> Option<GlobalSystemMediaTransportControlsSession> {
    if let Ok(sess) = manager.GetCurrentSession() {
        return Some(sess);
    }
    if let Ok(sessions) = manager.GetSessions() {
        let count = sessions.Size().unwrap_or(0);
        for i in 0..count {
            if let Ok(s) = sessions.GetAt(i) {
                return Some(s);
            }
        }
    }
    None
}

pub fn fetch_current_media() -> Option<MediaInfo> {
    ensure_mta();
    let manager = match GlobalSystemMediaTransportControlsSessionManager::RequestAsync()
        .and_then(|op| op.get())
    {
        Ok(m) => m,
        Err(e) => {
            #[cfg(debug_assertions)]
            eprintln!("[GSMTC] Falha ao obter SessionManager: {e}");
            return None;
        }
    };

    let session = find_active_session(&manager)?;
    let info = extract_session_info(&session);
    #[cfg(debug_assertions)]
    if let Some(ref m) = info {
        eprintln!(
            "[GSMTC] Mídia atual: '{}' - '{}' (playing={}, {:.0}s/{:.0}s)",
            m.title, m.artist, m.is_playing, m.position_secs, m.duration_secs
        );
    }
    info
}

pub fn send_media_command(action: &str) -> Result<(), String> {
    ensure_mta();
    let manager = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()
        .map_err(|e| e.to_string())?
        .get()
        .map_err(|e| e.to_string())?;

    let session = find_active_session(&manager)
        .ok_or_else(|| "Nenhuma sessão de mídia ativa".to_string())?;

    match action {
        "play_pause" => {
            let _ = session.TryTogglePlayPauseAsync().and_then(|op| op.get());
        }
        "next" => {
            let _ = session.TrySkipNextAsync().and_then(|op| op.get());
        }
        "previous" => {
            let _ = session.TrySkipPreviousAsync().and_then(|op| op.get());
        }
        _ => return Err("Ação de mídia inválida".into()),
    }

    Ok(())
}

pub fn seek_media_position(position_secs: f64) -> Result<(), String> {
    ensure_mta();
    let manager = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()
        .map_err(|e| e.to_string())?
        .get()
        .map_err(|e| e.to_string())?;

    let session = find_active_session(&manager)
        .ok_or_else(|| "Nenhuma sessão de mídia ativa".to_string())?;

    let start_ticks = session
        .GetTimelineProperties()
        .ok()
        .and_then(|t| t.StartTime().ok())
        .map(|ts| ts.Duration)
        .unwrap_or(0);

    let target_ticks = start_ticks + (position_secs.max(0.0) * TICKS_PER_SECOND) as i64;
    let _ = session
        .TryChangePlaybackPositionAsync(target_ticks)
        .and_then(|op| op.get());

    Ok(())
}

/// Registra listener nativo do GSMTC em thread MTA (zero polling).
pub fn spawn_gsmtc_listener(app: AppHandle) {
    std::thread::Builder::new()
        .name("winrt-gsmtc-listener".into())
        .spawn(move || {
            ensure_mta();

            let manager = match GlobalSystemMediaTransportControlsSessionManager::RequestAsync()
                .and_then(|op| op.get())
            {
                Ok(m) => m,
                Err(e) => {
                    eprintln!("[GSMTC] ERRO ao iniciar SessionManager: {e}");
                    return;
                }
            };

            #[cfg(debug_assertions)]
            eprintln!("[GSMTC] Listener iniciado com sucesso");

            let active_session: Arc<Mutex<Option<GlobalSystemMediaTransportControlsSession>>> =
                Arc::new(Mutex::new(None));

            let app_for_session = app.clone();
            let active_for_cb = active_session.clone();
            let _ = manager.CurrentSessionChanged(&TypedEventHandler::new(
                move |mgr: &Option<GlobalSystemMediaTransportControlsSessionManager>, _| {
                    if let Some(m) = mgr {
                        let new_sess = find_active_session(m);
                        let info = new_sess.as_ref().and_then(|s| {
                            attach_session_handlers(s, app_for_session.clone());
                            extract_session_info(s)
                        });
                        *active_for_cb.lock().unwrap() = new_sess;
                        let _ = app_for_session.emit("media-updated", info);
                    }
                    Ok(())
                },
            ));

            if let Some(session) = find_active_session(&manager) {
                attach_session_handlers(&session, app.clone());
                let info = extract_session_info(&session);
                #[cfg(debug_assertions)]
                if let Some(ref m) = info {
                    eprintln!(
                        "[GSMTC] Sessão inicial detectada: '{}' - '{}'",
                        m.title, m.artist
                    );
                }
                *active_session.lock().unwrap() = Some(session);
                let _ = app.emit("media-updated", info);
            }

            loop {
                std::thread::park();
            }
        })
        .expect("Falha ao iniciar listener GSMTC");
}

fn attach_session_handlers(
    session: &GlobalSystemMediaTransportControlsSession,
    app: AppHandle,
) {
    let app_props = app.clone();
    let _ = session.MediaPropertiesChanged(&TypedEventHandler::new(
        move |s: &Option<GlobalSystemMediaTransportControlsSession>, _| {
            if let Some(sess) = s {
                let _ = app_props.emit("media-updated", extract_session_info(sess));
            }
            Ok(())
        },
    ));

    let app_play = app.clone();
    let _ = session.PlaybackInfoChanged(&TypedEventHandler::new(
        move |s: &Option<GlobalSystemMediaTransportControlsSession>, _| {
            if let Some(sess) = s {
                let _ = app_play.emit("media-updated", extract_session_info(sess));
            }
            Ok(())
        },
    ));

    let app_timeline = app;
    let _ = session.TimelinePropertiesChanged(&TypedEventHandler::new(
        move |s: &Option<GlobalSystemMediaTransportControlsSession>, _| {
            if let Some(sess) = s {
                let _ = app_timeline.emit("media-updated", extract_session_info(sess));
            }
            Ok(())
        },
    ));
}

fn extract_session_info(
    session: &GlobalSystemMediaTransportControlsSession,
) -> Option<MediaInfo> {
    let props = session.TryGetMediaPropertiesAsync().ok()?.get().ok()?;
    let playback = session.GetPlaybackInfo().ok()?;

    let title = props.Title().ok()?.to_string();
    let artist = props.Artist().ok().map(|s| s.to_string()).unwrap_or_default();
    let album = props
        .AlbumTitle()
        .ok()
        .map(|s| s.to_string())
        .unwrap_or_default();
    let app_id = session
        .SourceAppUserModelId()
        .ok()
        .map(|s| s.to_string())
        .unwrap_or_default();

    let is_playing = matches!(
        playback.PlaybackStatus(),
        Ok(GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing)
    );

    let (position_secs, duration_secs) = session
        .GetTimelineProperties()
        .ok()
        .map(|tl| {
            let start = tl.StartTime().map(|t| t.Duration).unwrap_or(0);
            let end = tl.EndTime().map(|t| t.Duration).unwrap_or(0);
            let pos = tl.Position().map(|t| t.Duration).unwrap_or(0);
            let dur = ((end - start).max(0) as f64) / TICKS_PER_SECOND;
            let cur = ((pos - start).max(0) as f64) / TICKS_PER_SECOND;
            (cur.min(dur), dur)
        })
        .unwrap_or((0.0, 0.0));

    let thumbnail_base64 = props.Thumbnail().ok().and_then(|thumb_ref| {
        let stream = thumb_ref.OpenReadAsync().ok()?.get().ok()?;
        let size = stream.Size().ok()? as u32;
        if size == 0 || size > 2_000_000 {
            return None;
        }
        let buffer = Buffer::Create(size).ok()?;
        let read_buf = stream
            .ReadAsync(&buffer, size, InputStreamOptions::ReadAhead)
            .ok()?
            .get()
            .ok()?;

        let reader = DataReader::FromBuffer(&read_buf).ok()?;
        let mut bytes = vec![0u8; read_buf.Length().ok()? as usize];
        reader.ReadBytes(&mut bytes).ok()?;
        Some(base64::engine::general_purpose::STANDARD.encode(bytes))
    });

    Some(MediaInfo {
        title,
        artist,
        album,
        is_playing,
        app_id,
        thumbnail_base64,
        position_secs,
        duration_secs,
    })
}
