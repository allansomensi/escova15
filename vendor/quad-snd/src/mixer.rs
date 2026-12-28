use crate::{AudioContext, PlaySoundParams};

use std::cell::Cell;
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::mpsc;

enum AudioMessage {
    AddSound(u32, Arc<[f32]>),
    Play(u32, u32, bool, f32),
    Stop(u32),
    StopAll(u32),
    SetVolume(u32, f32),
    SetVolumeAll(u32, f32),
    Delete(u32),
}

#[derive(Debug)]
pub struct SoundState {
    sound_id: u32,
    play_id: u32,
    sample: usize,
    data: Arc<[f32]>,
    looped: bool,
    volume: f32,
}

impl SoundState {
    fn get_samples(&mut self, n: usize) -> &[f32] {
        let data = &self.data[self.sample..];

        self.sample += n;

        match data.get(..n) {
            Some(data) => data,
            None => data,
        }
    }

    fn rewind(&mut self) {
        self.sample = 0;
    }
}

pub struct Mixer {
    rx: mpsc::Receiver<AudioMessage>,
    sounds: HashMap<u32, Arc<[f32]>>,
    mixer_state: Vec<SoundState>,
    /// Sounds asked to play before they were decoded (their data is still empty).
    waiting: Vec<SoundState>,
    /// Sounds deleted before they were decoded.
    gone: Vec<u32>,
}

/// Bytes past which a sound is decoded on another thread.
const LONG: usize = 1 << 19;

pub struct MixerBuilder {
    rx: mpsc::Receiver<AudioMessage>,
}

pub struct MixerControl {
    tx: mpsc::Sender<AudioMessage>,
    sound_id: Cell<u32>,
    play_id: Cell<u32>,
}

pub struct Playback {
    play_id: u32,
}

impl Playback {
    pub fn stop(self, ctx: &AudioContext) {
        ctx.mixer_ctrl.send(AudioMessage::Stop(self.play_id));
    }

    pub fn set_volume(&self, ctx: &AudioContext, volume: f32) {
        ctx.mixer_ctrl
            .send(AudioMessage::SetVolume(self.play_id, volume));
    }
}

impl MixerControl {
    pub fn load(&self, data: &[u8]) -> u32 {
        let sound_id = self.sound_id.get();

        // A long sound (music) takes longer to decode than a frame lasts: another thread
        // does it, and what is played meanwhile starts when it is ready.
        if data.len() > LONG {
            let (data, tx) = (data.to_vec(), self.tx.clone());
            std::thread::spawn(move || {
                let samples = load_samples_from_file(&data).unwrap();
                let _ = tx.send(AudioMessage::AddSound(sound_id, samples.into()));
            });
        } else {
            let samples = load_samples_from_file(data).unwrap();
            self.send(AudioMessage::AddSound(sound_id, samples.into()));
        }
        self.sound_id.set(sound_id + 1);

        sound_id
    }

    pub fn play(&self, sound_id: u32, params: PlaySoundParams) -> Playback {
        let play_id = self.play_id.get();

        self.send(AudioMessage::Play(
            sound_id,
            play_id,
            params.looped,
            params.volume,
        ));

        self.play_id.set(play_id + 1);

        Playback { play_id }
    }

    pub fn stop(&self, play_id: u32) {
        self.send(AudioMessage::Stop(play_id));
    }

    pub fn stop_all(&self, sound_id: u32) {
        self.send(AudioMessage::StopAll(sound_id));
    }

    pub fn set_volume_all(&self, sound_id: u32, volume: f32) {
        self.send(AudioMessage::SetVolumeAll(sound_id, volume));
    }

    pub fn delete(&self, sound_id: u32) {
        self.send(AudioMessage::Delete(sound_id));
    }

    fn send(&self, message: AudioMessage) {
        self.tx
            .send(message)
            .unwrap_or_else(|_| println!("Audio thread died"))
    }
}

