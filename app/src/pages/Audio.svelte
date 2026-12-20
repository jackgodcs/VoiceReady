<script lang="ts">
  import { onMount } from "svelte";
  import { app, save, refreshMics } from "../lib/store.svelte";
  import { call } from "../lib/api";
  import Meter from "../lib/Meter.svelte";
  import { studio, type Devices } from "../lib/studio";

  let devices = $state<Devices>({ outputs: [], apps: [], sessions: [], process: false });
  let error = $state("");

  const s = $derived(app.s!);
  const missing = $derived(s.mic && !app.mics.includes(s.mic));

  onMount(() => {
    const refresh = () => studio<Devices>("sources").then(data => devices = data).catch(reason => error = String(reason));
    if (app.info?.platform === "win") void refresh();
    window.addEventListener("focus", refresh);
    refreshMics();
    window.addEventListener("focus", refreshMics);
    return () => {
      window.removeEventListener("focus", refresh);
      window.removeEventListener("focus", refreshMics);
    };
  });

  $effect(() => {
    if (s.inputSource !== "mic") return;
    void call("meter", { on: true });
    return () => { void call("meter", { on: false }); };
  });

  function pick(v: string) {
    if (v === "@default") save({followMic:true}); else save({ mic: v });
  }
</script>

<h2>音频</h2>
<div class="sub">快捷键输入与渠道对比使用以下音源。连续转写及双路采集在工作台中设置。</div>
<div class="group">
  {#if app.info?.platform === "win"}
    <div class="row"><div class="lbl">音频来源<small>使用在线渠道时，所选音频会发送给识别服务商</small></div>
      <select class="sel" value={s.inputSource} onchange={event => save({ inputSource: event.currentTarget.value })}>
        <option value="mic">麦克风</option><option value="system">系统声音</option><option value="app" disabled={!devices.process}>指定应用</option>
      </select>
    </div>
    {#if s.inputSource === "system"}
      <div class="row"><div class="lbl">播放设备</div><select class="sel" value={s.playback} onchange={event => save({playback:event.currentTarget.value})}>
        <option value="">系统默认</option>{#each devices.outputs as output}<option value={output.id}>{output.name}</option>{/each}
      </select></div>
    {:else if s.inputSource === "app"}
      <div class="row"><div class="lbl">应用及子进程<small>应用重启后请重新选择</small></div>
        <select class="sel" value={s.inputPid} onchange={event => {
          const inputPid = Number(event.currentTarget.value);
          save({inputPid,inputProcess:devices.apps.find(item => item[0] === inputPid)?.[1] ?? ""});
        }}><option value={0}>选择应用</option>{#each devices.apps as [pid,name]}<option value={pid}>{devices.sessions.includes(pid) ? "♫ " : ""}{name} · {pid}</option>{/each}</select>
      </div>
    {/if}
    {#if error}<div class="row err">{error}</div>{/if}
  {/if}
  <div class="row">
    <div class="lbl">麦克风<small>指定设备断开后请重新选择</small></div>
    <select class="sel" value={s.followMic ? "@default" : s.mic} onchange={(e) => pick(e.currentTarget.value)}>
      <option value="@default">跟随全局（{s.defaultMic || "系统默认"}）</option>
      <option value="">系统默认</option>
      {#each app.mics as m}<option value={m}>{m}</option>{/each}
      {#if missing}<option value={s.mic}>已断开（请重新选择）</option>{/if}
    </select>
  </div>
  {#if s.inputSource === "mic"}
    <div class="row">
      <div class="lbl">麦克风电平<small>对着麦克风说话测试</small></div>
      <Meter />
    </div>
  {/if}
</div>
