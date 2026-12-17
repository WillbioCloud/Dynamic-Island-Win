use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Emitter};
use windows::Win32::Media::Audio::Endpoints::IAudioMeterInformation;
use windows::Win32::Media::Audio::{eMultimedia, eRender, IMMDeviceEnumerator, MMDeviceEnumerator};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED,
};

/// Controla a thread do medidor de pico WASAPI sem gastar CPU quando pausado (Condvar).
pub struct AudioMeterController {
    active: Mutex<bool>,
    cvar: Condvar,
}

impl AudioMeterController {
    pub fn new() -> Self {
        Self {
            active: Mutex::new(false),
            cvar: Condvar::new(),
        }
    }

    pub fn set_active(&self, enabled: bool) {
        let mut guard = self.active.lock().unwrap();
        if *guard != enabled {
            *guard = enabled;
            self.cvar.notify_all();
        }
    }
}

pub fn spawn_audio_meter(app: AppHandle, controller: Arc<AudioMeterController>) {
    std::thread::Builder::new()
        .name("win32-wasapi-peak-meter".into())
        .spawn(move || unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);

            let mut cached_meter: Option<IAudioMeterInformation> = None;
            let mut last_sent: f32 = -1.0;

            loop {
                // Dorme com 0.0% de CPU enquanto nenhuma mídia está tocando
                {
                    let mut guard = controller.active.lock().unwrap();
                    while !*guard {
                        if last_sent > 0.0 {
                            last_sent = 0.0;
                            let _ = app.emit("audio-peak", 0.0_f32);
                        }
                        cached_meter = None;
                        guard = controller.cvar.wait(guard).unwrap();
                    }
                }

                // Obtém o IAudioMeterInformation do dispositivo padrão de saída (1 vez)
                if cached_meter.is_none() {
                    if let Ok(enumerator) = CoCreateInstance::<_, IMMDeviceEnumerator>(
                        &MMDeviceEnumerator,
                        None,
                        CLSCTX_ALL,
                    ) {
                        if let Ok(device) = enumerator.GetDefaultAudioEndpoint(eRender, eMultimedia)
                        {
                            cached_meter = device
                                .Activate::<IAudioMeterInformation>(CLSCTX_ALL, None)
                                .ok();
                        }
                    }
                }

                if let Some(ref meter) = cached_meter {
                    match meter.GetPeakValue() {
                        Ok(peak) => {
                            let clamped = peak.clamp(0.0, 1.0);
                            if (clamped - last_sent).abs() >= 0.015 {
                                last_sent = clamped;
                                let _ = app.emit("audio-peak", clamped);
                            }
                        }
                        Err(_) => {
                            // Dispositivo de áudio mudou (ex: conectou fone) -> recria na próxima
                            cached_meter = None;
                        }
                    }
                }

                std::thread::sleep(Duration::from_millis(60));
            }
        })
        .expect("Falha ao iniciar medidor de pico de áudio");
}
