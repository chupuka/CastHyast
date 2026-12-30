use crate::config::{AppConfig, AsrMode, TinyAsrMode};
use crate::ui::{CastApp, Status};
use std::time::Duration;

pub(crate) const MAX_RECORD_SECS: u64 = 600;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SessionEngine {
    LocalBatch,
    LocalStream,
    Cloud,
}

#[derive(Clone, Debug)]
pub(crate) struct RecordingSession {
    pub engine: SessionEngine,
    pub auto_stop: bool,
    pub auto_insert: bool,
    pub config: AppConfig,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum InsertOutcome {
    Copied,
    Pasted,
    CopyOnlySettings,
    PasteFailedCopied,
}

impl RecordingSession {
    pub(crate) fn from_config(config: &AppConfig) -> Self {
        let engine = match config.asr_mode {
            AsrMode::CloudApi => SessionEngine::Cloud,
            AsrMode::LocalTinyAsr => match config.tinyasr_mode {
                TinyAsrMode::Batch => SessionEngine::LocalBatch,
                TinyAsrMode::Stream => SessionEngine::LocalStream,
            },
        };
        Self {
            engine,
            auto_stop: config.tinyasr_auto_stop,
            auto_insert: config.auto_insert,
            config: config.clone(),
        }
    }

    pub(crate) fn for_retry(config: &AppConfig, mode: TinyAsrMode, cloud: bool) -> Self {
        let engine = if cloud {
            SessionEngine::Cloud
        } else {
            match mode {
                TinyAsrMode::Batch => SessionEngine::LocalBatch,
                TinyAsrMode::Stream => SessionEngine::LocalStream,
            }
        };
        Self {
            engine,
            auto_stop: false,
            auto_insert: config.auto_insert,
            config: config.clone(),
        }
    }
}

impl CastApp {
    pub(crate) fn session_stream_active(&self) -> bool {
        self.recording_session
            .as_ref()
            .is_some_and(|session| session.engine == SessionEngine::LocalStream)
            && matches!(self.status, Status::Recording)
            && !self.show_settings
    }

    pub(crate) fn session_settings_locked(&self) -> bool {
        self.recording_session.is_some() && matches!(self.status, Status::Recording)
    }

    pub(crate) fn show_window_no_activate(&mut self, context: &egui::Context) {
        if self.hidden {
            context.send_viewport_cmd(egui::ViewportCommand::Visible(true));
            self.hidden = false;
            crate::paste::reveal_widget_no_activate();
            context.request_repaint();
        }
    }

    pub(crate) fn request_autosave(&mut self) {
        self.autosave_at = Some(std::time::Instant::now());
        self.saved_at = Some(std::time::Instant::now());
    }

    pub(crate) fn poll_session_health(&mut self, context: &egui::Context) {
        if !self.show_settings && self.hotkey_capturing {
            self.set_hotkey_capturing(false, context);
        }
        if self
            .autosave_at
            .is_some_and(|at| at.elapsed() >= Duration::from_millis(450))
        {
            self.autosave_at = None;
            self.config.save();
        }
        crate::paste::track_foreground_target();
        if self.show_settings {
            self.refresh_mics();
        } else if self.mic_tester.is_active() {
            self.mic_tester.stop();
        }
        self.mic_tester.poll();
        if matches!(self.status, Status::Recording) {
            if let Some(error) = self.recorder.take_stream_error() {
                self.fail_recording(error);
            } else if self
                .started_at
                .is_some_and(|started| started.elapsed() >= Duration::from_secs(MAX_RECORD_SECS))
            {
                self.stop_recording();
            } else if let Some(session) = self.recording_session.as_ref() {
                if session.auto_stop {
                    let limit =
                        (session.config.auto_stop_silence_ms as f32 / 1000.0).clamp(0.4, 4.0);
                    let rms = self.recorder.raw_rms();
                    if self.pause_tracker.feed(rms, limit) {
                        self.stop_recording();
                    }
                }
            }
        }
        if matches!(self.status, Status::Error(_)) {
            if !self.error_revealed {
                self.error_revealed = true;
                self.show_window_no_activate(context);
            }
        } else {
            self.error_revealed = false;
        }
        let housekeeping_busy = matches!(self.status, Status::Recording | Status::Busy(_))
            || self.stream_handle.is_some()
            || self.mic_tester.is_active()
            || self.paste_rx.is_some();
        let allow_unload = !self.show_settings;
        self.housekeeper.tick(
            housekeeping_busy,
            allow_unload,
            &self.asr_manager,
            &mut self.last_pcm,
        );
    }

    fn fail_recording(&mut self, error: String) {
        if let Some(abort) = self.cloud_abort.take() {
            abort.abort();
        }
        if let Some(handle) = self.stream_handle.take() {
            handle.cancel();
        }
        if let Ok((pcm, rate)) = self.recorder.stop_take() {
            if !pcm.is_empty() {
                self.last_pcm_cloud = self
                    .recording_session
                    .as_ref()
                    .is_some_and(|session| session.engine == SessionEngine::Cloud);
                self.last_pcm = Some((pcm, rate));
            }
        } else {
            self.recorder.discard();
        }
        self.recording_session = None;
        self.refine_stage = false;
        self.stream_text.clear();
        self.voice_dust.clear();
        self.pause_tracker.reset();
        self.events = None;
        self.event_tx = None;
        self.paste_rx = None;
        self.local_busy_since = None;
        self.started_at = None;
        self.done_at = None;
        self.status = Status::Error(error);
    }

    pub(crate) fn poll_paste_result(&mut self) {
        let result = match self.paste_rx.as_ref() {
            Some(receiver) => match receiver.try_recv() {
                Ok(value) => Some(value),
                Err(std::sync::mpsc::TryRecvError::Empty) => None,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.paste_rx = None;
                    return;
                }
            },
            None => None,
        };
        if let Some(result) = result {
            self.paste_rx = None;
            self.insert_outcome = match result {
                Ok(()) => InsertOutcome::Pasted,
                Err(_) => InsertOutcome::PasteFailedCopied,
            };
            if self.done_at.is_some() {
                self.done_at = Some(std::time::Instant::now());
            }
            self.card_impulse.impulse(5.0);
        }
    }
}
