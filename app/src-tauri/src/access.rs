use crate::settings::{Channel, Settings};
use anyhow::{ensure, Result};
use serde_json::{json, Value};
use std::sync::{LazyLock, Mutex};
use tauri::{AppHandle, Emitter};
use voiceready_core::util::data_file;

#[derive(Default)]
struct Access {
    period: Option<&'static str>,
    pending: bool,
}

impl Access {
    fn load(raw: &[u8]) -> Self {
        let saved = serde_json::from_slice::<Value>(raw).ok() == Some(json!({"cloudUpload":true}));
        Self { period: saved.then_some("saved"), pending: false }
    }

    fn permits(&mut self, channels: &[Channel]) -> bool {
        if channels.iter().all(|channel| matches!(channel, Channel::Offline | Channel::WetypeOffline)) { return true; }
        match self.period {
            Some("once") => { self.period = None; true }
            Some(_) => true,
            None => { self.pending = true; false }
        }
    }
}

static ACCESS: LazyLock<Mutex<Access>> = LazyLock::new(|| {
    Mutex::new(Access::load(&std::fs::read(data_file("cloud-access.json")).unwrap_or_default()))
});

pub fn resolve_input(settings: &mut Settings) -> Result<()> {
    if settings.input_source == "mic" {
        settings.mic = voiceready_core::audio::resolve_microphone(&settings.mic)?;
    }
    #[cfg(windows)]
    if settings.input_source == "system" && settings.playback.is_empty() {
        settings.playback = crate::loopback::default_output()?;
    }
    if settings.input_source == "app" {
        ensure!(settings.input_pid > 4 && !settings.input_process.is_empty(), "请先选择目标应用");
    }
    Ok(())
}

pub fn allowed(app: &AppHandle, channels: &[Channel]) -> bool {
    let mut access = ACCESS.lock().unwrap();
    let previous = access.period;
    let allowed = access.permits(channels);
    if access.period != previous {
        drop(access);
        let _ = app.emit_to("main", "access-changed", ());
    }
    allowed
}

pub fn manage(action: &str, args: Value) -> Result<Value> {
    let mut access = ACCESS.lock().unwrap();
    match action {
        "request-access" => access.pending = access.period.is_none(),
        "grant" => {
            ensure!(access.pending, "请重新确认云端音频上传授权");
            access.period = Some(match args["period"].as_str() {
                Some("once") => "once",
                Some("runtime") => "runtime",
                Some("saved") => {
                    std::fs::write(data_file("cloud-access.json"), serde_json::to_vec_pretty(&json!({"cloudUpload":true}))?)?;
                    "saved"
                }
                _ => anyhow::bail!("请选择授权时长"),
            });
            access.pending = false;
        }
        "revoke" => {
            if access.period == Some("saved") { std::fs::remove_file(data_file("cloud-access.json"))?; }
            *access = Access::default();
        }
        "dismiss" => access.pending = false,
        _ => {}
    }
    Ok(json!({"pending":access.pending,"period":access.period}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn global_upload_covers_different_providers_and_comparison() {
        for period in ["runtime", "saved"] {
            let mut access = Access { period: Some(period), pending: false };
            assert!(access.permits(&[Channel::Doubao]));
            assert!(access.permits(&[Channel::Wetype]));
            assert!(access.permits(&Channel::engines()));
            assert_eq!(access.period, Some(period));
        }
    }

    #[test]
    fn offline_never_consumes_the_next_cloud_task() {
        let mut access = Access { period: Some("once"), pending: false };
        assert!(access.permits(&[Channel::Offline, Channel::WetypeOffline]));
        assert!(access.permits(&[Channel::Offline, Channel::Wetype, Channel::Doubao]));
        assert!(!access.permits(&[Channel::Doubao]));
        assert!(access.pending);
    }

    #[test]
    fn only_explicit_global_consent_survives_restart() {
        assert_eq!(Access::load(br#"{"cloudUpload":true}"#).period, Some("saved"));
        for raw in [r#"[{"module":"语音输入","channels":["豆包"]}]"#, "[]", "invalid", r#"{"cloudUpload":false}"#] {
            assert_eq!(Access::load(raw.as_bytes()).period, None);
        }
    }
}
