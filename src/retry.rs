use crate::asr::model_present;
use crate::audio::build_wav_blocking;
use crate::config::{TinyAsrLang, TinyAsrMode};
use crate::session::RecordingSession;
use crate::ui::motion::CARD_IMPULSE_RELEASE;
use crate::ui::{CastApp, Status};

impl CastApp {
    pub(crate) fn spawn_cloud_wav(&mut self, config: crate::config::AppConfig, wav: Vec<u8>) {
        let (sender, receiver) = tokio::sync::mpsc::channel(16);
        self.events = Some(receiver);
        self.event_tx = Some(sender.clone());
        let join = self.runtime.spawn(async move {
            crate::api::run(config, wav, sender).await;
        });
        self.cloud_abort = Some(join.abort_handle());
        self.local_busy_since = None;
        self.status = Status::Busy("Распознаю...".to_string());
    }

    pub(crate) fn run_pcm_with(&mut self, cloud: bool, mode: TinyAsrMode) {
        if matches!(self.status, Status::Recording | Status::Busy(_)) {
            return;
        }
        let Some((pcm, rate)) = self.last_pcm.clone() else {
            return;
        };
        self.stream_text.clear();
        self.pause_tracker.reset();
        self.voice_dust.clear();
        self.local_busy_since = None;
        self.started_at = None;
        self.done_at = None;
        self.refine_stage = false;
        self.last_pcm_cloud = cloud;
        let session = RecordingSession::for_retry(&self.config, mode, cloud);
        self.recording_session = Some(session.clone());
        self.card_impulse.impulse(CARD_IMPULSE_RELEASE);
        if cloud {
            match build_wav_blocking(&pcm, rate) {
                Ok(wav) => self.spawn_cloud_wav(session.config.clone(), wav),
                Err(error) => {
                    self.recording_session = None;
                    self.status = Status::Error(error);
                }
            }
            return;
        }
        if !model_present() {
            self.recording_session = None;
            self.status = Status::Error(
                "Модель TinyASR не установлена — скачайте её во вкладке Whisper".to_string(),
            );
            return;
        }
        if session.config.tinyasr_lang == TinyAsrLang::Auto {
            self.asr_manager
                .ensure_lid_background(session.config.clone());
        }
        let (sender, receiver) = tokio::sync::mpsc::channel(32);
        self.events = Some(receiver);
        self.event_tx = Some(sender.clone());
        let mut handle = crate::asr::spawn_stream(
            std::sync::Arc::clone(&self.asr_manager),
            mode,
            session.config.tinyasr_lang,
            session.config.tinyasr_quality,
            session.config.clone(),
            sender,
        );
        handle.offer_raw(&pcm, rate);
        handle.finish(&[], rate);
        self.stream_handle = None;
        self.local_busy_since = Some(std::time::Instant::now());
        self.status = Status::Busy("Распознаю...".to_string());
    }

    pub(crate) fn retry_last_audio(&mut self) {
        let mode = self.config.tinyasr_mode;
        self.run_pcm_with(self.last_pcm_cloud, mode);
    }

    pub(crate) fn retry_with_other_engine(&mut self) {
        let mode = self.config.tinyasr_mode;
        self.run_pcm_with(!self.last_pcm_cloud, mode);
    }
}
