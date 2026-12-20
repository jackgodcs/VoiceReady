<script lang="ts">
  import { app, save } from './lib/store.svelte';
  import { CH, type Channel } from './lib/api';
  import { captionBackground, preferences, studio, records } from './lib/studio';
  import General from './pages/General.svelte';
  import Audio from './pages/Audio.svelte';
  import Output from './pages/Output.svelte';
  import Recog from './pages/Recog.svelte';
  import Keys from './pages/Keys.svelte';

  let { options, initial, quick=false, rerun, refresh, folderChanged, grant, manage }: {
    folderChanged:()=>void;
    options: typeof preferences; initial: string; quick?: boolean; rerun:()=>void; refresh:()=>Promise<void>;
    grant:string; manage:(action:string)=>Promise<void>;
  } = $props();
  const tabs = {general:'通用',model:'识别与模型',audio:'音频设备',keys:'快捷键',input:'语音输入',live:'转写',file:'文件转写',access:'云端授权'};
  const shortcuts = ['开始 / 结束','暂停 / 继续','显示 / 隐藏字幕','打开工作台'];
  let tab = $state('');
  const current = $derived(tab || initial);
  let keys = $state<string[]>([]), folder = $state(''), message = $state('');
  const settings = $derived(app.s!);
  const channels = $derived(app.info!.channels.filter(channel=>channel!=='all'));
  const fail = (reason:unknown) => message=String(reason);
  $effect(()=>{
    if (current==='keys' || current==='live') void studio<{keys:string[];folder:string;keyError:string}>('status').then(status=>{
      keys=status.keys;folder=status.folder;message=status.keyError;
    }).catch(fail);
  });
  async function directory(action:string){
    const next=await records<string>(action);
    if(next===folder)return;
    folder=next;await refresh();folderChanged();
  }
