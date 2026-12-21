use anyhow::{bail, ensure, Result};
use rusqlite::{params, Connection};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager, Emitter};
use tauri_plugin_dialog::DialogExt;
use voiceready_core::util::{data_file, now_ms};

static LAST_INPUT: std::sync::Mutex<Option<(i64,String)>> = std::sync::Mutex::new(None);

pub fn latest() -> Value {
    json!(*LAST_INPUT.lock().unwrap())
}

pub fn input(app: &AppHandle, text: &str) {
    if text.trim().is_empty() || voiceready_platform::secure_input() { return; }
    let id = now_ms() as i64;
    *LAST_INPUT.lock().unwrap() = Some((id,text.to_owned()));
    if app.state::<crate::AppState>().settings.read().unwrap().input_history {
        let result = (|| -> Result<()> {
            let mut db = open()?;
            let transaction = db.transaction()?;
            transaction.execute("INSERT INTO sessions(id,title,source) VALUES(?, '语音输入','input')",[id])?;
            transaction.execute("INSERT INTO lines(session,start,finish,speaker,content) VALUES(?,0,0,'mic',?)",params![id,text])?;
            transaction.commit()?;
            Ok(())
        })();
        if let Err(error) = result { let _ = app.emit_to("main","studio-error",format!("语音输入历史保存失败：{error}")); }
    }
    let _ = app.emit_to("main","input-result",());
}

pub fn migrate(destination: &Path) -> Result<()> {
    let legacy = destination.with_file_name("VoiceKey");
    if destination.try_exists()? || !legacy.try_exists()? { return Ok(()); }
    ensure!(std::fs::symlink_metadata(&legacy)?.is_dir(), "旧数据路径不是普通目录");
    let staging = tempfile::Builder::new().prefix(".voiceready-").tempdir_in(destination.parent().unwrap())?;
    for name in ["settings.json", "studio-keys.json", "records-path.txt", "Records", "offline", "wtoffline", "doubao.json", "baidu.json", "qwen.json", "sogou.json", "wetype.json"] {
        let source = legacy.join(name);
        if source.try_exists()? { copy_data(&source, &staging.path().join(name))?; }
    }
    let pointer = staging.path().join("records-path.txt");
    if pointer.is_file() && Path::new(std::fs::read_to_string(&pointer)?.trim()) == legacy.join("Records") {
        std::fs::remove_file(pointer)?;
    }
    if !destination.try_exists()? { std::fs::rename(staging.path(), destination)?; }
    Ok(())
}

