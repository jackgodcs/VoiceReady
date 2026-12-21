use crate::{controller, media, records, settings::Channel, AppState};
use anyhow::{anyhow, bail, ensure, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex, atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering::SeqCst}};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, Runtime, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};
use tokio::sync::mpsc;
use voiceready_core::{audio::{level, Recorder}, util::{data_file, now_ms}, Engine};
use voiceready_platform as platform;

mod echo;

static CURRENT: AtomicI64 = AtomicI64::new(0);
static STOP: AtomicBool = AtomicBool::new(false);
static PAUSED: AtomicBool = AtomicBool::new(false);
static DICTATING: AtomicBool = AtomicBool::new(false);
static INPUT_PAGE: AtomicBool = AtomicBool::new(false);
static INPUT_MIC: Mutex<Option<String>> = Mutex::new(None);
static TARGET: Mutex<Option<platform::FrontApp>> = Mutex::new(None);
static OUTPUT: Mutex<()> = Mutex::new(());
static KEY_ERROR: Mutex<String> = Mutex::new(String::new());
static MIC: Mutex<Option<(String, tokio::sync::broadcast::Sender<Vec<i16>>)>> = Mutex::new(None);
const ACTIONS: [&str; 4] = ["transcribe", "suspend", "captions", "studio"];

pub fn current() -> i64 { CURRENT.load(SeqCst) }
pub fn active() -> bool { current() != 0 }
pub fn input_preview(app: &AppHandle) -> bool {
    INPUT_PAGE.load(SeqCst) && app.get_webview_window("main").is_some_and(|window| window.is_focused().unwrap_or(false))
}
pub fn dictating(value: bool, mic: Option<String>) {
    *INPUT_MIC.lock().unwrap() = mic;
    DICTATING.store(value, SeqCst);
}

pub fn shared_mic(name: &str, tx: mpsc::UnboundedSender<controller::Msg>) -> Option<(tauri::async_runtime::JoinHandle<()>, voiceready_core::Audio)> {
    let mut input = MIC.lock().unwrap().as_ref().filter(|(device,_)| device == name)?.1.subscribe();
    let (sender,audio) = mpsc::unbounded_channel();
    let task = tauri::async_runtime::spawn(async move {
        while let Ok(frame) = input.recv().await {
            let _ = tx.send(controller::Msg::Level(level(&frame)));
            if sender.send(frame).is_err() { break; }
        }
    });
    Some((task,audio))
}

fn register(app: &AppHandle, keys: &[String]) -> Result<()> {
    let shortcuts = app.global_shortcut();
    ensure!(keys.len() == ACTIONS.len(), "快捷键数量不正确");
    let mut parsed = Vec::new();
    for (key, action) in keys.iter().zip(ACTIONS) {
        if key.is_empty() { continue; }
        let shortcut = key.parse::<Shortcut>()?;
        ensure!(!shortcut.mods.is_empty(), "请使用带修饰键的组合键");
        if let Some(tap) = app.state::<AppState>().settings.read().unwrap().tap_shortcut.as_ref() {
            ensure!(tap.title().parse::<Shortcut>().ok() != Some(shortcut),"与点按语音输入快捷键冲突：{key}");
        }
        ensure!(!parsed.iter().any(|(other,_)| *other == shortcut), "快捷键重复：{key}");
        parsed.push((shortcut, action));
    }
    shortcuts.unregister_all()?;
    let mut failures = Vec::new();
    for (shortcut, action) in parsed {
        if let Err(error) = shortcuts.on_shortcut(shortcut, move |app, _, event| {
            if event.state == ShortcutState::Pressed { show(app, action); }
        }) { failures.push(format!("快捷键 {shortcut} 注册失败：{error}")); }
    }
    ensure!(failures.is_empty(), "{}", failures.join("；"));
    Ok(())
}

fn keys() -> Vec<String> {
    std::fs::read(data_file("studio-keys.json")).ok().and_then(|raw| serde_json::from_slice(&raw).ok()).unwrap_or_else(|| ["R","S","L","T"].map(|key| format!("Ctrl+Alt+{key}")).to_vec())
}

pub fn setup(app: &AppHandle) {
    if let Err(error) = register(app, &keys()) { *KEY_ERROR.lock().unwrap() = error.to_string(); }
}

fn focus_studio(action: &str, active: bool, locked: bool) -> bool {
    matches!(action,"home" | "settings" | "history" | "studio" | "import" | "authorize" | "confirm-exit") || (action == "transcribe" && !active && !locked)
}

