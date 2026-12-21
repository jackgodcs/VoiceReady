//! 长按键：按住超过阈值开始、松开结束。点按快捷键：单个修饰键在阈值内松开，或 组合键按下（吞掉不传给前台 App）
use crate::settings::Shortcut;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};
use tokio::sync::mpsc::UnboundedSender;
use voiceready_platform::{self as pf, KeyEvent, KeyKind, Special};

const THRESHOLD: Duration = Duration::from_millis(300);
const MOD_MASK: u8 = pf::CTRL | pf::ALT | pf::SHIFT | pf::META;

#[derive(Debug, Clone)]
pub enum HotEvent {
    Press,
    LongPress,
    Release,
    Tap,
    Escape,
    Pick(Special),
    Recorded(Option<Shortcut>),
}

#[derive(Default)]
pub struct Config {
    pub hold: u32,
    pub tap: Option<Shortcut>,
}

#[derive(Default)]
pub struct Shared {
    pub config: RwLock<Config>,
    /// 候选面板打开时吞掉方向键/数字/回车/Esc
    pub picking: AtomicBool,
    /// 设置里录制快捷键
    pub recording: AtomicBool,
    /// 托盘「暂停监听」
    pub paused: AtomicBool,
}

#[derive(Default)]
struct State {
    down_code: Option<u32>,
    swallowed_code: Option<u32>,
    pressed_at: Option<Instant>,
    cancelled: bool,
    active: bool,
    gen: u64,
    /// Windows：被吞掉、尚未重放的修饰键按下
    held_swallowed: bool,
    tapped: bool,
    /// 录制：单独按下的修饰键（多个修饰键同时按下时为 None 且 multi=true）
    rec_pending: Option<u32>,
    rec_multi: bool,
}

pub fn start(shared: Arc<Shared>, tx: UnboundedSender<HotEvent>) {
    let state = Arc::new(Mutex::new(State::default()));
    pf::start_hook(Box::new(move |e| handle(&shared, &state, &tx, e)));
}

fn handle(sh: &Arc<Shared>, st: &Arc<Mutex<State>>, tx: &UnboundedSender<HotEvent>, e: &KeyEvent) -> bool {
    if sh.recording.load(Ordering::Relaxed) {
        return record(sh, &mut st.lock().unwrap(), tx, e);
    }
    if e.kind == KeyKind::Down && sh.picking.load(Ordering::Relaxed) {
        if let Some(k) = pf::special(e.code) {
            let _ = tx.send(HotEvent::Pick(k));
            return true;
        }
    }
    if sh.paused.load(Ordering::Relaxed) {
        let mut state = st.lock().unwrap();
        if e.kind == KeyKind::Modifier(false) && state.down_code == Some(e.code) {
            state.down_code = None;
            state.gen += 1;
            if std::mem::take(&mut state.active) {
                let _ = tx.send(HotEvent::Release);
            }
            return std::mem::take(&mut state.held_swallowed);
        }
        if e.kind == KeyKind::Up && state.swallowed_code == Some(e.code) {
            state.swallowed_code = None;
            return true;
        }
        return false;
    }
    let cfg = sh.config.read().unwrap();
    let mut s = st.lock().unwrap();
    match e.kind {
        KeyKind::Down => {
            if pf::special(e.code) == Some(Special::Escape) && !e.repeat {
                let _ = tx.send(HotEvent::Escape);
            }
            if let Some(t) = cfg.tap.as_ref().filter(|t| !t.is_modifier()) {
                if e.code == t.code && e.mods & MOD_MASK == t.mods {
                    s.swallowed_code = Some(e.code);
                    if !e.repeat {
                        let _ = tx.send(HotEvent::Tap);
                    }
                    return true;
                }
            }
            if s.down_code.is_some() && !s.active {
                cancel_pending(&mut s);
            }
            false
        }
        KeyKind::Up => {
            if s.swallowed_code == Some(e.code) {
                s.swallowed_code = None;
                return true;
            }
            false
        }
        KeyKind::Modifier(pressed) => {
            let tap_code = cfg.tap.as_ref().filter(|t| t.is_modifier()).map(|t| t.code);
            let ours = e.code == s.down_code.unwrap_or(e.code) && (e.code == cfg.hold || Some(e.code) == tap_code);
            if !ours {
                if s.down_code.is_some() && !s.active {
                    cancel_pending(&mut s);
                }
                return false;
            }
            if pressed && s.down_code.is_none() {
                s.down_code = Some(e.code);
                s.pressed_at = Some(Instant::now());
                s.cancelled = false;
                s.tapped = false;
                s.gen += 1;
                let _ = tx.send(HotEvent::Press);
                if e.code == cfg.hold {
                    let (gen, st, tx, shared) = (s.gen, st.clone(), tx.clone(), sh.clone());
                    std::thread::spawn(move || {
                        std::thread::sleep(THRESHOLD);
                        let mut s = st.lock().unwrap();
                        if s.gen == gen && s.down_code.is_some() && !s.cancelled && !shared.paused.load(Ordering::Relaxed) {
                            s.active = true;
                            let _ = tx.send(HotEvent::LongPress);
                        }
                    });
                }
                s.held_swallowed = cfg!(windows);
                return s.held_swallowed;
            }
            if pressed {
                return s.held_swallowed;
            }
            if s.down_code.is_none() {
                return false;
            }
            s.down_code = None;
            s.gen += 1;
            let swallowed = std::mem::take(&mut s.held_swallowed);
            if s.active {
                s.active = false;
                let _ = tx.send(HotEvent::Release);
            } else if Some(e.code) == tap_code
                && !s.cancelled
                && s.pressed_at.is_some_and(|t| t.elapsed() < THRESHOLD)
            {
                s.tapped = true;
                let _ = tx.send(HotEvent::Tap);
            } else if swallowed {
                // 普通短按：原样重放
                pf::inject_key(e.code, true);
                pf::inject_key(e.code, false);
            }
            swallowed
        }
    }
}