fn copy_data(source: &Path, target: &Path) -> Result<()> {
    let metadata = std::fs::symlink_metadata(source)?;
    if metadata.is_dir() {
        std::fs::create_dir(target)?;
        for entry in std::fs::read_dir(source)? {
            let entry = entry?;
            copy_data(&entry.path(), &target.join(entry.file_name()))?;
        }
    } else if metadata.is_file() {
        match source.file_name().and_then(|name| name.to_str()) {
            Some("records.sqlite3") => {
                let db = Connection::open_with_flags(source, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
                db.execute("VACUUM INTO ?", [target.to_string_lossy().as_ref()])?;
            }
            Some("records.sqlite3-wal" | "records.sqlite3-shm" | "records.sqlite3-journal") => {}
            _ => { std::fs::copy(source, target)?; }
        }
    }
    Ok(())
}

pub fn directory() -> PathBuf {
    std::fs::read_to_string(data_file("records-path.txt")).ok().filter(|path| !path.is_empty()).map(PathBuf::from).unwrap_or_else(|| data_file("Records"))
}

pub fn open() -> Result<Connection> {
    let root = directory();
    std::fs::create_dir_all(&root)?;
    initialize(Connection::open(root.join("records.sqlite3"))?)
}

fn initialize(db: Connection) -> Result<Connection> {
    db.execute_batch("PRAGMA foreign_keys=ON; PRAGMA journal_mode=WAL;
        CREATE TABLE IF NOT EXISTS sessions(id INTEGER PRIMARY KEY,title TEXT NOT NULL,duration INTEGER DEFAULT 0,source TEXT NOT NULL);
        CREATE TABLE IF NOT EXISTS standalone(session INTEGER PRIMARY KEY REFERENCES sessions(id) ON DELETE CASCADE);
        CREATE TABLE IF NOT EXISTS lines(id INTEGER PRIMARY KEY,session INTEGER REFERENCES sessions(id) ON DELETE CASCADE,start INTEGER,finish INTEGER,speaker TEXT,content TEXT);
        CREATE INDEX IF NOT EXISTS timeline ON lines(session,start);")?;
    Ok(db)
}

pub fn recording(id: i64, speaker: &str) -> PathBuf {
    directory().join(format!("{id}-{speaker}.opus"))
}

fn delete(db: &Connection, id: i64) -> Result<()> {
    ensure!(id > 0 && id != crate::studio::current(), "请先结束转写");
    for speaker in ["mic", "system", "file"] {
        let path = recording(id, speaker);
        if path.exists() { std::fs::remove_file(path)?; }
    }
    db.execute("DELETE FROM sessions WHERE id=?", [id])?;
    let mut latest = LAST_INPUT.lock().unwrap();
    if latest.as_ref().is_some_and(|entry| entry.0 == id) { *latest = None; }
    Ok(())
}

pub fn expire(db: &Connection, days: u32) -> Result<()> {
    if days == 0 { return Ok(()); }
    ensure!(matches!(days, 7 | 30 | 90), "无效的记录保留天数");
    let mut statement = db.prepare("SELECT id FROM sessions WHERE id < ?")?;
    let ids = statement.query_map([now_ms().saturating_sub(days as u64 * 86400000)], |row| row.get::<_, i64>(0))?.collect::<rusqlite::Result<Vec<_>>>()?;
    for id in ids { delete(db, id)?; }
    Ok(())
}

fn lines(db: &Connection, id: i64, limit: i64, offset: i64) -> Result<Vec<Value>> {
    let mut statement = db.prepare("SELECT id,start,finish,speaker,content FROM lines WHERE session=? ORDER BY start DESC,id DESC LIMIT ? OFFSET ?")?;
    let mut values = statement.query_map(params![id,limit,offset], |row| Ok(json!({
        "id":row.get::<_,i64>(0)?,"start":row.get::<_,i64>(1)?,"end":row.get::<_,i64>(2)?,"speaker":row.get::<_,String>(3)?,"text":row.get::<_,String>(4)?
    })))?.collect::<rusqlite::Result<Vec<_>>>()?;
    values.reverse();
    Ok(values)
}

fn stamp(ms: i64, separator: char) -> String {
    format!("{:02}:{:02}:{:02}{separator}{:03}", ms / 3600000, ms / 60000 % 60, ms / 1000 % 60, ms % 1000)
}

fn format_lines(mut rows: Vec<Value>, kind: &str, times: bool, speakers: bool) -> Result<String> {
    let mut output = if kind == "vtt" { "WEBVTT\n\n".to_owned() } else { String::new() };
    for (index, row) in rows.iter_mut().enumerate() {
        let start = row["start"].as_i64().unwrap_or_default();
        let end = row["end"].as_i64().unwrap_or_default().max(start + 20);
        let text = row["text"].as_str().unwrap_or_default();
        let speaker = match row["speaker"].as_str() { Some("mic") => "我", Some("system") => "电脑声音", _ => "文件" };
        if kind == "json" {
            if let Some(fields) = row.as_object_mut() {
                if !times { fields.remove("start"); fields.remove("end"); }
                if !speakers { fields.remove("speaker"); }
            }
            continue;
        }
        let subtitle = matches!(kind, "srt" | "vtt");
        if subtitle {
            let separator = if kind == "srt" { ',' } else { '.' };
            output.push_str(&format!("{}\n{} --> {}\n", index + 1, stamp(start, separator), stamp(end, separator)));
        } else if times { output.push_str(&format!("[{}] ", stamp(start, '.'))); }
        if speakers { output.push_str(&format!("{speaker}：")); }
        if subtitle { output.push_str(&text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace(['\r','\n'], " ")); }
        else { output.push_str(text); }
        output.push_str(if subtitle || kind == "md" { "\n\n" } else { "\n" });
    }
    if kind == "json" { return Ok(serde_json::to_string_pretty(&rows)?); }
    Ok(output)
}

#[tauri::command]
pub async fn records(app: AppHandle, action: String, args: Value) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || handle(&app, &action, args).map_err(|error| error.to_string())).await.map_err(|error| error.to_string())?
}