pub fn show<R: Runtime>(app: &AppHandle<R>, action: &str) {
    if let Some(window) = app.get_webview_window("main") {
        if focus_studio(action, active(), TARGET.lock().unwrap().is_some()) {
            let _ = window.unminimize();
            let _ = window.show();
            let _ = window.set_focus();
        }
        let _ = app.emit_to("main","studio-action", action);
        return;
    }
    let _ = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
        .initialization_script(format!("window.__action={};",json!(action)))
        .visible(!matches!(action,"captions" | "suspend")).title("VoiceReady").inner_size(1120.0,780.0).min_inner_size(800.0,580.0).center().build();
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all="camelCase")]
struct Options {
    channel: Channel,
    source: String,
    output: String,
    pid: u32,
    process: String,
    file: String,
    title: String,
    privacy: String,
    save_audio: bool,
    silence: u64,
    max_seconds: u64,
    max_chars: u64,
    days: u32,
    separator: String,
    punctuation: bool,
    #[serde(default)]
    mic: String,
    #[serde(skip)]
    playback: Option<echo::Playback>,
}

#[tauri::command]
pub async fn studio(app: AppHandle, action: String, args: Value) -> Result<Value,String> {
    handle(app,&action,args).await.map_err(|error| format!("{error:#}"))
}

async fn handle(app: AppHandle, action: &str, args: Value) -> Result<Value> {
    match action {
        "input-page" => INPUT_PAGE.store(args == true, SeqCst),
        "access" | "request-access" | "grant" | "revoke" | "dismiss" => return crate::access::manage(action,args),
        "latest" => return Ok(crate::records::latest()),
        "open" => show(&app,"studio"),
        "settings" => show(&app,"settings"),
        "status" => return Ok(json!({"id":current(),"paused":PAUSED.load(SeqCst),"inputPaused":app.state::<AppState>().hk.paused.load(SeqCst),"keys":keys(),"keyError":KEY_ERROR.lock().unwrap().clone(),"folder":records::directory()})),
        "keys" => {
            let value: Vec<String> = serde_json::from_value(args)?;
            if let Err(error) = register(&app,&value) {
                let _ = register(&app,&keys());
                return Err(error);
            }
            std::fs::write(data_file("studio-keys.json"),serde_json::to_vec_pretty(&value)?)?;
            KEY_ERROR.lock().unwrap().clear();
        }
        "sources" => {
            #[cfg(windows)]
            return tauri::async_runtime::spawn_blocking(crate::loopback::sources).await?;
            #[cfg(not(windows))]
            return Ok(json!({"outputs":[],"apps":[],"sessions":[],"process":false}));
        }
        "choose" => {
            let path = tauri::async_runtime::spawn_blocking(move || app.dialog().file().add_filter("音视频", &["mp3","wav","m4a","aac","flac","ogg","opus","mp4","mkv","mov","webm"]).blocking_pick_file()).await?;
            return Ok(json!(path.and_then(|path| path.into_path().ok())));
        }
        "target" => {
            *TARGET.lock().unwrap() = None;
            if args == true {
                #[cfg(not(windows))]
                bail!("锁定光标窗口仅支持 Windows");
                #[cfg(windows)]
                {
                    let session = current();
                    let started = Instant::now();
                    loop {
                        ensure!(started.elapsed() < Duration::from_secs(10), "未锁定窗口，请重试并点击其他程序的文本输入框");
                        tokio::time::sleep(Duration::from_millis(80)).await;
                        let Some(target) = platform::front_app().filter(|window| window.external()) else { continue };
                        tokio::time::sleep(Duration::from_millis(300)).await;
                        if platform::front_app() != Some(target) || platform::secure_input() { continue; }
                        let mut locked = TARGET.lock().unwrap();
                        ensure!(session == current() && (session == 0 || !STOP.load(SeqCst)), "任务已切换，请重新锁定窗口");
                        *locked = Some(target);
                        break;
                    }
                }
            }
        }
        "caption" => {
            if args["visible"] != true {
                if let Some(window) = app.get_webview_window("captions") { window.hide()?; }
            } else {
                let window = match app.get_webview_window("captions") {
                    Some(window) => window,
                    None => WebviewWindowBuilder::new(&app,"captions",WebviewUrl::App("index.html".into()))
                        .initialization_script("window.__VK_VIEW='captions';").title("VoiceReady 字幕").decorations(false).transparent(true)
                        .always_on_top(true).skip_taskbar(true).focused(false).focusable(false).inner_size(780.0,150.0).min_inner_size(320.0,72.0).center().build()?,
                };
                window.set_ignore_cursor_events(args["through"] == true)?;
                window.show()?;
            }
        }
        "pause" if active() => {
            PAUSED.store(args == true, SeqCst);
            if let Some(tray) = app.tray_by_id("main") { let _ = tray.set_tooltip(Some(if args == true { "VoiceReady · 转写已暂停" } else { "VoiceReady · 转写中" })); }
        }
        "stop" => STOP.store(true,SeqCst),
        "exit" if !active() => app.exit(0),
        "start" => {
            let mut options: Options = serde_json::from_value(args)?;
            ensure!((250..=3000).contains(&options.silence) && (5..=60).contains(&options.max_seconds) && (20..=300).contains(&options.max_chars),"请检查断句参数范围");
            ensure!(Channel::engines().contains(&options.channel) && crate::model_ready(options.channel),"所选识别引擎不可用，请先下载模型");
            let speakers = match options.source.as_str() {
                "mic" => vec!["mic"],
                "file" if std::path::Path::new(&options.file).is_file() => vec!["file"],
                "system" | "app" if cfg!(windows) => vec!["system"],
                "both" | "pair" if cfg!(windows) => vec!["mic","system"],
                _ => bail!("请选择有效的文件或当前平台支持的音频来源"),
            };
            if matches!(options.source.as_str(),"app" | "pair") { ensure!(options.pid > 4 && !options.process.is_empty(),"请先选择目标应用"); }
            if speakers.contains(&"mic") { options.mic = voiceready_core::audio::resolve_microphone(&options.mic)?; }
            #[cfg(windows)]
            if matches!(options.source.as_str(),"system"|"both") && options.output.is_empty() { options.output=crate::loopback::default_output()?; }
            ensure!(!active(),"已有转写任务");
            if !crate::access::allowed(&app,&[options.channel]) {
                show(&app,"authorize");
                bail!("请先确认云端授权");
            }
            let id = now_ms() as i64;
            ensure!(CURRENT.compare_exchange(0,id,SeqCst,SeqCst).is_ok(),"已有转写任务");
            STOP.store(false,SeqCst);
            PAUSED.store(false,SeqCst);
            let init = || -> Result<()> {
                let db = records::open()?;
                records::expire(&db,options.days)?;
                db.execute("INSERT INTO sessions(id,title,source) VALUES(?,?,?)",rusqlite::params![id,options.title,options.source])?;
                Ok(())
            };
            if let Err(error) = init() { CURRENT.store(0,SeqCst); return Err(error); }
            let target = *TARGET.lock().unwrap();
            if let Some(target) = target {
                if app.get_webview_window("main").is_some_and(|window| window.is_focused().unwrap_or(false)) {
                    target.activate();
                }
            }
            tauri::async_runtime::spawn(run(app,options,speakers,id));
            return Ok(json!(id));
        }
        _ => bail!("当前无法执行该操作"),
    }
    Ok(Value::Null)
}