impl MixerBuilder {
    pub fn build(self) -> Mixer {
        Mixer {
            rx: self.rx,
            sounds: HashMap::new(),
            mixer_state: vec![],
            waiting: vec![],
            gone: vec![],
        }
    }
}

impl Mixer {
    pub fn new() -> (MixerBuilder, MixerControl) {
        let (tx, rx) = mpsc::channel();

        (
            MixerBuilder { rx },
            MixerControl {
                tx,
                sound_id: Cell::new(0),
                play_id: Cell::new(0),
            },
        )
    }

    pub fn fill_audio_buffer(&mut self, buffer: &mut [f32], frames: usize) {
        while let Ok(message) = self.rx.try_recv() {
            match message {
                AudioMessage::AddSound(id, data) => {
                    if let Some(i) = self.gone.iter().position(|g| *g == id) {
                        self.gone.swap_remove(i);
                        continue;
                    }
                    for i in (0..self.waiting.len()).rev() {
                        if self.waiting[i].sound_id == id {
                            let mut sound = self.waiting.swap_remove(i);
                            sound.data = data.clone();
                            self.mixer_state.push(sound);
                        }
                    }
                    self.sounds.insert(id, data);
                }
                AudioMessage::Play(sound_id, play_id, looped, volume) => {
                    let data = self.sounds.get(&sound_id).cloned();
                    let list = if data.is_some() { &mut self.mixer_state } else { &mut self.waiting };
                    list.push(SoundState {
                        sound_id,
                        play_id,
                        sample: 0,
                        data: data.unwrap_or_else(|| Arc::from([])),
                        looped,
                        volume,
                    });
                }
                AudioMessage::Stop(play_id) => {
                    self.mixer_state.retain(|s| s.play_id != play_id);
                    self.waiting.retain(|s| s.play_id != play_id);
                }
                AudioMessage::StopAll(sound_id) => {
                    self.mixer_state.retain(|s| s.sound_id != sound_id);
                    self.waiting.retain(|s| s.sound_id != sound_id);
                }
                AudioMessage::SetVolume(play_id, volume) => {
                    if let Some(sound) = self
                        .mixer_state
                        .iter_mut()
                        .chain(&mut self.waiting)
                        .find(|s| s.play_id == play_id)
                    {
                        sound.volume = volume;
                    }
                }
                AudioMessage::SetVolumeAll(sound_id, volume) => {
                    for sound in self
                        .mixer_state
                        .iter_mut()
                        .chain(&mut self.waiting)
                        .filter(|s| s.sound_id == sound_id)
                    {
                        sound.volume = volume;
                    }
                }
                AudioMessage::Delete(sound_id) => {
                    self.mixer_state.retain(|s| s.sound_id != sound_id);
                    self.waiting.retain(|s| s.sound_id != sound_id);
                    if self.sounds.remove(&sound_id).is_none() {
                        self.gone.push(sound_id);
                    }
                }
            }
        }

        // zeroize the buffer
        buffer.fill(0.0);

        // Note: Doing manual iteration so we can remove sounds that finished playing
        let mut i = 0;

        while let Some(sound) = self.mixer_state.get_mut(i) {
            let volume = sound.volume;
            let mut remainder = buffer.len();

            loop {
                let samples = sound.get_samples(remainder);

                for (b, s) in buffer.iter_mut().zip(samples) {
                    *b += s * volume;
                }

                remainder -= samples.len();

                if remainder > 0 && sound.looped {
                    sound.rewind();
                    continue;
                }

                break;
            }

            if remainder > 0 {
                self.mixer_state.swap_remove(i);
            } else {
                i += 1;
            }
        }
    }
}

