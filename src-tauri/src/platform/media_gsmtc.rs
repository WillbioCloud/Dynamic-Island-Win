use base64::Engine;
use serde::Serialize;
use tauri::{AppHandle, Emitter};
use windows::Foundation::TypedEventHandler;
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession, GlobalSystemMediaTransportControlsSessionManager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus,
};
use windows::Storage::Streams::{Buffer, InputStreamOptions};

#[derive(Debug, Clone, Serialize)]
pub struct MediaInfo {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub is_playing: bool,
    pub app_id: String,
    pub thumbnail_base64: Option<String>,
}

pub fn fetch_current_media() -> Option<MediaInfo> {
    let manager = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()
        .ok()?
        .get()
        .ok()?;
    let session = manager.GetCurrentSession().ok()?;
    extract_session_info(&session)
}

pub fn send_media_command(action: &str) -> Result<(), String> {
    let manager = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()
        .map_err(|e| e.to_string())?
        .get()
        .map_err(|e| e.to_string())?;

    let session = manager.GetCurrentSession().map_err(|e| e.to_string())?;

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

/// Registra listener nativo do GSMTC (zero polling) e emite "media-updated" ao mudar faixa/estado
pub fn spawn_gsmtc_listener(app: AppHandle) {
    std::thread::Builder::new()
        .name("winrt-gsmtc-listener".into())
        .spawn(move || {
            let Ok(op) = GlobalSystemMediaTransportControlsSessionManager::RequestAsync() else {
                return;
            };
            let Ok(manager) = op.get() else {
                return;
            };

            let app_for_session = app.clone();
            let _ = manager.CurrentSessionChanged(&TypedEventHandler::new(
                move |mgr: &Option<GlobalSystemMediaTransportControlsSessionManager>, _| {
                    if let Some(m) = mgr {
                        let info = m
                            .GetCurrentSession()
                            .ok()
                            .and_then(|s| {
                                attach_session_handlers(&s, app_for_session.clone());
                                extract_session_info(&s)
                            });
                        let _ = app_for_session.emit("media-updated", info);
                    }
                    Ok(())
                },
            ));

            if let Ok(session) = manager.GetCurrentSession() {
                attach_session_handlers(&session, app.clone());
                let _ = app.emit("media-updated", extract_session_info(&session));
            }

            // Mantém o objeto COM/WinRT vivo sem consumir CPU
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

    let app_play = app;
    let _ = session.PlaybackInfoChanged(&TypedEventHandler::new(
        move |s: &Option<GlobalSystemMediaTransportControlsSession>, _| {
            if let Some(sess) = s {
                let _ = app_play.emit("media-updated", extract_session_info(sess));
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

        let reader = windows::Storage::Streams::DataReader::FromBuffer(&read_buf).ok()?;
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
    })
}