fn notice<R: Runtime>(app: &AppHandle<R>, text: impl ToString) { let _ = app.emit_to("main","studio-error",text.to_string()); }

async fn run(app: AppHandle, mut options: Options, speakers: Vec<&'static str>, id: i64) {
    let started = Instant::now();
    if speakers.len() == 2 { options.playback = Some(Default::default()); }
    crate::ui::set_tray_active(&app,true);
    if let Some(tray) = app.tray_by_id("main") { let _ = tray.set_tooltip(Some("VoiceReady · 转写中")); }
    let mut tasks = tokio::task::JoinSet::new();
    for speaker in speakers {
        let app = app.clone();
        let options = options.clone();
        tasks.spawn(async move {
            if let Err(error) = track(&app,&options,id,speaker,started).await {
                notice(&app,format!("{}：{error:#}",label(speaker)));
                STOP.store(true,SeqCst);
            }
        });
    }
    while let Some(result) = tasks.join_next().await {
        if let Err(error) = result { STOP.store(true, SeqCst); notice(&app,error); }
    }
    if let Some(tray) = app.tray_by_id("main") { let _ = tray.set_tooltip(Some("VoiceReady")); }
    *TARGET.lock().unwrap() = None;
    PAUSED.store(false,SeqCst);
    if !options.save_audio {
        if let Ok(db) = records::open() {
            let _ = db.execute("DELETE FROM sessions WHERE id=?1 AND NOT EXISTS(SELECT 1 FROM lines WHERE session=?1)",[id]);
        }
    }
    CURRENT.store(0,SeqCst);
    crate::ui::set_tray_active(&app,DICTATING.load(SeqCst));
    let _ = app.emit_to("main","studio-done",id);
}

