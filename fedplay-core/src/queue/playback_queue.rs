use crate::Track;
use rand::seq::SliceRandom;

/// Modos de repetição da fila.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RepeatMode {
    /// Não repetir.
    #[default]
    Off,

    /// Repetir toda a fila.
    All,

    /// Repetir apenas a faixa atual.
    One,
}

/// Ação a executar quando uma faixa termina.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueueAction {
    /// Reproduzir a próxima faixa.
    PlayNext,

    /// Reproduzir novamente a faixa atual.
    ReplayCurrent,

    /// A reprodução chegou ao fim.
    Finished,
}

/// Fila de reprodução do Fedplay.
#[derive(Debug, Default)]
pub struct PlaybackQueue {
    tracks: Vec<Track>,
    original_tracks: Option<Vec<Track>>,
    current_index: Option<usize>,
    repeat_mode: RepeatMode,
    shuffle_enabled: bool,
}

impl PlaybackQueue {
    /// Cria uma fila vazia.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adiciona uma faixa ao final da fila.
    ///
    /// A adição não seleciona automaticamente a faixa.
    pub fn add(&mut self, track: Track) {
        if let Some(original) = &mut self.original_tracks {
            original.push(track.clone());
        }

        self.tracks.push(track);
    }

    /// Adiciona várias faixas ao final da fila.
    pub fn add_many<I>(&mut self, tracks: I)
    where
        I: IntoIterator<Item = Track>,
    {
        let tracks: Vec<Track> = tracks.into_iter().collect();

        if let Some(original) = &mut self.original_tracks {
            original.extend(tracks.iter().cloned());
        }

        self.tracks.extend(tracks);
    }

    /// Retorna a faixa atualmente selecionada.
    pub fn current(&self) -> Option<&Track> {
        self.current_index.and_then(|index| self.tracks.get(index))
    }

    /// Substitui todas as faixas preservando as preferências de reprodução
    /// e a faixa actualmente seleccionada, quando ainda existir.
    pub fn replace_tracks<I>(&mut self, tracks: I)
    where
        I: IntoIterator<Item = Track>,
    {
        let current_id = self.current().map(|track| track.id);
        let shuffle_enabled = self.shuffle_enabled;

        let mut new_tracks: Vec<Track> = tracks.into_iter().collect();

        // Recuperar a posição da faixa actual na nova biblioteca.
        let current_index =
            current_id.and_then(|id| new_tracks.iter().position(|track| track.id == id));

        if shuffle_enabled {
            // Guardar a nova ordem original.
            self.original_tracks = Some(new_tracks.clone());

            // Manter a faixa actual e baralhar as seguintes.
            if let Some(index) = current_index {
                let mut upcoming = new_tracks.split_off(index + 1);

                upcoming.shuffle(&mut rand::thread_rng());

                new_tracks.extend(upcoming);
            } else {
                new_tracks.shuffle(&mut rand::thread_rng());
            }
        } else {
            self.original_tracks = None;
        }

        self.tracks = new_tracks;
        self.current_index = current_index;
    }

    /// Seleciona uma faixa pelo índice.
    ///
    /// Retorna `true` se o índice for válido.
    pub fn set_current(&mut self, index: usize) -> bool {
        if index >= self.tracks.len() {
            return false;
        }

        self.current_index = Some(index);
        true
    }

    /// Remove uma faixa pelo índice.
    ///
    /// Se a faixa removida for a atual, seleciona a seguinte,
    /// quando existir; caso contrário, seleciona a anterior.
    pub fn remove(&mut self, index: usize) -> Option<Track> {
        if index >= self.tracks.len() {
            return None;
        }

        let removed = self.tracks.remove(index);

        if let Some(original) = &mut self.original_tracks
            && let Some(original_index) = original.iter().position(|track| track.id == removed.id)
        {
            original.remove(original_index);
        }

        match self.current_index {
            None => {}
            Some(current) if index < current => {
                self.current_index = Some(current - 1);
            }
            Some(current) if index == current => {
                self.current_index = if self.tracks.is_empty() {
                    None
                } else {
                    Some(index.min(self.tracks.len() - 1))
                };
            }
            Some(_) => {}
        }

        Some(removed)
    }

    /// Remove todas as faixas e limpa a seleção atual.
    pub fn clear(&mut self) {
        self.tracks.clear();
        self.original_tracks = None;
        self.current_index = None;
        self.shuffle_enabled = false;
    }

    /// Retorna a quantidade de faixas na fila.
    pub fn len(&self) -> usize {
        self.tracks.len()
    }

    /// Verifica se a fila está vazia.
    pub fn is_empty(&self) -> bool {
        self.tracks.is_empty()
    }

    /// Retorna todas as faixas da fila.
    pub fn tracks(&self) -> &[Track] {
        &self.tracks
    }

    /// Define o modo de repetição.
    pub fn set_repeat_mode(&mut self, mode: RepeatMode) {
        self.repeat_mode = mode;
    }

    /// Retorna o modo de repetição atual.
    pub fn repeat_mode(&self) -> RepeatMode {
        self.repeat_mode
    }