</script>
<div class="settings">
  {#if !quick}
    <nav>{#each Object.entries(tabs) as [name,label]}<button class="btn" class:pri={name===current} onclick={()=>{tab=name;message=''}}>{label}</button>{/each}</nav>
  {/if}
  {#if message}<div role="status">{message}</div>{/if}
  {#if current==='general'}<General {rerun}/>
  {:else if current==='model'}
    <label>全局默认识别渠道<select value={settings.defaultChannel} onchange={event=>save({defaultChannel:event.currentTarget.value as Channel})}>{#each channels as channel}<option value={channel}>{CH[channel].name}</option>{/each}</select></label>
    <Recog/>
  {:else if current==='audio'}
    <label>全局默认麦克风<select value={settings.defaultMic} onchange={event=>save({defaultMic:event.currentTarget.value})}><option value="">系统默认</option>{#each app.mics as mic}<option>{mic}</option>{/each}</select></label>
    <label>语音输入期间<select bind:value={options.privacy}><option value="smart">智能暂停 · 共用麦克风</option><option value="mic">始终暂停转写麦克风</option><option value="none">保持转写</option><option value="all">暂停全部实时转写</option></select></label>
    <Audio/>
  {:else if current==='input'}
    <label>保存语音输入历史<input type="checkbox" checked={settings.inputHistory} onchange={event=>{save({inputHistory:event.currentTarget.checked});void refresh().catch(fail)}}></label>
    <small>关闭后仅在内存中保留最近一次结果，不删除已有记录。</small>
    <label>识别渠道<select value={settings.followChannel?'':settings.channel} onchange={event=>save(event.currentTarget.value?{channel:event.currentTarget.value as Channel}:{followChannel:true})}>
      <option value="">跟随全局（{CH[settings.defaultChannel].name}）</option>{#each app.info!.channels as channel}<option value={channel}>{CH[channel].name}</option>{/each}
    </select></label>
    <Output/><Audio/>
  {:else if current==='keys'}
    <Keys/><h3>转写快捷键 · 留空禁用</h3>
    {#each keys as key,index}<label>{shortcuts[index]}<input bind:value={keys[index]} placeholder="已禁用"></label>{/each}
    <button class="btn pri" disabled={!keys.length} onclick={()=>studio('keys',keys).then(()=>message='快捷键已保存').catch(fail)}>应用快捷键</button>
  {:else if current==='access'}
    <h2>云端音频上传 · 全局授权</h2><small>语音输入、渠道对比、实时转写和文件转写共用授权。撤销只影响后续任务，正在运行的任务请手动结束。</small>
    <label><strong>{grant?`已授权 · ${grant}`:'未授权'}</strong><button class="btn" onclick={()=>manage(grant?'revoke':'request-access')}>{grant?'撤销授权':'设置授权'}</button></label>
  {:else}
    {@const file = current==='file'}
    <h2>{file?'文件转写':'实时转写'}</h2><small>采集、识别和分段设置从下次任务开始生效。</small>
    <label>识别渠道<select value={file?(options.followFile?'':options.fileChannel):(options.followLive?'':options.channel)} onchange={event=>{
      const value=event.currentTarget.value as Channel;
      if(file){options.followFile=!value;if(value)options.fileChannel=value;}
      else{options.followLive=!value;if(value)options.channel=value;}
    }}><option value="">跟随全局（{CH[settings.defaultChannel].name}）</option>{#each channels as channel}<option value={channel}>{CH[channel].name}</option>{/each}</select></label>
    {#if !file}
      <label>麦克风<select bind:value={options.mic}><option value="@default">跟随全局（{settings.defaultMic||'系统默认'}）</option><option value="">系统默认</option>{#each app.mics as mic}<option>{mic}</option>{/each}</select></label>
      <label>自动输入分隔<select bind:value={options.separator}><option value="newline">换行</option><option value="space">空格</option><option value="none">无</option></select></label>
      <h3>字幕和显示</h3>
      <div class="preview" style:background={captionBackground(options)} style:color={options.foreground} style:font-size="{options.font}px">字幕效果预览</div>
      <label>自动隐藏 · {options.hideSeconds} 秒<input type="range" min="0.5" max="30" step="0.5" bind:value={options.hideSeconds}></label>
      <label>背景颜色<input type="color" bind:value={options.background}></label>
      <label>字体颜色<input type="color" bind:value={options.foreground}></label>
      <label>字号 · {options.font}px<input type="range" min="14" max="54" bind:value={options.font}></label>
      <label>背景不透明度 · {options.opacity}%<input type="range" min="0" max="100" bind:value={options.opacity}></label>
      <label>字幕行数<input type="number" min="1" max="6" bind:value={options.lines}></label>
    {/if}
    <h3>转写共用 · 分段与显示</h3>
    <label>静音断句（毫秒）<input type="number" min="250" max="3000" step="50" bind:value={options.silence}></label>
    <label>单段最长时间（秒）<input type="number" min="5" max="60" bind:value={options.maxSeconds}></label>
    <label>优先断句字数<input type="number" min="20" max="300" bind:value={options.maxChars}></label>
    <label>补全中文句末标点<input type="checkbox" bind:checked={options.punctuation}></label>
    <label>显示时间戳<input type="checkbox" bind:checked={options.times}></label>
    <label>显示来源<input type="checkbox" bind:checked={options.speakers}></label>
    <label>保存分轨录音（Opus）<input type="checkbox" bind:checked={options.saveAudio}></label>
    {#if !file}
      <h3>本地记录</h3>
      <label>下次开始时清理过期历史与录音<select bind:value={options.days}><option value={0}>永久保留</option>{#each [7,30,90] as days}<option value={days}>{days} 天</option>{/each}</select></label>
      <p>{folder}</p><button class="btn" onclick={()=>directory('folder').catch(fail)}>选择目录</button> <button class="btn" onclick={()=>directory('default-folder').catch(fail)}>恢复默认目录</button>
      <small>切换目录不会迁移旧记录。</small>
    {/if}
  {/if}
</div>
<style>
  .settings{overflow:auto;min-width:0;padding-right:6px;overflow-wrap:anywhere}nav{display:flex;gap:6px;flex-wrap:wrap;margin-bottom:18px}
  label{display:flex;align-items:center;justify-content:space-between;border-bottom:1px solid var(--line);gap:10px;padding:10px 0}small,.settings :global(.sub){display:block;color:var(--fg2);margin:6px 0 12px}.settings :global(.row){padding-block:10px;min-height:0;flex-wrap:wrap}.settings :global(h2){font-size:18px;margin:16px 0 6px}.settings :global(h3){font-size:14px;margin:16px 0 10px;color:var(--accent)}.settings :global(select){max-width:100%}label select{max-width:65%}.preview{padding:12px;border-radius:12px;text-align:center}input[type=number]{width:100px}input[type=color]{padding:0;width:45px}p{margin:12px 0}
</style>
