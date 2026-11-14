//! Implementação do player usando GStreamer

use fedplay_core::{PlaybackState, PlayerState, Track};
use gstreamer::glib::ControlFlow;
use gstreamer::prelude::*;
use gstreamer::{Element, ElementFactory, State as GstState};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use thiserror::Error;

/// Eventos emitidos pelo backend de áudio.
#[derive(Debug, Clone)]
pub enum PlayerEvent {
    /// A faixa terminou de ser reproduzida.
    EndOfStream,

    /// Ocorreu um erro durante a reprodução.
    Error {
        message: String,
        debug: Option<String>,
    },

    /// O estado de reprodução foi alterado.
    StateChanged(PlaybackState),
}

#[derive(Error, Debug)]
pub enum AudioError {
    #[error("Falha ao inicializar GStreamer")]
    InitError,

    #[error("Falha ao criar o elemento de reprodução")]
    PipelineError,

    #[error("Arquivo não encontrado ou inacessível: {0}")]
    FileNotFound(String),

    #[error("Formato de áudio não suportado")]
    UnsupportedFormat,
}

/// Player de áudio usando um único elemento playbin.
pub struct GStreamerPlayer {
    player: Element,
    state: Arc<Mutex<PlayerState>>,
    bus_watch: Option<gstreamer::bus::BusWatchGuard>,
    event_tx: Sender<PlayerEvent>,
    event_rx: Option<Receiver<PlayerEvent>>,
}

impl GStreamerPlayer {
    /// Cria uma única instância do elemento de reprodução.
    pub fn new() -> Result<Self, AudioError> {
        gstreamer::init().map_err(|_| AudioError::InitError)?;

        let player = ElementFactory::make("playbin")
            .build()
            .map_err(|_| AudioError::PipelineError)?;

        let state = Arc::new(Mutex::new(PlayerState::default()));

        let (event_tx, event_rx) = mpsc::channel();

        Ok(Self {
            player,
            state,
            bus_watch: None,
            event_tx,
            event_rx: Some(event_rx),
        })
    }

    /// Interrompe a faixa anterior e carrega uma nova.
    pub fn load(&mut self, track: &Track) -> Result<(), AudioError> {
        if !track.path.is_file() {
            return Err(AudioError::FileNotFound(
                track.path.to_string_lossy().into_owned(),
            ));
        }

        let path = track
            .path
            .canonicalize()
            .map_err(|_| AudioError::FileNotFound(track.path.to_string_lossy().into_owned()))?;

        let uri =
            gstreamer::glib::filename_to_uri(&path, None).map_err(|_| AudioError::PipelineError)?;

        // Parar completamente a reprodução anterior antes de trocar a URI.
        self.player
            .set_state(GstState::Null)
            .map_err(|_| AudioError::PipelineError)?;

        // Definir o novo ficheiro no mesmo elemento playbin.
        self.player.set_property("uri", uri.as_str());

        // Sincronizar o estado interno com a nova faixa.
        let mut state = self.state.lock().map_err(|_| AudioError::PipelineError)?;

        state.current_track_id = Some(track.id);
        state.playback = PlaybackState::Stopped;
        state.position_ms = 0;
        state.duration_ms = 0;

        Ok(())
    }

    /// Inicia a reprodução da faixa carregada.
    pub fn play(&self) -> Result<(), AudioError> {
        self.player
            .set_state(GstState::Playing)
            .map_err(|_| AudioError::PipelineError)?;

        let mut state = self.state.lock().map_err(|_| AudioError::PipelineError)?;

        state.playback = PlaybackState::Playing;

        Ok(())
    }

    /// Pausa a reprodução atual.
    pub fn pause(&self) -> Result<(), AudioError> {
        self.player
            .set_state(GstState::Paused)
            .map_err(|_| AudioError::PipelineError)?;

        let mut state = self.state.lock().map_err(|_| AudioError::PipelineError)?;

        state.playback = PlaybackState::Paused;

        Ok(())
    }

    /// Para a reprodução e coloca o elemento em estado Null.
    pub fn stop(&self) -> Result<(), AudioError> {
        self.player
            .set_state(GstState::Null)
            .map_err(|_| AudioError::PipelineError)?;

        let mut state = self.state.lock().map_err(|_| AudioError::PipelineError)?;

        state.playback = PlaybackState::Stopped;
        state.position_ms = 0;

        Ok(())
    }

    /// Define o volume entre 0.0 e 1.0.
    pub fn set_volume(&self, volume: f64) -> Result<(), AudioError> {
        let volume = volume.clamp(0.0, 1.0);

        self.player.set_property("volume", volume);

        let mut state = self.state.lock().map_err(|_| AudioError::PipelineError)?;

        state.volume = volume;

        Ok(())
    }