fn label(speaker: &str) -> &'static str {
    match speaker { "mic" => "麦克风", "system" => "电脑声音", _ => "文件" }
}

fn muted(speaker: &str, options: &Options) -> bool {
    PAUSED.load(SeqCst) || (speaker != "file" && DICTATING.load(SeqCst) && match options.privacy.as_str() {
        "all" => true,
        "none" => false,
        "smart" => speaker == "mic" && INPUT_MIC.lock().unwrap().as_ref() == Some(&options.mic),
        _ => speaker == "mic",
    })
}

type Packet = Result<(Vec<i16>,u64)>;

fn produce<R: Runtime>(app: AppHandle<R>, options: Options, speaker: &'static str, id: i64, sender: mpsc::Sender<Packet>) -> Result<()> {
    let running = || current() == id && !STOP.load(SeqCst) && !sender.is_closed();
    if speaker == "file" {
        return media::decode(std::path::Path::new(&options.file), |frame,total| running() && sender.blocking_send(Ok((frame,total))).is_ok());
    }
    let mut dropped = false;
    let mut send = |frame: Vec<i16>| {
        if !running() { return false; }
        if !muted(speaker,&options) {
            if speaker == "system" {
                if let Some(playback) = &options.playback { playback.push(&frame); }
            }
            if sender.try_send(Ok((frame,0))).is_err() {
                if !dropped { notice(&app,"处理速度不足，部分音频可能遗漏"); }
                dropped = true;
            } else { dropped = false; }
        }
        true
    };
    if speaker == "mic" {
        let mic = options.mic.clone();
        let (broadcast,_) = tokio::sync::broadcast::channel(100);
        let mut failures = 0;
        while running() || broadcast.receiver_count() > 0 {
            let opened = Recorder::start(Some(&mic), |_| {});
            if let Ok((_recorder,mut audio)) = opened {
                let mut filter = options.playback.clone().map(echo::Filter::new).transpose()?;
                *MIC.lock().unwrap() = Some((mic.clone(),broadcast.clone()));
                let mut last = Instant::now();
                while running() || broadcast.receiver_count() > 0 {
                    match audio.try_recv() {
                        Ok(mut frame) => {
                            if broadcast.receiver_count() > 0 { let _ = broadcast.send(frame.clone()); }
                            if running() && !muted(speaker,&options) {
                                if let Some(processor) = &mut filter {
                                    if let Err(error) = processor.process(&mut frame) {
                                        notice(&app,format!("回声消除异常，已恢复原始麦克风输入：{error}"));
                                        filter = None;
                                        continue;
                                    }
                                }
                                send(frame);
                            }
                            last = Instant::now();
                            failures = 0;
                        }
                        Err(mpsc::error::TryRecvError::Empty) if last.elapsed().as_secs() < 3 => std::thread::sleep(Duration::from_millis(5)),
                        Err(_) => break,
                    }
                }
                let mut shared = MIC.lock().unwrap();
                if shared.as_ref().is_some_and(|(_,stream)| stream.same_channel(&broadcast)) { *shared = None; }
            }
            if !running() { break; }
            failures += 1;
            ensure!(failures <= 3,"麦克风不可用，请检查权限和输入设备");
            notice(&app,"麦克风断开，正在尝试重连，期间可能遗漏音频");
            std::thread::sleep(Duration::from_millis(750));
        }
        return Ok(());
    }
    #[cfg(windows)]
    {
        let process = matches!(options.source.as_str(),"app" | "pair").then_some((options.pid,options.process.as_str()));
        for attempt in 0..3 {
            match crate::loopback::capture(&options.output,process,&mut send,running) {
                Ok(()) => return Ok(()),
                Err(error) if process.is_none() && attempt < 2 && running() => {
                    notice(&app,format!("{error}，正在重新连接播放设备，可能遗漏音频"));
                    std::thread::sleep(Duration::from_secs(1));
                }
                Err(error) => return Err(error),
            }
        }
    }
    Ok(())
}

struct Segment {
    start: u64,
    sender: mpsc::UnboundedSender<Vec<i16>>,
    frames: Vec<Vec<i16>>,
    chars: Arc<AtomicU64>,
    punctuation: Arc<AtomicBool>,
    task: tokio::task::JoinHandle<Result<String>>,
}

