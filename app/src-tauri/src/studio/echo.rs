use aec3::{nodes::audio::AudioFormat, pipelines::linear};
use anyhow::{ensure, Result};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use voiceready_core::audio::FRAME;

#[derive(Clone, Default)]
pub(super) struct Playback(Arc<Mutex<VecDeque<(Instant, [i16; FRAME])>>>);

impl Playback {
    pub fn push(&self, samples: &[i16]) {
        let mut queue = self.0.lock().unwrap();
        if queue.len() == 5 { queue.pop_front(); }
        queue.push_back((Instant::now(), samples.try_into().unwrap()));
    }
}

pub(super) struct Filter {
    playback: Playback,
    pipeline: linear::LinearPipeline,
    last: Instant,
}

impl Filter {
    pub fn new(playback: Playback) -> Result<Self> {
        let format = AudioFormat::ten_ms(16000, 1);
        let pipeline = linear::builder(format, format)
            .enable_gain_controller2(false)
            .enable_noise_suppression(false)
            .enable_post_filter(false)
            .build()?;
        Ok(Self { playback, pipeline, last: Instant::now() })
    }

    pub fn process(&mut self, mic: &mut [i16]) -> Result<()> {
        if self.last.elapsed() > Duration::from_millis(100) {
            self.pipeline.reset_aec3()?;
            self.playback.0.lock().unwrap().clear();
        }
        self.last = Instant::now();
        let render = {
            let mut queue = self.playback.0.lock().unwrap();
            while queue.front().is_some_and(|(time, _)| time.elapsed() > Duration::from_millis(80)) {
                queue.pop_front();
            }
            queue.pop_front().map(|(_, samples)| samples).unwrap_or([0; FRAME])
        };
        for (input, reference) in mic.chunks_exact_mut(160).zip(render.chunks_exact(160)) {
            let mut far = [0.0; 160];
            let mut near = [0.0; 160];
            let mut output = [0.0; 160];
            for index in 0..160 {
                far[index] = reference[index] as f32 / 32768.0;
                near[index] = input[index] as f32 / 32768.0;
            }
            self.pipeline.handle_render_frame(&far)?;
            ensure!(self.pipeline.process_capture_frame(&near, &mut output)?, "回声消除未产生音频");
            for (sample, value) in input.iter_mut().zip(output) { *sample = (value * 32768.0) as i16; }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires VOICEREADY_FIXTURE with wtoffline and speech.wav"]
    fn offline_speech_is_not_transcribed_twice() -> Result<()> {
        use voiceready_core::Engine;
        let root = std::path::PathBuf::from(std::env::var("VOICEREADY_FIXTURE")?);
        let engine = voiceready_wtlocal::LocalEngine { dir: root.join("wtoffline") };
        let mut audio = Vec::new();
        crate::media::decode(&root.join("speech.wav"), |frame, _| { audio.push(frame); true })?;
        for (enabled, local) in [(false, false), (true, false), (true, true)] {
            let playback = Playback::default();
            let mut filter = Filter::new(playback.clone())?;
            let mut delay = VecDeque::from(vec![0i16; 743]);
            let (sender, receiver) = tokio::sync::mpsc::unbounded_channel();
            for (index, render) in audio.iter().enumerate() {
                playback.push(render);
                let mut mic = Vec::with_capacity(FRAME);
                for (offset, sample) in render.iter().enumerate() {
                    delay.push_back(*sample);
                    let echo = delay.pop_front().unwrap() / 3 + delay[650] / 10;
                    let speech = if local { audio[(index + audio.len()/2) % audio.len()][offset] / 2 } else { 0 };
                    mic.push(echo + speech);
                }
                if enabled { filter.process(&mut mic)?; }
                sender.send(mic)?;
            }
            drop(sender);
            let text = tauri::async_runtime::block_on(engine.run(receiver, Box::new(|_| {})))?;
            println!("AEC {enabled}, local speech {local}: {text}");
            if enabled && !local { assert!(text.trim().is_empty()); }
            else { assert!(text.contains("大家好") && text.contains("会议记录")); }
        }
        Ok(())
    }

    #[test]
    fn removes_delayed_playback_without_muting_local_speech() -> Result<()> {
        let playback = Playback::default();
        let mut filter = Filter::new(playback.clone())?;
        let mut delay = VecDeque::from(vec![0i16; 743]);
        let mut seed = 37u32;
        let mut energy = [0.0f64; 3];
        for frame in 0..300 {
            let mut render = [0; FRAME];
            let mut mic = [0; FRAME];
            for index in 0..FRAME {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                if frame < 200 { render[index] = (seed >> 16) as i16 / 3; }
                delay.push_back(render[index]);
                mic[index] = delay.pop_front().unwrap() / 3;
                if frame >= 100 {
                    mic[index] += (8000.0 * ((frame * FRAME + index) as f32 * 0.12).sin()) as i16;
                }
            }
            playback.push(&render);
            filter.process(&mut mic)?;
            if frame % 100 >= 50 {
                energy[frame / 100] += mic.iter().map(|sample| (*sample as f64).powi(2)).sum::<f64>();
            }
        }
        let rms = energy.map(|sum| (sum / (50 * FRAME) as f64).sqrt());
        println!("Echo only, simultaneous, local only: {rms:?}");
        assert!(rms[0] < 300.0 && rms[1] > 1500.0 && rms[2] > 3000.0);
        Ok(())
    }
}