    /// Avança manualmente para a próxima faixa.
    ///
    /// Em RepeatMode::All, a fila volta à primeira faixa.
    /// Nos outros modos, permanece na última faixa.
    pub fn next_track(&mut self) -> Option<&Track> {
        if self.tracks.is_empty() {
            self.current_index = None;
            return None;
        }

        let next_index = match self.current_index {
            None => 0,
            Some(current) if current + 1 < self.tracks.len() => current + 1,
            Some(_) if self.repeat_mode == RepeatMode::All => 0,
            Some(_) => return self.current(),
        };

        self.current_index = Some(next_index);
        self.current()
    }

    /// Retrocede manualmente para a faixa anterior.
    ///
    /// Em RepeatMode::All, a primeira faixa regressa à última.
    pub fn previous_track(&mut self) -> Option<&Track> {
        if self.tracks.is_empty() {
            self.current_index = None;
            return None;
        }

        let previous_index = match self.current_index {
            None => return None,
            Some(current) if current > 0 => current - 1,
            Some(_) if self.repeat_mode == RepeatMode::All => self.tracks.len() - 1,
            Some(_) => return self.current(),
        };

        self.current_index = Some(previous_index);
        self.current()
    }

    /// Determina a ação a executar quando a faixa termina.
    ///
    /// Não controla diretamente o backend de áudio.
    pub fn on_track_finished(&mut self) -> QueueAction {
        match self.repeat_mode {
            RepeatMode::One => {
                if self.current().is_some() {
                    QueueAction::ReplayCurrent
                } else {
                    QueueAction::Finished
                }
            }

            RepeatMode::All => {
                if self.tracks.is_empty() {
                    self.current_index = None;
                    return QueueAction::Finished;
                }

                let next_index = match self.current_index {
                    Some(current) if current + 1 < self.tracks.len() => current + 1,
                    _ => 0,
                };

                self.current_index = Some(next_index);
                QueueAction::PlayNext
            }

            RepeatMode::Off => {
                let Some(current) = self.current_index else {
                    return QueueAction::Finished;
                };

                if current + 1 < self.tracks.len() {
                    self.current_index = Some(current + 1);
                    QueueAction::PlayNext
                } else {
                    // Mantém a última faixa selecionada.
                    QueueAction::Finished
                }
            }
        }
    }

    /// Activa ou desactiva a reprodução aleatória.
    pub fn set_shuffle(&mut self, enabled: bool) {
        if self.shuffle_enabled == enabled {
            return;
        }

        if enabled {
            // Guardar a ordem original.
            self.original_tracks = Some(self.tracks.clone());

            // Manter a faixa actual e baralhar apenas as seguintes.
            if let Some(current) = self.current_index {
                let mut upcoming = self.tracks.split_off(current + 1);

                upcoming.shuffle(&mut rand::thread_rng());

                self.tracks.extend(upcoming);
            } else {
                self.tracks.shuffle(&mut rand::thread_rng());
            }
        } else if let Some(original) = self.original_tracks.take() {
            // Guardar a identificação da faixa actual.
            let current_id = self.current().map(|track| track.id);

            self.tracks = original;

            // Recuperar a posição da faixa actual.
            self.current_index =
                current_id.and_then(|id| self.tracks.iter().position(|track| track.id == id));
        }

        self.shuffle_enabled = enabled;
    }

