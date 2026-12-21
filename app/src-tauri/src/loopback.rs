use anyhow::{ensure, Result};
use serde_json::{json, Value};
use std::time::{Duration, Instant};
use voiceready_core::audio::Framer;
use wasapi::{AudioClient, DeviceEnumerator, Direction, SampleType, StreamMode, WaveFormat};
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS};

fn processes() -> Vec<(u32, String)> {
    let mut entries = Vec::new();
    unsafe {
        let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return entries };
        let mut entry = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut result = Process32FirstW(snapshot, &mut entry);
        while result.is_ok() {
            let end = entry.szExeFile.iter().position(|unit| *unit == 0).unwrap_or(entry.szExeFile.len());
            entries.push((entry.th32ProcessID, String::from_utf16_lossy(&entry.szExeFile[..end])));
            result = Process32NextW(snapshot, &mut entry);
        }
        let _ = CloseHandle(snapshot);
    }
    entries
}

pub fn default_output() -> Result<String> {
    wasapi::initialize_mta().ok()?;
    let result = (|| -> Result<String> { Ok(DeviceEnumerator::new()?.get_default_device(Direction::Render)?.get_id()?) })();
    unsafe { wasapi::deinitialize(); }
    result
}

pub fn sources() -> Result<Value> {
    wasapi::initialize_mta().ok()?;
    let result = enumerate();
    unsafe { wasapi::deinitialize(); }
    result
}

fn enumerate() -> Result<Value> {
    let enumerator = DeviceEnumerator::new()?;
    let mut outputs = Vec::new();
    let mut sessions = Vec::new();
    for device in (&enumerator.get_device_collection(Direction::Render)?).into_iter().flatten() {
        outputs.push(json!({"id": device.get_id()?, "name": device.get_friendlyname()?}));
        if let Ok(list) = device.get_iaudiosessionmanager().and_then(|manager| manager.get_audiosessionenumerator()) {
            for session in (&list).into_iter().flatten() {
                if let Ok(pid) = session.get_process_id() { sessions.push(pid); }
            }
        }
    }
    let mut apps = processes();
    apps.retain(|(pid, _)| *pid > 4 && *pid != std::process::id());
    apps.sort_by_key(|(pid, name)| (!sessions.contains(pid), name.to_lowercase()));
    let version = windows_version::OsVersion::current().build;
    Ok(json!({"outputs":outputs,"apps":apps,"sessions":sessions,"process":version >= 20348}))
}

pub fn capture(output: &str, process: Option<(u32, &str)>, mut frame: impl FnMut(Vec<i16>) -> bool, running: impl Fn() -> bool) -> Result<()> {
    wasapi::initialize_mta().ok()?;
    let enumerator = DeviceEnumerator::new()?;
    let mut id = String::new();
    let mut client = if let Some((pid, name)) = process {
        ensure!(windows_version::OsVersion::current().build >= 20348, "当前 Windows 不支持指定应用采集");
        ensure!(pid > 4 && processes().iter().any(|entry| entry.0 == pid && entry.1 == name), "目标应用已退出，请重新选择");
        AudioClient::new_application_loopback_client(pid, true)?
    } else {
        let device = if output.is_empty() { enumerator.get_default_device(Direction::Render)? } else { enumerator.get_device(output)? };
        ensure!(device.get_direction() == Direction::Render, "请选择播放设备");
        id = device.get_id()?;
        device.get_iaudioclient()?
    };
    let format = WaveFormat::new(32, 32, SampleType::Float, 48000, 2, None);
    client.initialize_client(&format, Direction::Capture, StreamMode::EventsShared { autoconvert: true, buffer_duration_hns: 0 }, None)?;
    let event = client.set_get_eventhandle()?;
    let reader = client.get_audiocaptureclient()?;
    let mut framer = Framer::new(48000)?;
    let mut buffer = Vec::new();
    let mut checked = Instant::now();
    client.start_stream()?;
    while running() {
        let _ = event.wait_for_event(50);
        if checked.elapsed() >= Duration::from_secs(2) {
            if let Some((pid, name)) = process {
                ensure!(processes().iter().any(|entry| entry.0 == pid && entry.1 == name), "目标应用已退出");
            } else if output.is_empty() {
                ensure!(enumerator.get_default_device(Direction::Render)?.get_id()? == id, "默认播放设备已切换");
            }
            checked = Instant::now();
        }
        while let Some(count) = reader.get_next_packet_size()?.filter(|count| *count > 0) {
            buffer.resize(count as usize * 8, 0);
            let (size, _) = reader.read_from_device(&mut buffer)?;
            let mono: Vec<_> = buffer[..size as usize * 8].chunks_exact(8).map(|pair| {
                (f32::from_le_bytes(pair[..4].try_into().unwrap()) + f32::from_le_bytes(pair[4..].try_into().unwrap())) * 0.5
            }).collect();
            for samples in framer.push(&mono) {
                if !frame(samples) { return Ok(()); }
            }
        }
    }
    client.stop_stream()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalid_process_never_falls_back_to_system_audio() {
        assert!(capture("",Some((0,"")), |_| panic!(), || false).is_err());
    }

    #[test]
    #[ignore = "requires Windows audio service and an output device"]
    fn initialize_endpoints() -> Result<()> {
        let list = sources()?;
        ensure!(!list["outputs"].as_array().unwrap().is_empty(), "未找到播放设备");
        capture("",None, |_| panic!(), || false)?;
        if list["process"] == true {
            let pid = std::process::id();
            let (_, name) = processes().into_iter().find(|entry| entry.0 == pid).unwrap();
            capture("",Some((pid,&name)), |_| panic!(), || false)?;
        }
        Ok(())
    }

    #[test]
    #[ignore = "plays a short low-volume tone through the default output"]
    fn process_audio_round_trip() -> Result<()> {
        wasapi::initialize_mta().ok()?;
        let pid = std::process::id();
        let (_, name) = processes().into_iter().find(|entry| entry.0 == pid).unwrap();
        let started = Instant::now();
        let player = std::thread::spawn(|| -> Result<()> {
            wasapi::initialize_mta().ok()?;
            let mut output = DeviceEnumerator::new()?.get_default_device(Direction::Render)?.get_iaudioclient()?;
            let format = WaveFormat::new(32,32,SampleType::Float,48000,2,None);
            output.initialize_client(&format,Direction::Render,StreamMode::EventsShared { autoconvert:true,buffer_duration_hns:200000 },None)?;
            let event = output.set_get_eventhandle()?;
            let renderer = output.get_audiorenderclient()?;
            std::thread::sleep(Duration::from_millis(200));
            output.start_stream()?;
            let mut position = 0;
            while position < 19200 {
                event.wait_for_event(500)?;
                let count = output.get_available_space_in_frames()?;
                let mut samples = Vec::new();
                for _ in 0..count {
                    let value = (position as f32 * std::f32::consts::TAU / 96.0).sin() * 0.025;
                    samples.extend_from_slice(&value.to_le_bytes());
                    samples.extend_from_slice(&value.to_le_bytes());
                    position += 1;
                }
                if count > 0 { renderer.write_to_device(&samples,None)?; }
            }
            output.stop_stream()?;
            Ok(())
        });
        let mut heard = 0;
        capture("",Some((pid,&name)),|frame| {
            assert_eq!(frame.len(),320);
            if frame.iter().any(|sample| sample.unsigned_abs() > 150) { heard += 1; }
            heard < 4
        },|| started.elapsed() < Duration::from_secs(3))?;
        player.join().unwrap()?;
        ensure!(heard >= 4,"未采集到进程测试音频");
        Ok(())
    }
}
