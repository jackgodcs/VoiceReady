use anyhow::{bail, ensure, Result};
use ogg::writing::{PacketWriteEndInfo, PacketWriter};
use std::fs::File;
use std::io::{BufWriter, ErrorKind};
use std::path::Path;
use symphonia::core::{audio::SampleBuffer, codecs::{CODEC_TYPE_NULL, CODEC_TYPE_OPUS}, errors::Error, io::MediaSourceStream, probe::Hint};
use voiceready_core::{audio::Framer, opus::{Opus, AUDIO}};

pub struct Recording {
    encoder: Opus,
    writer: PacketWriter<'static, BufWriter<File>>,
    position: u64,
    last: Option<Vec<u8>>,
}

impl Recording {
    pub fn new(path: &Path) -> Result<Self> {
        let mut writer = PacketWriter::new(BufWriter::new(File::create_new(path)?));
        writer.write_packet(b"OpusHead\x01\x01\0\0\x80\x3e\0\0\0\0\0".to_vec(), 1, PacketWriteEndInfo::EndPage, 0)?;
        writer.write_packet(b"OpusTags\x0a\0\0\0VoiceReady\0\0\0\0".to_vec(), 1, PacketWriteEndInfo::EndPage, 0)?;
        Ok(Self { encoder: Opus::new(AUDIO, 32000, 5)?, writer, position: 0, last: None })
    }

    pub fn push(&mut self, samples: &[i16], at: u64) -> Result<()> {
        while self.position / 48 + 20 <= at { self.packet(&[0; 320])?; }
        self.packet(samples)
    }

    fn packet(&mut self, samples: &[i16]) -> Result<()> {
        if let Some(previous) = self.last.replace(self.encoder.encode(samples)?) {
            let end = if self.position % 48000 == 0 { PacketWriteEndInfo::EndPage } else { PacketWriteEndInfo::NormalPacket };
            self.writer.write_packet(previous, 1, end, self.position)?;
        }
        self.position += 960;
        Ok(())
    }

    pub fn finish(mut self) -> Result<()> {
        if let Some(last) = self.last.take() {
            self.writer.write_packet(last, 1, PacketWriteEndInfo::EndStream, self.position)?;
        }
        std::io::Write::flush(&mut self.writer.into_inner())?;
        Ok(())
    }
}

struct Decoder(*mut audiopus_sys::OpusDecoder);

impl Drop for Decoder {
    fn drop(&mut self) { unsafe { audiopus_sys::opus_decoder_destroy(self.0) } }
}

pub fn decode(path: &Path, mut send: impl FnMut(Vec<i16>, u64) -> bool) -> Result<()> {
    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|value| value.to_str()) { hint.with_extension(ext); }
    let stream = MediaSourceStream::new(Box::new(File::open(path)?), Default::default());
    let mut format = symphonia::default::get_probe().format(&hint, stream, &Default::default(), &Default::default())?.format;
    let track = format.tracks().iter().find(|track| track.codec_params.codec != CODEC_TYPE_NULL && (track.codec_params.codec == CODEC_TYPE_OPUS || symphonia::default::get_codecs().get_codec(track.codec_params.codec).is_some())).ok_or_else(|| anyhow::anyhow!("未找到支持的音轨"))?;
    let id = track.id;
    let params = &track.codec_params;
    let duration = params.time_base.zip(params.n_frames).map(|(base, frames)| {
        let time = base.calc_time(frames);
        time.seconds * 1000 + (time.frac * 1000.0) as u64
    }).unwrap_or_default();
    let mut decoder = if params.codec == CODEC_TYPE_OPUS { None } else { Some(symphonia::default::get_codecs().make(params, &Default::default())?) };
    let opus = if decoder.is_none() {
        let mut error = 0;
        let raw = unsafe { audiopus_sys::opus_decoder_create(16000, 1, &mut error) };
        ensure!(!raw.is_null(), "Opus 解码器初始化失败：{error}");
        Some(Decoder(raw))
    } else { None };
    let rate = if opus.is_some() { 16000 } else { params.sample_rate.unwrap_or(48000) };
    let mut framer = Framer::new(rate)?;
    let mut seen = false;
    loop {
        let packet = match format.next_packet() {
            Ok(packet) => packet,
            Err(Error::IoError(error)) if error.kind() == ErrorKind::UnexpectedEof => break,
            Err(error) => return Err(error.into()),
        };
        if packet.track_id() != id { continue; }
        let mono: Vec<f32> = if let Some(opus) = &opus {
            let mut pcm = [0f32; 1920];
            let count = unsafe { audiopus_sys::opus_decode_float(opus.0, packet.data.as_ptr(), packet.data.len() as i32, pcm.as_mut_ptr(), 1920, 0) };
            ensure!(count >= 0, "Opus 音频包损坏：{count}");
            pcm[..count as usize].to_vec()
        } else {
            let audio = decoder.as_mut().unwrap().decode(&packet)?;
            let spec = *audio.spec();
            if !seen && spec.rate != rate { framer = Framer::new(spec.rate)?; }
            let mut samples = SampleBuffer::<f32>::new(audio.capacity() as u64, spec);
            samples.copy_interleaved_ref(audio);
            samples.samples().chunks_exact(spec.channels.count()).map(|channels| channels.iter().sum::<f32>() / channels.len() as f32).collect()
        };
        seen |= !mono.is_empty();
        for frame in framer.push(&mono) {
            if !send(frame, duration) { return Ok(()); }
        }
    }
    if !seen { bail!("音轨没有可解码的数据"); }
    if rate != 16000 {
        for frame in framer.push(&vec![0.0; (rate / 50) as usize]) {
            if !send(frame, duration) { return Ok(()); }
        }
    }
    if let Some(frame) = framer.flush() { send(frame, duration); }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opus_recording_preserves_silent_gaps() -> Result<()> {
        let path = std::env::temp_dir().join(format!("voice-ready-{}.opus", voiceready_core::util::now_ms()));
        let mut recording = Recording::new(&path)?;
        recording.push(&[1000; 320], 0)?;
        recording.push(&[1000; 320], 1000)?;
        recording.finish()?;
        let mut count = 0;
        let result = decode(&path, |frame, _| { assert_eq!(frame.len(), 320); count += 1; true });
        std::fs::remove_file(path)?;
        result?;
        assert_eq!(count, 51);
        Ok(())
    }
}