    /// Verifica se o Shuffle está activo.
    pub fn is_shuffle_enabled(&self) -> bool {
        self.shuffle_enabled
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::TrackMetadata;
    use std::path::PathBuf;

    fn create_track(id: u64) -> Track {
        Track::new(
            id,
            PathBuf::from(format!("/music/track-{id}.mp3")),
            TrackMetadata::default(),
        )
    }

    fn create_queue() -> PlaybackQueue {
        let mut queue = PlaybackQueue::new();

        queue.add_many([create_track(1), create_track(2), create_track(3)]);

        queue
    }

    #[test]
    fn next_selects_first_track_when_no_track_is_selected() {
        let mut queue = create_queue();

        assert_eq!(queue.next_track().unwrap().id, 1);
    }

    #[test]
    fn next_advances_to_following_track() {
        let mut queue = create_queue();

        queue.set_current(0);

        assert_eq!(queue.next_track().unwrap().id, 2);
    }

    #[test]
    fn next_keeps_last_track_without_repeat() {
        let mut queue = create_queue();

        queue.set_current(2);

        assert_eq!(queue.next_track().unwrap().id, 3);
        assert_eq!(queue.current().unwrap().id, 3);
    }

    #[test]
    fn previous_keeps_first_track_without_repeat() {
        let mut queue = create_queue();

        queue.set_current(0);

        assert_eq!(queue.previous_track().unwrap().id, 1);
    }

    #[test]
    fn repeat_all_wraps_to_first_track() {
        let mut queue = create_queue();

        queue.set_repeat_mode(RepeatMode::All);
        queue.set_current(2);

        assert_eq!(queue.next_track().unwrap().id, 1);
    }

    #[test]
    fn repeat_all_previous_wraps_to_last_track() {
        let mut queue = create_queue();

        queue.set_repeat_mode(RepeatMode::All);
        queue.set_current(0);

        assert_eq!(queue.previous_track().unwrap().id, 3);
    }

    #[test]
    fn repeat_one_replays_current_track() {
        let mut queue = create_queue();

        queue.set_repeat_mode(RepeatMode::One);
        queue.set_current(1);

        assert_eq!(queue.on_track_finished(), QueueAction::ReplayCurrent);

        assert_eq!(queue.current().unwrap().id, 2);
    }

    #[test]
    fn repeat_all_advances_after_track_finished() {
        let mut queue = create_queue();

        queue.set_repeat_mode(RepeatMode::All);
        queue.set_current(0);

        assert_eq!(queue.on_track_finished(), QueueAction::PlayNext);

        assert_eq!(queue.current().unwrap().id, 2);
    }

    #[test]
    fn repeat_all_wraps_after_last_track_finished() {
        let mut queue = create_queue();

        queue.set_repeat_mode(RepeatMode::All);
        queue.set_current(2);

        assert_eq!(queue.on_track_finished(), QueueAction::PlayNext);

        assert_eq!(queue.current().unwrap().id, 1);
    }

    #[test]
    fn no_repeat_finishes_and_keeps_last_track() {
        let mut queue = create_queue();

        queue.set_current(2);

        assert_eq!(queue.on_track_finished(), QueueAction::Finished);

        assert_eq!(queue.current().unwrap().id, 3);
    }

    #[test]
    fn empty_queue_finishes_without_panicking() {
        let mut queue = PlaybackQueue::new();

        assert_eq!(queue.on_track_finished(), QueueAction::Finished);

        assert!(queue.current().is_none());
    }

    #[test]
    fn shuffle_preserves_current_track() {
        let mut queue = create_queue();

        queue.set_current(1);
        queue.set_shuffle(true);

        assert_eq!(queue.current().unwrap().id, 2);
        assert!(queue.is_shuffle_enabled());
    }

    #[test]
    fn shuffle_preserves_all_tracks() {
        let mut queue = create_queue();

        queue.set_shuffle(true);

        let mut ids: Vec<u64> = queue.tracks().iter().map(|track| track.id).collect();

        ids.sort_unstable();

        assert_eq!(ids, vec![1, 2, 3]);
    }

    #[test]
    fn disabling_shuffle_restores_original_order() {
        let mut queue = create_queue();

        queue.set_current(1);
        queue.set_shuffle(true);
        queue.set_shuffle(false);

        let ids: Vec<u64> = queue.tracks().iter().map(|track| track.id).collect();

        assert_eq!(ids, vec![1, 2, 3]);
        assert_eq!(queue.current().unwrap().id, 2);
        assert!(!queue.is_shuffle_enabled());
    }

    #[test]
    fn adding_track_during_shuffle_preserves_original_order() {
        let mut queue = create_queue();

        queue.set_shuffle(true);
        queue.add(create_track(4));
        queue.set_shuffle(false);

        let ids: Vec<u64> = queue.tracks().iter().map(|track| track.id).collect();

        assert_eq!(ids, vec![1, 2, 3, 4]);
    }

    #[test]
    fn removing_track_during_shuffle_preserves_original_order() {
        let mut queue = create_queue();

        queue.set_current(1);
        queue.set_shuffle(true);

        let index = queue
            .tracks()
            .iter()
            .position(|track| track.id == 1)
            .unwrap();

        queue.remove(index);
        queue.set_shuffle(false);

        let ids: Vec<u64> = queue.tracks().iter().map(|track| track.id).collect();

        assert_eq!(ids, vec![2, 3]);
        assert_eq!(queue.current().unwrap().id, 2);
    }

    #[test]
    fn clear_resets_shuffle_state() {
        let mut queue = create_queue();

        queue.set_shuffle(true);
        queue.clear();

        assert!(queue.is_empty());
        assert!(!queue.is_shuffle_enabled());
        assert!(queue.current().is_none());
    }

    #[test]
    fn replace_tracks_preserves_repeat_mode() {
        let mut queue = create_queue();

        queue.set_repeat_mode(RepeatMode::All);
        queue.replace_tracks([create_track(4), create_track(5)]);

        assert_eq!(queue.repeat_mode(), RepeatMode::All);
    }

    #[test]
    fn replace_tracks_preserves_shuffle_state() {
        let mut queue = create_queue();

        queue.set_shuffle(true);
        queue.replace_tracks([create_track(4), create_track(5)]);

        assert!(queue.is_shuffle_enabled());
    }

    #[test]
    fn replace_tracks_preserves_current_track() {
        let mut queue = create_queue();

        queue.set_current(1);
        queue.replace_tracks([
            create_track(1),
            create_track(2),
            create_track(3),
            create_track(4),
        ]);

        assert_eq!(queue.current().unwrap().id, 2);
    }

    #[test]
    fn replace_tracks_clears_current_when_track_disappears() {
        let mut queue = create_queue();

        queue.set_current(1);
        queue.replace_tracks([create_track(4), create_track(5)]);

        assert!(queue.current().is_none());
    }
}