/// 按住期间按了别的键：放弃本次长按/点按，并把吞掉的修饰键补发给系统以保留组合键
fn cancel_pending(s: &mut State) {
    s.cancelled = true;
    s.gen += 1;
    if std::mem::take(&mut s.held_swallowed) {
        if let Some(c) = s.down_code {
            pf::inject_key(c, true);
        }
    }
}

/// 录制下一次按键：单独点按一个修饰键，或按下 修饰键+键；Esc 取消
fn record(sh: &Shared, s: &mut State, tx: &UnboundedSender<HotEvent>, e: &KeyEvent) -> bool {
    let done = |sc: Option<Shortcut>| {
        sh.recording.store(false, Ordering::Relaxed);
        let _ = tx.send(HotEvent::Recorded(sc));
    };
    match e.kind {
        KeyKind::Down => {
            let mods = e.mods & MOD_MASK;
            if pf::special(e.code) == Some(Special::Escape) && mods == 0 {
                done(None);
            } else if mods != 0 || pf::is_function_key(e.code) {
                done(Some(Shortcut { code: e.code, mods, name: pf::key_name(e) }));
            }
        }
        KeyKind::Modifier(true) => {
            if s.rec_pending.is_none() && !s.rec_multi {
                s.rec_pending = Some(e.code);
            } else {
                s.rec_pending = None;
                s.rec_multi = true;
            }
        }
        KeyKind::Modifier(false) => {
            if s.rec_pending == Some(e.code) {
                s.rec_pending = None;
                done(Some(Shortcut { code: e.code, mods: 0, name: pf::key_name(e) }));
            } else if e.mods & (MOD_MASK | pf::FN) == 0 {
                s.rec_pending = None;
                s.rec_multi = false;
            }
        }
        KeyKind::Up => {}
    }
    if !sh.recording.load(Ordering::Relaxed) {
        s.rec_pending = None;
        s.rec_multi = false;
    }
    true
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn pausing_during_hold_still_releases_and_allows_the_next_tap() {
        let shared = Arc::new(Shared::default());
        shared.config.write().unwrap().tap = crate::settings::Settings::default().tap_shortcut;
        let state = Arc::new(Mutex::new(State { down_code: Some(0xA5), active: true, held_swallowed: true, ..Default::default() }));
        let (sender, mut events) = tokio::sync::mpsc::unbounded_channel();
        let key = |code, pressed| handle(&shared, &state, &sender, &KeyEvent {
            kind: KeyKind::Modifier(pressed), code, mods: 0, repeat: false, chars: None,
        });
        shared.paused.store(true, Ordering::Relaxed);
        assert!(key(0xA5, false));
        assert!(matches!(events.try_recv(), Ok(HotEvent::Release)));
        assert!(!key(0xA3, true));
        assert!(!key(0xA3, false));
        assert!(events.is_empty());
        shared.paused.store(false, Ordering::Relaxed);
        assert!(key(0xA3, true));
        assert!(key(0xA3, false));
        assert!(matches!(events.try_recv(), Ok(HotEvent::Press)));
        assert!(matches!(events.try_recv(), Ok(HotEvent::Tap)));
    }

    #[test]
    fn right_ctrl_and_right_alt_dispatch_independently() {
        let shared = Arc::new(Shared::default());
        let settings = crate::settings::Settings::default();
        *shared.config.write().unwrap() = Config { hold: settings.hold_code(), tap: settings.tap_shortcut };
        let state = Arc::new(Mutex::new(State::default()));
        let (sender, mut events) = tokio::sync::mpsc::unbounded_channel();
        let key = |code, pressed| handle(&shared, &state, &sender, &KeyEvent {
            kind: KeyKind::Modifier(pressed), code, mods: 0, repeat: false, chars: None,
        });
        assert!(key(0xA3, true));
        assert!(key(0xA3, false));
        assert!(matches!(events.try_recv(), Ok(HotEvent::Press)));
        assert!(matches!(events.try_recv(), Ok(HotEvent::Tap)));
        assert!(key(0xA5, true));
        assert!(matches!(events.try_recv(), Ok(HotEvent::Press)));
        let deadline = Instant::now() + Duration::from_secs(2);
        while events.is_empty() && Instant::now() < deadline { std::thread::sleep(Duration::from_millis(10)); }
        assert!(matches!(events.try_recv(), Ok(HotEvent::LongPress)));
        assert!(key(0xA5, false));
        assert!(matches!(events.try_recv(), Ok(HotEvent::Release)));
    }
}