/// Parse ogg/wav/etc and get  resampled to 44100, 2 channel data
pub fn load_samples_from_file(bytes: &[u8]) -> Result<Vec<f32>, ()> {
    let mut audio_stream = {
        let file = std::io::Cursor::new(bytes);
        audrey::Reader::new(file).unwrap()
    };

    let description = audio_stream.description();
    let channels_count = description.channel_count();
    assert!(channels_count == 1 || channels_count == 2);

    let mut frames: Vec<f32> = Vec::with_capacity(4096);
    let mut samples_iterator = audio_stream
        .samples::<f32>()
        .map(std::result::Result::unwrap);

    // audrey's frame docs: "TODO: Should consider changing this behaviour to check the audio file's actual number of channels and automatically convert to F's number of channels while reading".
    // lets fix this TODO here
    if channels_count == 1 {
        frames.extend(samples_iterator.flat_map(|sample| [sample, sample]));
    } else if channels_count == 2 {
        frames.extend(samples_iterator);
    }

    let sample_rate = description.sample_rate();

    // stupid nearest-neighbor resampler
    if sample_rate != 44100 {
        let mut new_length = ((44100 as f32 / sample_rate as f32) * frames.len() as f32) as usize;

        // `new_length` must be an even number
        new_length -= new_length % 2;

        let mut resampled = vec![0.0; new_length];

        for (n, sample) in resampled.chunks_exact_mut(2).enumerate() {
            let ix = 2 * ((n as f32 / new_length as f32) * frames.len() as f32) as usize;
            sample[0] = frames[ix];
            sample[1] = frames[ix + 1];
        }
        return Ok(resampled);
    }

    Ok(frames)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A second of a square wave, stereo, 16 bits.
    fn wav(seconds: usize) -> Vec<u8> {
        let frames = 44100 * seconds;
        let bytes = (frames * 4) as u32;
        let mut w = b"RIFF".to_vec();
        w.extend((36 + bytes).to_le_bytes());
        w.extend(b"WAVEfmt ");
        w.extend(16u32.to_le_bytes());
        w.extend(1u16.to_le_bytes());
        w.extend(2u16.to_le_bytes());
        w.extend(44100u32.to_le_bytes());
        w.extend((44100u32 * 4).to_le_bytes());
        w.extend(4u16.to_le_bytes());
        w.extend(16u16.to_le_bytes());
        w.extend(b"data");
        w.extend(bytes.to_le_bytes());
        w.extend(std::iter::repeat(8192i16.to_le_bytes()).take(frames * 2).flatten());
        w
    }

    fn params(volume: f32) -> PlaySoundParams {
        PlaySoundParams { looped: true, volume }
    }

    /// Mixes until something is heard, or gives up.
    fn heard(m: &mut Mixer) -> f32 {
        let mut buffer = [0.0; 64];
        for _ in 0..200 {
            m.fill_audio_buffer(&mut buffer, 32);
            if buffer[0] != 0.0 {
                return buffer[0];
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        0.0
    }

    #[test]
    fn a_long_sound_plays_once_it_is_decoded() {
        let (builder, control) = Mixer::new();
        let mut m = builder.build();
        let id = control.load(&wav(4));
        control.play(id, params(0.0));
        control.set_volume_all(id, 1.0);
        assert!((heard(&mut m) - 0.25).abs() < 0.01);
        control.stop_all(id);
        let mut buffer = [1.0; 64];
        m.fill_audio_buffer(&mut buffer, 32);
        assert_eq!(buffer, [0.0; 64]);
    }

    #[test]
    fn a_long_sound_stopped_or_deleted_while_decoding_is_never_heard() {
        let (builder, control) = Mixer::new();
        let mut m = builder.build();
        // (sent by hand: the decoding always ends after what is asked here)
        let sound = |id| AudioMessage::AddSound(id, vec![0.5; 128].into());
        control.play(7, params(1.0));
        control.stop_all(7);
        control.play(8, params(1.0));
        control.delete(8);
        control.send(sound(7));
        control.send(sound(8));
        let mut buffer = [1.0; 64];
        m.fill_audio_buffer(&mut buffer, 32);
        assert_eq!(buffer, [0.0; 64]);
        assert!(m.sounds.contains_key(&7) && !m.sounds.contains_key(&8));
        assert!(m.waiting.is_empty() && m.gone.is_empty());
    }
}