struct Track<'a, R: Runtime> {
    app: &'a AppHandle<R>,
    options: &'a Options,
    speaker: &'static str,
    id: i64,
    engine: Arc<dyn Engine>,
}

impl<R: Runtime> Track<'_,R> {
    fn begin(&self, start: u64) -> Segment {
        let (sender, audio) = mpsc::unbounded_channel();
        let engine = self.engine.clone();
        let app = self.app.clone();
        let (speaker,id) = (self.speaker,self.id);
        let chars = Arc::new(AtomicU64::new(0));
        let progress = chars.clone();
        let punctuation = Arc::new(AtomicBool::new(false));
        let complete = punctuation.clone();
        let task = tokio::spawn(async move {
            let partial = Box::new(move |text: &str| {
                progress.store(text.chars().count() as u64,SeqCst);
                complete.store(text.trim_end().ends_with(['。','！','？','!','?','.']),SeqCst);
                let _ = app.emit_to("main","studio-draft",json!({"session":id,"speaker":speaker,"start":start,"text":text}));
            });
            engine.run(audio,partial).await
        });
        Segment { start,sender,frames:Vec::new(),chars,punctuation,task }
    }

    async fn finish(&self, segment: Segment, end: u64) -> Result<()> {
        let Segment { start,sender,frames,mut task,.. } = segment;
        drop(sender);
        let mut result = match tokio::time::timeout(Duration::from_secs(12),&mut task).await {
            Ok(result) => result?,
            Err(_) => { task.abort(); Err(anyhow!("识别超时")) }
        };
        if result.is_err() && !STOP.load(SeqCst) {
            notice(self.app,format!("{}识别连接异常，正在重试当前段",label(self.speaker)));
            let (sender,audio) = mpsc::unbounded_channel();
            let retry = async {
                let replay = async move {
                    for frame in frames {
                        if sender.send(frame).is_err() { break; }
                        tokio::time::sleep(Duration::from_millis(5)).await;
                    }
                    drop(sender);
                };
                tokio::join!(replay,self.engine.run(audio,Box::new(|_| {}))).1
            };
            result = tokio::time::timeout(Duration::from_secs(20),retry).await.unwrap_or_else(|_| Err(anyhow!("重试超时")));
        }
        let speaker = self.speaker;
        let _ = self.app.emit_to("main","studio-draft",json!({"session":self.id,"speaker":speaker,"start":start,"text":""}));
        let mut text = match result {
            Ok(text) => text.trim().to_owned(),
            Err(error) => {
                notice(self.app,format!("{} {} 秒处识别失败，可能遗漏：{error}",label(speaker),start/1000));
                return Ok(());
            }
        };
        if text.is_empty() { return Ok(()); }
        if self.options.punctuation && text.ends_with(|letter:char| ('\u{4e00}'..='\u{9fff}').contains(&letter)) { text.push('。'); }
        let db = records::open()?;
        db.execute("INSERT INTO lines(session,start,finish,speaker,content) VALUES(?,?,?,?,?)",rusqlite::params![self.id,start,end,speaker,text])?;
        let _ = self.app.emit_to("main","studio-line",json!({"session":self.id,"id":db.last_insert_rowid(),"speaker":speaker,"start":start,"end":end,"text":text}));
        let _output = OUTPUT.lock().unwrap();
        let target = *TARGET.lock().unwrap();
        if let Some(target) = target.filter(|_| current() == self.id) {
            if !DICTATING.load(SeqCst) && !platform::secure_input() && platform::front_app() == Some(target) {
                let separator = match self.options.separator.as_str() { "space" => " ", "none" => "", _ => "\n" };
                #[cfg(windows)]
                if !target.paste(&format!("{text}{separator}")) {
                    notice(self.app,"Windows 未能发送粘贴，请检查输入焦点及两款程序的权限级别。本段已保存在工作台");
                }
                #[cfg(not(windows))]
                platform::paste(&format!("{text}{separator}"));
            } else { notice(self.app,"目标窗口未聚焦或正在输入，本段仅保存在工作台"); }
        }
        Ok(())
    }
}

fn should_cut(length: u64, quiet: u64, chars: u64, complete: bool, options: &Options) -> bool {
    quiet >= options.silence || length >= options.max_seconds * 1000 ||
        (quiet >= 160 && (chars >= options.max_chars || complete || length + 1500 >= options.max_seconds * 1000))
}

