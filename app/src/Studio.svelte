<script lang="ts">
  import { onMount, tick } from "svelte";
  import { convertFileSrc } from "@tauri-apps/api/core";
  import { emitTo } from "@tauri-apps/api/event";
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import { app, init, save } from "./lib/store.svelte";
  import { call, CH, LOCAL, on } from "./lib/api";
  import { captionBackground, clock, labels, liveCaptions, preferences, records, studio, timeline, updateDraft, type Devices, type Line, type Session, type Speaker, type Track } from "./lib/studio";
  import Logo from "./lib/Logo.svelte";

  const options = $state<typeof preferences>({ ...preferences, ...JSON.parse(localStorage.getItem("studio-options") || "{}") });
  const sources = { mic: "麦克风", system: "系统声音", app: "指定应用", both: "麦克风 + 系统声音", pair: "麦克风 + 指定应用" };
  const shortcuts = ["开始 / 结束", "暂停 / 继续", "显示 / 隐藏字幕", "打开工作台"];
  let page = $state("live");
  let active = $state(0), selected = $state(0), paused = $state(false), busy = $state(false), exiting = $state(false);
  let duration = $state(0), total = $state(0), file = $state(""), pid = $state(0), title = $state("");
  let error = $state(""), notice = $state(""), folder = $state(""), search = $state(""), kind = $state("txt");
  let consent = $state(false), captions = $state(false), target = $state(false), locking = $state(false), follow = $state(true);
  let sessions = $state<Session[]>([]), rows = $state<Line[]>([]), drafts = $state<Line[]>([]), audio = $state<Track[]>([]);
  let devices = $state<Devices>({ outputs: [], apps: [], sessions: [], process: false });
  let keys = $state<string[]>([]), levels = $state({ mic: 0, system: 0, file: 0 });
  let editing = $state(0), content = $state(""), more = $state(false), moreSessions = $state(false);
  let panel = $state<HTMLDivElement>();
  let player = $state<HTMLAudioElement>();
  let track = $state(0);
  let request = 0;
  let completed = 0;
  const isFile = $derived(page === "file");
  const channel = $derived(isFile ? options.fileChannel : options.channel);
  const processSource = $derived(["app", "pair"].includes(options.source));
  const hasMic = $derived(["mic", "both", "pair"].includes(options.source));
  const model = $derived(app.models[channel]);
  const status = $derived(busy ? "处理中…" : paused ? "已暂停" : active ? "转写中" : selected ? "已结束" : "等待转写");
  const shown = $derived(timeline(rows, drafts));
  let recent = $state<Line[]>([]);
  const subtitles = liveCaptions(options, lines => recent = lines);
  const captionRows = $derived(recent.slice(-options.lines));
  let positioning = $state(false);
  const visible = $derived(positioning || (captions && recent.length > 0));
  const fail = (reason: unknown) => { error = String(reason); };
  const date = (id: number) => new Date(id).toLocaleString("zh-CN", { hour12: false });

  $effect(() => { localStorage.setItem("studio-options", JSON.stringify(options)); });
  $effect(() => {
    void studio("caption", { visible, through: !positioning && options.through }).catch(fail);
  });
  $effect(() => {
    void emitTo("captions", "caption-data", { rows: captions ? captionRows : [], options, positioning }).catch(fail);
  });
  $effect(() => {
    if (shown.length && follow && panel) {
      void shown.at(-1)?.text;
      void tick().then(() => { if (panel && follow) panel.scrollTop = panel.scrollHeight; });
    }
  });

  async function refresh(append = false) {
    const revision = ++request;
    const list = await records<Session[]>("list", { text: search, offset: append ? sessions.length : 0 });
    if (revision !== request) return;
    moreSessions = list.length === 100;
    sessions = append ? [...sessions,...list] : list;
  }

  async function read(id: number, append = false) {
    const data = await records<{ rows: Line[]; audio: Track[] }>("read", { id, offset: append ? rows.length : 0 });
    if (selected !== id) return;
    const prior = panel?.scrollHeight ?? 0;
    more = data.rows.length === 200;
    rows = append ? [...data.rows, ...rows] : data.rows;
    if (!append) { audio = data.audio; track = 0; }
    if (append) { await tick(); if (panel) panel.scrollTop = panel.scrollHeight - prior; }
  }

  function reset(next: string) {
    if (active || busy || locking) return;
    subtitles.clear();
    if (target) { target = false; void studio("target",false).catch(fail); }
    page = next; selected = 0; rows = []; drafts = []; audio = []; duration = total = 0;
    title = error = notice = ""; follow = true; more = false; editing = 0; consent = false;
  }

  async function history(item: Session) {
    if (active || busy || locking) return;
    reset("history"); selected = item.id; title = item.title; duration = item.duration; follow = false;
    await read(selected);
    await tick();
    if (panel) panel.scrollTop = panel.scrollHeight;
  }

  async function start() {
    if (busy || active || locking) return;
    if (!LOCAL[channel] && !consent) { error = "请先确认允许将音频发送给所选云端服务。"; return; }
    if (isFile && !file) { error = "请先选择音视频文件。"; return; }
    subtitles.clear();
    busy = true; error = notice = "";
    const name = isFile ? file.split(/[\\/]/).pop()! : `实时转写 · ${date(Date.now())}`;
    try {
      rows = []; drafts = []; audio = []; selected = 0; duration = total = 0; follow = true; more = false;
      const process = devices.apps.find(entry => entry[0] === pid)?.[1] ?? "";
      const id = await studio<number>("start", { ...options, consent, pid, process, file, title: name, channel, source: isFile ? "file" : options.source });
      if (completed === id) return;
      title = name; selected = active = id; paused = false;
      busy = false;
      await refresh();
    } catch (reason) { busy = false; throw reason; }
  }

  async function stop() {
    if (!active || busy) return;
    busy = true;
    try { await studio("stop"); } catch (reason) { busy = false; throw reason; }
  }

  async function action(name: string) {
    if (name === "import" && !active) { reset("file"); await choose(); }
    if (name === "transcribe") {
      if (active) await stop();
      else { if (page !== "live") reset("live"); await start(); }
    }
    if (name === "suspend" && active && !busy) { await studio("pause", !paused); paused = !paused; }
    if (name === "captions") {
      if (positioning) positioning = false;
      else captions = !captions;
    }
    if (name === "confirm-exit" && confirm("结束转写、保存已识别的内容并退出 VoiceReady？")) {
      exiting = true;
      if (active) await stop(); else await studio("exit");
    }
  }

  async function choose() {
    const path = await studio<string | null>("choose");
    if (path) { reset("file"); file = path; }
  }

  async function lock() {
    locking = true;
    error = "";
    notice = target ? "" : "请在 10 秒内点击其他程序的文本输入框，让插入光标闪烁。仅移动鼠标不会输入。";
    try {
      await studio("target", !target);
      target = !target;
      notice = !target ? "已停止光标输入" : active ? "已锁定。请保持目标输入框聚焦，新定稿的段落会自动粘贴。" : "已锁定。请开始转写，只有新定稿的段落会自动粘贴。";
    } catch (reason) { notice = ""; throw reason; }
    finally { locking = false; }
  }

  async function output(mode: string) {
    const result = await records<string | boolean>(mode, { id: selected, kind, times: options.times, speakers: options.speakers });
    if (typeof result === "string") { await navigator.clipboard.writeText(result); notice = "已复制全文"; }
    else if (result) notice = "已导出";
  }

  async function seek(line: Line) {
    track = Math.max(0,audio.findIndex(item => item.speaker === line.speaker));
    await tick(); if (player) { player.currentTime = line.start / 1000; await player.play(); }
  }

  async function remove() {
    if (!confirm("删除此记录和关联录音？此操作无法撤销。")) return;
    if (player) { player.pause(); player.removeAttribute("src"); player.load(); }
    await records("delete", { id: selected }); reset("history"); await refresh();
  }

  async function devicesChanged() {
    devices = await studio<Devices>("sources");
    if (!devices.apps.some(entry => entry[0] === pid)) pid = 0;
  }

  async function setup() {
    await init();
    if (app.info?.platform !== "win") options.source = "mic";
    const config = await studio<{ keys: string[]; keyError: string; folder: string; id: number; paused: boolean }>("status");
    keys = config.keys; error = config.keyError; folder = config.folder;
    await on<string>("studio-action", name => { void action(name).catch(fail); });
    await on("caption-ready", () => emitTo("captions", "caption-data", { rows: captions ? captionRows : [], options, positioning }));
    await on("caption-positioned", () => positioning = false);
    await on<string>("studio-error", fail);
    await on<{ speaker: Speaker; level: number; elapsed: number; total: number }>("studio-level", data => {
      levels[data.speaker] = data.level; duration = Math.max(duration, data.elapsed); total = data.total;
    });
    await on<Line>("studio-draft", line => {
      if (line.session === completed || (line.session !== active && !busy)) return;
      subtitles.push(line);
      drafts = updateDraft(drafts,line);
    });
    await on<Line>("studio-line", line => {
      if (line.session !== active && !busy) return;
      subtitles.push(line);
      rows = timeline(rows, [line]);
      if (rows.length > 400) { rows = rows.slice(-200); more = true; }
    });
    await on<number>("studio-done", async id => {
      completed = id;
      active = 0; selected = id; paused = target = false; busy = true; drafts = []; levels = { mic: 0, system: 0, file: 0 };
      if (exiting) { await studio("exit"); return; }
      await Promise.all([refresh(), read(id)]).catch(fail);
      busy = false;
      if (!error) notice = rows.length ? "转写记录已保存" : "未检测到可识别的语音，请检查音频来源和音量。";
    });
    await getCurrentWebview().onDragDropEvent(({payload}) => {
      if (payload.type === "drop" && !active && !busy) { reset("file"); file = payload.paths[0] ?? ""; }
    }).catch(fail);
    if (config.id) { active = selected = config.id; paused = config.paused; await read(selected); }
    await Promise.all([refresh().catch(fail), devicesChanged().catch(fail)]);
    await action((window as any).__action);
  }

  onMount(() => {
    void setup().catch(fail);
    const timer = setInterval(() => {
      if (page === "live" && !active && options.source !== "mic" && !document.hidden) void devicesChanged().catch(fail);
    }, 6000);
    return () => { clearInterval(timer); subtitles.clear(); };
  });