fn handle(app: &AppHandle, action: &str, args: Value) -> Result<Value> {
    let id = args["id"].as_i64().unwrap_or_default();
    let text = args["text"].as_str().unwrap_or_default().trim();
    if action == "default-folder" {
        ensure!(!crate::studio::active(), "转写期间不能切换目录");
        std::fs::write(data_file("records-path.txt"), "")?;
        return Ok(json!(directory()));
    }
    if action == "folder" {
        if let Some(folder) = app.dialog().file().blocking_pick_folder() {
            ensure!(!crate::studio::active(), "转写期间不能切换目录");
            let root = folder.into_path()?.join("VoiceReady");
            std::fs::create_dir_all(&root)?;
            std::fs::write(data_file("records-path.txt"), root.to_string_lossy().as_bytes())?;
        }
        return Ok(json!(directory()));
    }
    let db = open()?;
    match action {
        "list" => {
            let mut statement = db.prepare("SELECT id,title,duration,source,standalone.session IS NOT NULL,
                CASE WHEN source='input' AND ?2 AND date(id/1000,'unixepoch','localtime')=date('now','localtime')
                    THEN (SELECT content FROM lines WHERE session=sessions.id LIMIT 1) END
                FROM sessions LEFT JOIN standalone ON standalone.session=sessions.id
                WHERE ?1='' OR instr(lower(title),lower(?1)) OR EXISTS(SELECT 1 FROM lines WHERE session=sessions.id AND instr(lower(content),lower(?1))) ORDER BY id DESC")?;
            let rows = statement.query_map(params![text,args["inputs"] == true], |row| Ok(json!({"id":row.get::<_,i64>(0)?,"title":row.get::<_,String>(1)?,"duration":row.get::<_,i64>(2)?,"source":row.get::<_,String>(3)?,"solo":row.get::<_,bool>(4)?,"text":row.get::<_,Option<String>>(5)?})))?.collect::<rusqlite::Result<Vec<_>>>()?;
            return Ok(json!(rows));
        }
        "read" => {
            let mut audio = Vec::new();
            if id != crate::studio::current() {
                for speaker in ["mic", "system", "file"] {
                    let path = recording(id, speaker);
                    if path.is_file() {
                        app.asset_protocol_scope().allow_file(&path)?;
                        audio.push(json!({"speaker":speaker,"path":path}));
                    }
                }
            }
            return Ok(json!({"audio":audio,"rows":lines(&db,id,200,args["offset"].as_i64().unwrap_or(0))?}));
        }
        "delete" => delete(&db,id)?,
        "archive" => {
            ensure!(id != crate::studio::current(),"请先结束转写");
            if args["solo"] == true { db.execute("INSERT OR IGNORE INTO standalone SELECT id FROM sessions WHERE id=? AND source NOT IN ('input','file')",[id])?; }
            else { db.execute("DELETE FROM standalone WHERE session=?",[id])?; }
        }
        "rename" => { ensure!(!text.is_empty(), "标题不能为空"); db.execute("UPDATE sessions SET title=? WHERE id=?", params![text,id])?; }
        "edit" => { ensure!(!text.is_empty(), "段落内容不能为空"); db.execute("UPDATE lines SET content=? WHERE id=?", params![text,id])?; }
        "copy" | "export" => {
            let kind = if action == "copy" { "txt" } else { args["kind"].as_str().unwrap_or("txt") };
            ensure!(matches!(kind,"txt" | "md" | "srt" | "vtt" | "json"), "导出格式错误");
            let contents = export_selection(&db,id,kind,&args)?;
            if action == "copy" { return Ok(json!(contents)); }
            if let Some(path) = app.dialog().file().set_file_name(format!("VoiceReady-{id}.{kind}")).add_filter(kind,&[kind]).blocking_save_file() {
                std::fs::write(path.into_path()?, contents)?;
                return Ok(json!(true));
            }
        }
        _ => bail!("未知记录操作"),
    }
    Ok(Value::Null)
}

fn export_selection(db: &Connection, id: i64, kind: &str, args: &Value) -> Result<String> {
    let ids: Vec<i64> = if args["ids"].is_array() { serde_json::from_value(args["ids"].clone())? } else { vec![id] };
    let selected: Option<std::collections::HashSet<i64>> = serde_json::from_value(args["lines"].clone())?;
    let mut rows = Vec::new();
    let mut offset = 0;
    let mut output = String::new();
    let times = args["times"] == true;
    let speakers = args["speakers"] == true;
    for session in &ids {
        let mut part = lines(db,*session,-1,0)?;
        if let Some(filter) = &selected { part.retain(|line| filter.contains(&line["id"].as_i64().unwrap_or_default())); }
        if part.is_empty() { continue; }
        let (title,duration): (String,i64) = db.query_row("SELECT title,duration FROM sessions WHERE id=?",[session],|row| Ok((row.get(0)?,row.get(1)?)))?;
        if matches!(kind,"txt"|"md") {
            if ids.len()>1 && args["titles"] != false { output.push_str(&format!("{}{}\n",if kind=="md" {"## "} else {""},title)); }
            output.push_str(&format_lines(part,kind,times,speakers)?);
        } else {
            let mut end = offset + duration;
            for line in &mut part {
                if kind == "json" {
                    if ids.len()>1 && args["titles"] != false { line["title"] = json!(title); }
                } else {
                    let start = offset + line["start"].as_i64().unwrap_or_default();
                    let finish = (offset + line["end"].as_i64().unwrap_or_default()).max(start+20);
                    line["start"] = json!(start); line["end"] = json!(finish);
                    end = end.max(finish);
                }
            }
            offset = end;
            rows.extend(part);
        }
    }
    ensure!(!rows.is_empty() || !output.is_empty(),"没有可导出的定稿内容");
    if !rows.is_empty() { return format_lines(rows,kind,times,speakers); }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn migration_preserves_wal_recordings_and_custom_paths_without_overwriting() -> Result<()> {
        let root = tempfile::tempdir()?;
        let old = root.path().join("VoiceKey");
        let new = root.path().join("VoiceReady");
        std::fs::create_dir_all(old.join("Records"))?;
        std::fs::write(old.join("records-path.txt"), "custom-folder")?;
        std::fs::write(old.join("Records/1-mic.opus"), b"audio")?;
        std::fs::write(old.join("settings.json"), "{}")?;
        let db = initialize(Connection::open(old.join("Records/records.sqlite3"))?)?;
        db.execute("INSERT INTO sessions(id,title,source) VALUES(1,'旧会议','mic')", [])?;
        migrate(&new)?;
        assert_eq!(std::fs::read_to_string(new.join("records-path.txt"))?, "custom-folder");
        assert_eq!(std::fs::read(new.join("Records/1-mic.opus"))?, b"audio");
        let copy = Connection::open(new.join("Records/records.sqlite3"))?;
        assert_eq!(copy.query_row("SELECT title FROM sessions", [], |row| row.get::<_,String>(0))?, "旧会议");
        std::fs::write(new.join("settings.json"), "new")?;
        migrate(&new)?;
        assert_eq!(std::fs::read_to_string(new.join("settings.json"))?, "new");
        assert_eq!(std::fs::read_to_string(old.join("settings.json"))?, "{}");
        Ok(())
    }

    #[test]
    fn default_records_pointer_moves_and_failed_copy_can_retry() -> Result<()> {
        let root = tempfile::tempdir()?;
        let old = root.path().join("VoiceKey");
        let new = root.path().join("VoiceReady");
        migrate(&new)?;
        assert!(!new.exists());
        std::fs::create_dir_all(old.join("Records"))?;
        std::fs::write(old.join("records-path.txt"), old.join("Records").to_string_lossy().as_bytes())?;
        std::fs::write(old.join("Records/records.sqlite3"), b"invalid database")?;
        assert!(migrate(&new).is_err());
        assert!(!new.exists());
        std::fs::remove_file(old.join("Records/records.sqlite3"))?;
        migrate(&new)?;
        assert!(new.join("Records").is_dir());
        assert!(!new.join("records-path.txt").exists());
        Ok(())
    }

    #[test]
    fn legacy_history_survives_initialization_and_round_trip_archiving() -> Result<()> {
        let db = Connection::open_in_memory()?;
        db.execute_batch("CREATE TABLE sessions(id INTEGER PRIMARY KEY,title TEXT NOT NULL,duration INTEGER DEFAULT 0,source TEXT NOT NULL);
            CREATE TABLE lines(id INTEGER PRIMARY KEY,session INTEGER REFERENCES sessions(id) ON DELETE CASCADE,start INTEGER,finish INTEGER,speaker TEXT,content TEXT);
            INSERT INTO sessions VALUES(1,'旧会议',5000,'both');
            INSERT INTO lines VALUES(2,1,100,900,'system','原始正文');")?;
        let db = initialize(db)?;
        db.execute("INSERT INTO standalone VALUES(1)", [])?;
        let db = initialize(db)?;
        assert_eq!(db.execute("DELETE FROM standalone WHERE session=1", [])?, 1);
        assert_eq!(export_selection(&db,1,"txt",&json!({"times":true,"speakers":true}))?, "[00:00:00.100] 电脑声音：原始正文\n");
        assert_eq!(lines(&db,1,200,0)?[0]["end"], 900);
        Ok(())
    }

    #[test]
    fn selection_keeps_order_and_offsets_subtitles() -> Result<()> {
        let db = Connection::open_in_memory()?;
        db.execute_batch("CREATE TABLE sessions(id,title,duration); CREATE TABLE lines(id,session,start,finish,speaker,content);
            INSERT INTO sessions VALUES(1,'晨会',3000),(2,'评审',1000);
            INSERT INTO lines VALUES(1,1,0,500,'mic','甲'),(2,1,600,800,'mic','乙'),(3,2,0,900,'system','丙');")?;
        let args=json!({"ids":[1,2],"lines":[3,1]});
        assert_eq!(export_selection(&db,1,"txt",&args)?,"晨会\n甲\n评审\n丙\n");
        let subtitles=export_selection(&db,1,"vtt",&args)?;
        assert_eq!(subtitles.matches("WEBVTT").count(),1);
        assert!(subtitles.contains("00:00:03.000 --> 00:00:03.900"));
        for kind in ["txt", "md", "srt", "vtt", "json"] {
            let output = export_selection(&db,1,kind,&args)?;
            assert!(!output.contains('乙'), "{kind} included an unselected line");
            assert!(output.find('甲').unwrap() < output.find('丙').unwrap());
            let single = export_selection(&db,2,kind,&json!({"ids":[2]}))?;
            assert!(single.contains('丙') && !single.contains(['甲','乙']));
        }
        assert!(export_selection(&db,1,"txt",&json!({"lines":[]})).is_err());
        Ok(())
    }
    #[test]
    fn subtitle_timing_and_json_privacy() -> Result<()> {
        let rows = vec![json!({"start":3723004,"end":3724005,"speaker":"mic","text":"测试"})];
        assert_eq!(format_lines(rows.clone(),"srt",false,true)?,"1\n01:02:03,004 --> 01:02:04,005\n我：测试\n\n");
        assert!(format_lines(rows.clone(),"vtt",false,false)?.starts_with("WEBVTT\n\n1\n01:02:03.004"));
        assert_eq!(serde_json::from_str::<Value>(&format_lines(rows,"json",false,false)?)?,json!([{"text":"测试"}]));
        Ok(())
    }
}