async fn track<R: Runtime>(app: &AppHandle<R>, options: &Options, id: i64, speaker: &'static str, started: Instant) -> Result<()> {
    let engine = controller::engines(app.state::<AppState>().qwen.clone()).remove(&options.channel).ok_or_else(|| anyhow!("识别渠道不可用"))?;
    let track = Track { app,options,speaker,id,engine };
    let file = speaker == "file";
    let realtime = file && !matches!(options.channel,Channel::WetypeOffline | Channel::Offline);
    let mut recording = if options.save_audio { Some(media::Recording::new(&records::recording(id,speaker))?) } else { None };
    let db = records::open()?;
    let (sender,mut receiver) = mpsc::channel(if file { 50 } else { 250 });
    let (handle,config) = (app.clone(),options.clone());
    std::thread::spawn(move || {
        if let Err(error) = produce(handle,config,speaker,id,sender.clone()) { let _ = sender.blocking_send(Err(error)); }
    });
    let mut lead = VecDeque::new();
    let mut detector = earshot::Detector::default_boxed();
    let mut samples = Vec::with_capacity(576);
    let mut segment: Option<Segment> = None;
    let mut pending = tokio::task::JoinSet::new();
    let mut elapsed = 0u64;
    let mut quiet = 0;
    let mut last = Instant::now();
    let mut next = Instant::now();
    let mut failure = None;
    let mut progress = 0;
    loop {
        while let Some(result) = pending.try_join_next() { result??; }
        let stopping = STOP.load(SeqCst);
        let paused = muted(speaker,options);
        let packet = if paused || stopping { None } else {
            match tokio::time::timeout(Duration::from_millis(50),receiver.recv()).await {
                Ok(Some(Ok(packet))) => Some(packet),
                Ok(Some(Err(error))) => { failure = Some(error); None }
                Ok(None) => break,
                Err(_) => None,
            }
        };
        let Some((frame,total)) = packet else {
            if paused && file && !stopping && failure.is_none() {
                tokio::time::sleep(Duration::from_millis(50)).await;
                continue;
            }
            if stopping || paused || failure.is_some() || (!file && last.elapsed().as_millis() as u64 >= options.silence) {
                if let Some(current) = segment.take() {
                    if pending.len() >= 2 { pending.join_next().await.unwrap()??; }
                    let (handle,config,engine) = (app.clone(),options.clone(),track.engine.clone());
                    pending.spawn(async move { Track { app:&handle,options:&config,speaker,id,engine }.finish(current,elapsed).await });
                }
                lead.clear();
                samples.clear();
                detector.reset();
                if stopping || failure.is_some() { break; }
                if paused && !file {
                    while let Ok(packet) = receiver.try_recv() { packet?; }
                    ensure!(!receiver.is_closed(),"采集设备已断开");
                }
                if paused { tokio::time::sleep(Duration::from_millis(50)).await; }
                else if !file {
                    elapsed = started.elapsed().as_millis() as u64;
                    if elapsed >= progress + 500 {
                        progress = elapsed;
                        let _ = app.emit_to("main","studio-level",json!({"session":id,"speaker":speaker,"level":0,"elapsed":elapsed,"total":0}));
                    }
                }
            }
            continue;
        };
        if realtime {
            tokio::time::sleep_until(next.into()).await;
            next += Duration::from_millis(20);
            if next.elapsed() > Duration::from_millis(100) { next = Instant::now(); }
        }
        last = Instant::now();
        elapsed = if file { elapsed + 20 } else { (elapsed + 20).max((started.elapsed().as_millis() as u64).saturating_sub(receiver.len() as u64 * 20)) };
        if let Some(writer) = recording.as_mut() { writer.push(&frame,elapsed.saturating_sub(20))?; }
        let volume = level(&frame);
        if elapsed >= progress + 100 {
            if elapsed/1000 != progress/1000 { db.execute("UPDATE sessions SET duration=max(duration,?) WHERE id=?",rusqlite::params![elapsed,id])?; }
            progress = elapsed;
            let _ = app.emit_to("main","studio-level",json!({"session":id,"speaker":speaker,"level":volume,"elapsed":elapsed,"total":total}));
        }
        samples.extend_from_slice(&frame);
        let mut voice = false;
        while samples.len() >= 256 {
            voice |= detector.predict(&samples[..256]).is_voice();
            samples.drain(..256);
        }
        quiet = if voice { 0 } else { quiet + 20 };
        if segment.is_none() {
            lead.push_back(frame);
            if lead.len() > 15 { lead.pop_front(); }
            if !voice { continue; }
            let mut current = track.begin(elapsed.saturating_sub(lead.len() as u64 * 20));
            for samples in lead.drain(..) { let _ = current.sender.send(samples.clone()); current.frames.push(samples); }
            segment = Some(current);
        } else if let Some(current) = segment.as_mut() {
            let _ = current.sender.send(frame.clone());
            current.frames.push(frame);
        }
        let current = segment.as_ref().unwrap();
        if should_cut(current.frames.len() as u64 * 20,quiet,current.chars.load(SeqCst),current.punctuation.load(SeqCst),options) || (current.task.is_finished() && current.frames.len() >= 50) {
            let current = segment.take().unwrap();
            let end = elapsed.saturating_sub(quiet).max(current.start + 20);
            if options.channel == Channel::Offline || (file && !realtime) { track.finish(current,end).await?; }
            else {
                if pending.len() >= 2 { pending.join_next().await.unwrap()??; }
                let (handle,config,engine) = (app.clone(),options.clone(),track.engine.clone());
                pending.spawn(async move { Track { app:&handle,options:&config,speaker,id,engine }.finish(current,end).await });
            }
        }
    }
    drop(receiver);
    if let Some(current) = segment { track.finish(current,elapsed).await?; }
    while let Some(result) = pending.join_next().await { result??; }
    if let Some(writer) = recording { writer.finish()?; }
    db.execute("UPDATE sessions SET duration=max(duration,?) WHERE id=?",rusqlite::params![elapsed,id])?;
    if let Some(error) = failure { return Err(error); }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    static FIXTURE: Mutex<()> = Mutex::new(());

    fn options() -> Options {
        serde_json::from_value(json!({"channel":"wetypeoffline","source":"file","output":"","pid":0,"process":"","file":"","title":"test","privacy":"mic","saveAudio":false,"silence":700,"maxSeconds":20,"maxChars":80,"days":0,"separator":"newline","punctuation":true,"consent":false})).unwrap()
    }

    #[test]
    fn smart_pause_only_mutes_the_shared_microphone() {
        let _fixture = FIXTURE.lock().unwrap();
        let mut config = options();
        config.privacy = "smart".into();
        config.mic = "mic-a".into();
        dictating(true, Some("mic-a".into()));
        assert!(muted("mic", &config));
        assert!(!muted("system", &config));
        assert!(!muted("file", &config));
        dictating(true, Some("mic-b".into()));
        assert!(!muted("mic", &config));
        config.privacy = "all".into();
        assert!(muted("system", &config));
        assert!(!muted("file", &config));
        dictating(false, None);
        assert!(!muted("mic", &config));
    }

    #[test]
    fn starting_with_locked_cursor_keeps_editor_focused() {
        assert!(!focus_studio("transcribe", false, true));
        assert!(focus_studio("transcribe", false, false));
        assert!(!focus_studio("transcribe", true, false));
        assert!(focus_studio("studio", true, true));
    }

    #[test]
    fn split_on_sentence_pause_or_limit() {
        let settings = options();
        assert!(!should_cut(1000,140,80,true,&settings));
        assert!(should_cut(1000,160,10,true,&settings));
        assert!(!should_cut(1000,680,10,false,&settings));
        assert!(should_cut(1000,700,10,false,&settings));
        assert!(should_cut(20000,0,10,false,&settings));
    }

    #[test]
    #[ignore = "requires VOICEREADY_FIXTURE with wtoffline model and two-phrase speech.wav"]
    fn offline_file_to_history() -> Result<()> {
        let _fixture = FIXTURE.lock().unwrap();
        STOP.store(false,SeqCst);
        let root = std::path::PathBuf::from(std::env::var("VOICEREADY_FIXTURE")?);
        ensure!(root.join("speech.wav").is_file() && root.join("wtoffline").is_dir(),"测试文件缺失");
        voiceready_core::util::set_data_dir(root.clone());
        let app = tauri::test::mock_app();
        let (tx,_rx) = mpsc::unbounded_channel();
        app.manage(AppState { settings:Default::default(),hk:Default::default(),tx,qwen:Default::default() });
        let mut config = options();
        config.file = root.join("speech.wav").to_string_lossy().into_owned();
        let db = records::open()?;
        let id = now_ms() as i64;
        db.execute("INSERT INTO sessions(id,title,source) VALUES(?,'fixture','file')",[id])?;
        CURRENT.store(id,SeqCst);
        tauri::async_runtime::block_on(track(app.handle(),&config,id,"file",Instant::now()))?;
        CURRENT.store(0,SeqCst);
        let mut statement = db.prepare("SELECT start,finish,content FROM lines WHERE session=? ORDER BY start")?;
        let rows = statement.query_map([id],|row| Ok((row.get::<_,i64>(0)?,row.get::<_,i64>(1)?,row.get::<_,String>(2)?)))?.collect::<rusqlite::Result<Vec<_>>>()?;
        println!("{rows:?}");
        ensure!(rows.len() >= 2 && rows[0].1 <= rows[1].0 && rows.iter().all(|row| !row.2.is_empty()),"未分段保存两句话");
        Ok(())
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "plays synthetic speech in the test process and checks incremental offline transcription"]
    fn live_process_commits_before_playback_ends() -> Result<()> {
        let _fixture = FIXTURE.lock().unwrap();
        let root = std::path::PathBuf::from(std::env::var("VOICEREADY_FIXTURE")?);
        voiceready_core::util::set_data_dir(root.clone());
        let app = tauri::test::mock_app();
        let (tx,_rx) = mpsc::unbounded_channel();
        app.manage(AppState { settings:Default::default(),hk:Default::default(),tx,qwen:Default::default() });
        let mut config = options();
        config.source = "app".into();
        config.pid = std::process::id();
        config.process = std::env::current_exe()?.file_name().unwrap().to_string_lossy().into_owned();
        let db = records::open()?;
        let id = now_ms() as i64;
        db.execute("INSERT INTO sessions(id,title,source) VALUES(?,'live-test','app')",[id])?;
        CURRENT.store(id,SeqCst);
        STOP.store(false,SeqCst);
        let playback = std::thread::spawn(move || -> Result<()> {
            use wasapi::{DeviceEnumerator,Direction,SampleType,StreamMode,WaveFormat};
            wasapi::initialize_mta().ok()?;
            let mut client = DeviceEnumerator::new()?.get_default_device(Direction::Render)?.get_iaudioclient()?;
            let format = WaveFormat::new(32,32,SampleType::Float,16000,1,None);
            client.initialize_client(&format,Direction::Render,StreamMode::EventsShared { autoconvert:true,buffer_duration_hns:200000 },None)?;
            let event = client.set_get_eventhandle()?;
            let renderer = client.get_audiorenderclient()?;
            let mut bytes = Vec::new();
            media::decode(&root.join("speech.wav"), |frame,_| {
                for sample in frame { bytes.extend_from_slice(&(sample as f32 / 100000.0).to_le_bytes()); }
                true
            })?;
            std::thread::sleep(Duration::from_millis(400));
            client.start_stream()?;
            let mut position = 0;
            while position < bytes.len() {
                event.wait_for_event(1000)?;
                let end = (position + client.get_available_space_in_frames()? as usize * 4).min(bytes.len());
                if end > position { renderer.write_to_device(&bytes[position..end],None)?; }
                position = end;
            }
            client.stop_stream()?;
            Ok(())
        });
        let result = tauri::async_runtime::block_on(async {
            let started = Instant::now();
            let monitor = async {
                let mut early = false;
                while !playback.is_finished() && started.elapsed().as_secs() < 18 {
                    tokio::time::sleep(Duration::from_millis(100)).await;
                    if !playback.is_finished() && db.query_row("SELECT count(*) FROM lines WHERE session=?", [id], |row| row.get::<_,i64>(0)).unwrap_or(0) > 0 { early = true; }
                }
                tokio::time::sleep(Duration::from_millis(900)).await;
                STOP.store(true,SeqCst);
                early
            };
            let (result, early) = tokio::join!(track(app.handle(),&config,id,"system",started),monitor);
            result?;
            playback.join().unwrap()?;
            ensure!(early,"第一句未在播放结束之前定稿");
            let mut statement = db.prepare("SELECT content FROM lines WHERE session=? ORDER BY start")?;
            let rows = statement.query_map([id],|row| row.get::<_,String>(0))?.collect::<rusqlite::Result<Vec<_>>>()?;
            println!("实时转写：{rows:?}");
            ensure!(rows.len() >= 2,"实时转写缺少段落");
            Ok(())
        });
        CURRENT.store(0,SeqCst);
        STOP.store(false,SeqCst);
        result
    }
}