</script>

<div class="workspace">
  <aside>
    <div class="brand"><Logo />VoiceReady</div>
    {#each [["live","实时转写"],["file","文件转写"],["history","历史记录"],["options","转写设置"]] as section}
      <button class:chosen={page === section[0]} disabled={!!active || busy} onclick={() => reset(section[0])}>{section[1]}</button>
    {/each}
    <input type="search" placeholder="搜索标题和转写内容" bind:value={search} oninput={() => { void tick().then(() => refresh()).catch(fail); }} />
    <div class="recent">
      {#each sessions as item (item.id)}
        <button disabled={!!active || busy} class:chosen={selected === item.id} onclick={() => history(item).catch(fail)}>
          <strong>{item.title}</strong><small>{date(item.id)} · {clock(item.duration)}</small>
        </button>
      {:else}<small>{search ? "未找到匹配记录" : "暂无转写记录"}</small>{/each}
      {#if moreSessions}<button onclick={() => refresh(true).catch(fail)}>更多记录</button>{/if}
    </div>
    <button onclick={() => studio("settings").catch(fail)}>语音输入设置 ↗</button>
  </aside>
  <main>
    <header>
      <h1>{page === "options" ? "转写设置" : page === "history" ? "历史记录" : isFile ? "文件转写" : "实时转写"}</h1>
      <div class="fill"></div>
      <button class="btn" class:accent={positioning} onclick={() => positioning = !positioning}>{positioning ? "完成调整" : "调整字幕位置"}</button>
      {#if !positioning}
        <button class="btn" class:accent={captions} onclick={() => action("captions").catch(fail)}>{captions ? "关闭字幕" : "悬浮字幕"}</button>
        {#if captions}{#if !visible}<small>等待新字幕</small>{/if}<label><input type="checkbox" bind:checked={options.through} />鼠标穿透</label>{/if}
      {/if}
    </header>
    {#if error || notice}<div class="message" class:err={!!error} role="status">{error || notice}<button onclick={() => { error = notice = ""; }}>×</button></div>{/if}
    {#if page === "options"}
      <div class="settings">
        <h3>语音分段</h3>
        <label>静音断句（毫秒）<input type="number" min="250" max="3000" step="50" bind:value={options.silence} /></label>
        <label>单段最长时间（秒）<input type="number" min="5" max="60" bind:value={options.maxSeconds} /></label>
        <label>优先断句字数<input type="number" min="20" max="300" bind:value={options.maxChars} /></label>
        <label>补全中文句末标点<input type="checkbox" bind:checked={options.punctuation} /></label>
        <label>快捷键语音输入期间<select bind:value={options.privacy}><option value="mic">暂停转写麦克风</option><option value="none">继续全部转写</option><option value="all">暂停全部实时转写</option></select></label>
        <label>自动输入分隔<select bind:value={options.separator}><option value="newline">换行</option><option value="space">空格</option><option value="none">无</option></select></label>
        <h3>字幕和显示</h3>
        <div class="preview" style:background={captionBackground(options)} style:color={options.foreground} style:font-size="{options.font}px">字幕效果预览</div>
        <label>无新文字后自动隐藏 · {options.hideSeconds} 秒<input type="range" min="0.5" max="30" step="0.5" bind:value={options.hideSeconds} /></label>
        <small>自动隐藏后，有新文字时字幕会再次显示。</small>
        <label>背景颜色<input type="color" bind:value={options.background} /></label>
        <label>字体颜色<input type="color" bind:value={options.foreground} /></label>
        <label>字号 · {options.font}px<input type="range" min="14" max="54" bind:value={options.font} /></label>
        <label>背景不透明度 · {options.opacity}%<input type="range" min="0" max="100" bind:value={options.opacity} /></label>
        <label>字幕行数<input type="number" min="1" max="6" bind:value={options.lines} /></label>
        <label>显示时间戳<input type="checkbox" bind:checked={options.times} /></label>
        <label>显示来源<input type="checkbox" bind:checked={options.speakers} /></label>
        <h3>本地记录</h3>
        <label>同时保存分轨录音（Opus）<input type="checkbox" bind:checked={options.saveAudio} /></label>
        <label>下次开始时清理过期记录及录音<select bind:value={options.days}><option value={0}>永久保留</option><option value={7}>7 天</option><option value={30}>30 天</option><option value={90}>90 天</option></select></label>
        <label>{folder}<button class="btn" onclick={async () => { try { folder = await records<string>("folder"); await refresh(); } catch(reason) { fail(reason); } }}>选择目录</button><button class="btn" onclick={async () => { try { folder = await records<string>("default-folder"); await refresh(); } catch(reason) { fail(reason); } }}>恢复默认目录</button></label>
        <small>切换后使用所选目录下的 VoiceReady 文件夹，旧记录不会自动迁移。</small>
        <h3>全局快捷键 · 留空禁用</h3>
        {#each keys as key,index}<label>{shortcuts[index]}<input bind:value={keys[index]} placeholder="已禁用" /></label>{/each}
        <button class="btn pri" onclick={() => studio("keys",keys).then(() => { error = ""; notice = "快捷键已保存"; }).catch(fail)}>应用快捷键</button>
      </div>
    {:else}
      {#if page !== "history" && app.info && app.s}
        <fieldset disabled={!!active || busy}>
          {#if isFile}
            <button class="drop" onclick={() => choose().catch(fail)}>{file || "＋ 选择音视频文件，或拖入此窗口"}</button>
          {:else}
            <select aria-label="音频来源" bind:value={options.source} onchange={() => consent = false}>
              {#each Object.entries(sources) as [value,label]}
                <option {value} disabled={(app.info.platform !== "win" && value !== "mic") || (["app","pair"].includes(value) && !devices.process)}>{label}</option>
              {/each}
            </select>
            {#if hasMic}
              <select aria-label="麦克风" value={app.s.mic} onchange={event => save({mic:event.currentTarget.value})}>
                <option value="">默认麦克风</option>{#each app.mics as mic}<option value={mic}>{mic}</option>{/each}
              </select>
            {/if}
            {#if processSource}
              <select aria-label="目标应用" bind:value={pid} onchange={() => consent = false}><option value={0}>选择应用（含子进程）</option>
                {#each devices.apps as [number,name]}<option value={number}>{devices.sessions.includes(number) ? "♫ " : ""}{name} · {number}</option>{/each}
              </select>
            {:else if options.source !== "mic"}
              <select aria-label="播放设备" bind:value={options.output}><option value="">默认播放设备</option>{#each devices.outputs as device}<option value={device.id}>{device.name}</option>{/each}</select>
            {/if}
          {/if}
          <select aria-label="识别渠道" value={channel} onchange={event => {
            const selectedChannel = event.currentTarget.value as typeof channel;
            if (isFile) options.fileChannel = selectedChannel; else options.channel = selectedChannel;
            consent = false;
          }}>{#each app.info.channels.filter(item => item !== "all") as engine}<option value={engine}>{CH[engine].name}</option>{/each}</select>
          {#if LOCAL[channel] && model?.state !== "ready"}
            <button class="btn" disabled={model?.state === "downloading"} onclick={() => call("model_download",{ch:channel}).catch(fail)}>{model?.state === "downloading" ? `下载中 ${Math.round(model.progress! * 100)}%` : `下载模型 ${LOCAL[channel]}`}</button>
            {#if model?.error}<small class="err">{model.error}</small>{/if}
          {:else if !LOCAL[channel]}
            <label><input type="checkbox" bind:checked={consent} />允许将所选音频发送至{CH[channel].short}云端识别</label>
          {/if}
          {#if !isFile && app.info.platform === "win" && !devices.process}<small>指定应用采集需要 Windows 内部版本 20348 或更高。</small>{/if}
          {#if !isFile && app.info.platform === "mac"}<small>当前 macOS 版本仅支持麦克风实时转写。</small>{/if}
        </fieldset>
        <div class="controls">
          {#if active}
            <button class="btn pri" disabled={busy} onclick={() => action("suspend").catch(fail)}>{paused ? "继续" : "暂停"}</button>
            <button class="btn err" disabled={busy} onclick={() => stop().catch(fail)}>{isFile ? "取消" : "结束"}</button>
          {:else}<button class="btn pri" disabled={busy || locking} onclick={() => start().catch(fail)}>{selected ? "再次转写" : "开始转写"}</button>{/if}
          <span class:accent={!!active}>{status} · {clock(duration)}{total ? ` / ${clock(total)}` : ""}</span>
          {#if isFile && total}<progress value={duration} max={total}></progress>{/if}
          {#if !isFile && hasMic}<label>麦克风 <meter value={levels.mic}></meter></label>{/if}
          {#if !isFile && options.source !== "mic"}<label>电脑 <meter value={levels.system}></meter></label>{/if}
          <div class="fill"></div>
          {#if app.info.platform === "win"}<button class="btn" disabled={locking || busy} class:accent={target} onclick={() => lock().catch(fail)}>{locking ? "等待切换窗口…" : target ? "已锁定 · 停止输入" : "锁定光标窗口"}</button>{/if}
        </div>
      {:else if selected}
        <div class="controls">
          <input class="fill" aria-label="记录标题" bind:value={title} onchange={() => records("rename",{id:selected,text:title}).then(() => refresh()).catch(fail)} />
          <span>{date(selected)} · {clock(duration)}</span><button class="btn err" onclick={() => remove().catch(fail)}>删除</button>
        </div>
      {/if}
      {#if audio.length}
        <div class="controls"><select aria-label="录音轨道" bind:value={track}>{#each audio as item,index}<option value={index}>{labels[item.speaker]}</option>{/each}</select>
          <audio controls bind:this={player} src={convertFileSrc(audio[track].path)}></audio>
        </div>
      {/if}
      <div class="paper" bind:this={panel} onscroll={({currentTarget}) => { follow = currentTarget.scrollHeight - currentTarget.scrollTop - currentTarget.clientHeight < 48; }}>
        {#if more && !active}<button class="btn" onclick={() => read(selected,true).catch(fail)}>加载更早的段落</button>{/if}
        {#each shown as line (`${line.speaker}-${line.start}-${line.id ?? "draft"}`)}
          <article class:draft={!line.id}>
            <div class="byline">
              {#if options.speakers}<b class:mine={line.speaker === "mic"}>{labels[line.speaker]}</b>{/if}
              {#if options.times || audio.length}<button disabled={!audio.length} onclick={() => seek(line).catch(fail)}>{clock(line.start)}{audio.length ? " ▶" : ""}</button>{/if}
              {#if !active && line.id}<button onclick={() => { editing = line.id; content = line.text; }}>编辑</button>{/if}
            </div>
            {#if editing && editing === line.id}
              <textarea bind:value={content}></textarea>
              <button class="btn" onclick={() => records("edit",{id:line.id,text:content}).then(() => { line.text = content.trim(); editing = 0; }).catch(fail)}>保存</button>
              <button class="btn" onclick={() => editing = 0}>取消</button>
            {:else}<p>{line.text}{#if !line.id}<span class="cur"></span>{/if}</p>{/if}
          </article>
        {:else}
          <div class="empty"><Logo /><h2>{active ? (paused ? "转写已暂停" : "正在聆听，等待语音…") : page === "history" ? "从左侧选择一条记录" : "准备好，开始转写"}</h2>
            {#if page !== "history"}<span>识别结果会逐句显示，文字自动保存到本机。</span><small>{options.saveAudio ? "已开启分轨录音保存" : "不保存原始录音"}</small>{/if}
          </div>
        {/each}
      </div>
      <footer>
        {#if !follow && active}<button class="btn" onclick={() => follow = true}>跟随最新 ↓</button>{/if}
        <div class="fill"></div>
        <label><input type="checkbox" bind:checked={options.times} />时间戳</label><label><input type="checkbox" bind:checked={options.speakers} />来源</label>
        <button class="btn" disabled={!rows.length} onclick={() => output("copy").catch(fail)}>复制全文</button>
        <select aria-label="导出格式" bind:value={kind}>{#each ["txt","md","srt","vtt","json"] as format}<option value={format}>{format.toUpperCase()}</option>{/each}</select>
        <button class="btn" disabled={!rows.length} onclick={() => output("export").catch(fail)}>导出</button>
      </footer>
    {/if}
  </main>
</div>

<style>
  .workspace { display: grid; grid-template-columns: 218px minmax(0,1fr); height: 100vh; }
  aside, main { display: flex; flex-direction: column; min-height: 0; gap: 12px; }
  aside { background: var(--side); padding: 20px 14px; gap: 5px; }
  .brand { display: flex; align-items: center; gap: 10px; font-weight: 700; font-size: 17px; margin: 0 8px 20px; }
  button:not(.btn) { background: transparent; border: none; cursor: pointer; }
  aside button { text-align: left; padding: 9px 12px; border-radius: 8px; width: 100%; }
  aside button.chosen, aside button:hover:not(:disabled) { background: var(--card); color: var(--accent); }
  button:disabled { cursor: default; }
  input,select,textarea { background: var(--card); border: 1px solid var(--line); padding: 7px 10px; border-radius: 7px; max-width: 100%; min-width: 0; accent-color: var(--accent); }
  input[type=search] { margin: 16px 0 6px; }
  .recent { flex: 1; overflow: auto; }
  .recent strong, small { display: block; text-overflow: ellipsis; white-space: nowrap; overflow: hidden; font-weight: 400; }
  small, footer, .byline, .empty { color: var(--fg2); }
  small { font-size: 11px; margin: 4px 0; }
  main { padding: 22px 26px 16px; overflow: auto; }
  header, footer, fieldset, .controls, label, .byline, .message { display: flex; align-items: center; gap: 10px; flex-wrap: wrap; }
  header h1 { font-size: 21px; font-weight: 650; }
  .fill { flex: 1; }
  fieldset { border: none; min-width: 0; }
  select { max-width: 210px; }
  .drop { width: 100%; padding: 14px; border: 1px dashed var(--accent) !important; border-radius: 8px; overflow-wrap: anywhere; color: var(--accent); }
  label, .controls { font-size: 12px; gap: 6px; }
  .controls { font-variant-numeric: tabular-nums; }
  audio { height: 34px; flex: 1; }
  meter { width: 64px; } progress { width: 100px; accent-color: var(--accent); }
  .message { padding: 8px 12px; background: var(--card); justify-content: space-between; overflow-wrap: anywhere; }
  .paper, .settings { flex: 1; min-height: 120px; overflow-y: auto; border-radius: 14px; border: 1px solid var(--line); padding: 20px 24px; background: var(--card); }
  .paper { user-select: text; cursor: text; }
  .settings label { justify-content: space-between; padding: 10px 0; border-bottom: 1px solid var(--line); font-size: 13px; }
  .preview { padding: 12px; border-radius: 12px; text-align: center; text-shadow: 0 1px 4px #000; }
  input[type=color] { padding: 2px; width: 54px; height: 30px; cursor: pointer; }
  .settings h3 { margin-top: 16px; color: var(--accent); font-size: 13px; }
  .settings input[type=number] { width: 100px; }
  .settings button { margin: 10px 0; }
  .empty { height: 100%; display: grid; align-content: center; justify-items: center; gap: 8px; }
  h2 { font-size: 16px; color: var(--fg); }
  article { padding: 10px 0 15px; }
  .byline { font-variant-numeric: tabular-nums; font-size: 12px; }
  .byline b, .accent { color: var(--accent); }
  .byline .mine { color: var(--ok); }
  p,textarea { color: var(--fg); margin-top: 6px; font: 16px/1.75 var(--font); white-space: pre-wrap; overflow-wrap: anywhere; width: 100%; }
  .draft p { color: var(--fg2); }
</style>