    /// Disponibiliza o receptor dos eventos do player.
    /// Só pode ser chamado uma vez.
    pub fn take_events(&mut self) -> Option<Receiver<PlayerEvent>> {
        self.event_rx.take()
    }

    /// Devolve uma cópia do estado interno do leitor.
    pub fn get_state(&self) -> PlayerState {
        self.state
            .lock()
            .map(|state| state.clone())
            .unwrap_or_default()
    }

    /// Consulta a posição atual da reprodução, em milissegundos.
    pub fn get_position(&self) -> Option<u64> {
        let position = self.player.query_position::<gstreamer::ClockTime>()?;

        let position_ms = position.mseconds();

        if let Ok(mut state) = self.state.lock() {
            state.position_ms = position_ms;
        }

        Some(position_ms)
    }

    /// Consulta a duração total da faixa, em milissegundos.
    pub fn get_duration(&self) -> Option<u64> {
        let duration = self.player.query_duration::<gstreamer::ClockTime>()?;

        let duration_ms = duration.mseconds();

        if let Ok(mut state) = self.state.lock() {
            state.duration_ms = duration_ms;
        }

        Some(duration_ms)
    }

    /// Procura uma posição específica, em milissegundos.
    pub fn seek(&self, position_ms: u64) -> Result<(), AudioError> {
        let position = gstreamer::ClockTime::from_mseconds(position_ms);

        self.player
            .seek_simple(
                gstreamer::SeekFlags::FLUSH | gstreamer::SeekFlags::KEY_UNIT,
                position,
            )
            .map_err(|_| AudioError::PipelineError)?;

        let mut state = self.state.lock().map_err(|_| AudioError::PipelineError)?;

        state.position_ms = position_ms;

        Ok(())
    }

    /// Regista um monitor para os eventos do GStreamer Bus.
    pub fn attach_bus_watch(&mut self) -> Result<(), AudioError> {
        // Evita registar o mesmo monitor mais de uma vez.
        if self.bus_watch.is_some() {
            return Ok(());
        }

        let bus = self.player.bus().ok_or(AudioError::PipelineError)?;

        let state = Arc::clone(&self.state);

        // Identifica o elemento principal para ignorar mudanças
        // de estado dos elementos internos do playbin.
        let player_name = self.player.name().to_string();

        let event_tx = self.event_tx.clone();

        let source_id = bus
            .add_watch_local(move |_bus, message| {
                match message.view() {
                    // A faixa terminou normalmente.
                    gstreamer::MessageView::Eos(_) => {
                        if let Ok(mut state) = state.lock() {
                            state.playback = PlaybackState::Stopped;
                            state.position_ms = 0;
                        }

                        let _ = event_tx.send(PlayerEvent::EndOfStream);

                        println!("[Fedplay] Reprodução concluída.");
                    }

                    // Ocorreu um erro durante a reprodução.
                    gstreamer::MessageView::Error(error) => {
                        let message = error.error().to_string();
                        let debug = error.debug().map(|details| details.to_string());

                        eprintln!("[Fedplay] Erro GStreamer: {message}");

                        if let Some(details) = &debug {
                            eprintln!("[Fedplay] Detalhes: {details}");
                        }

                        if let Ok(mut state) = state.lock() {
                            state.playback = PlaybackState::Stopped;
                        }

                        let _ = event_tx.send(PlayerEvent::Error { message, debug });
                    }

                    // O estado do pipeline mudou.
                    gstreamer::MessageView::StateChanged(changed) => {
                        let is_main_player = message
                            .src()
                            .map(|src| src.name().as_str() == player_name)
                            .unwrap_or(false);

                        if is_main_player {
                            let playback = match changed.current() {
                                gstreamer::State::Playing => PlaybackState::Playing,
                                gstreamer::State::Paused => PlaybackState::Paused,
                                gstreamer::State::Ready | gstreamer::State::Null => {
                                    PlaybackState::Stopped
                                }
                                _ => return ControlFlow::Continue,
                            };

                            if let Ok(mut state) = state.lock() {
                                state.playback = playback;
                            }

                            let _ = event_tx.send(PlayerEvent::StateChanged(playback));

                            println!("[Fedplay] Estado alterado: {:?}", playback);
                        }
                    }

                    _ => {}
                }

                ControlFlow::Continue
            })
            .map_err(|_| AudioError::PipelineError)?;

        self.bus_watch = Some(source_id);

        Ok(())
    }
}

impl Drop for GStreamerPlayer {
    fn drop(&mut self) {
        // Remover o monitor do Bus.
        drop(self.bus_watch.take());

        let _ = self.player.set_state(GstState::Null);
    }
}
