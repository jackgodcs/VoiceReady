<script lang="ts">
  import { tick, untrack } from 'svelte';
  import { convertFileSrc } from '@tauri-apps/api/core';
  import { clock, labels, paragraphs, records, timeline, type Session, type Line, type Track, type preferences } from './lib/studio';

  let { items, active, live, drafts, clipped, duration, options, refresh, feedback, file = false }: {
    clipped: boolean; duration: number;
    items: Session[]; active: number; live: Line[]; drafts: Line[]; options: typeof preferences;
    refresh: () => Promise<void>; feedback: (text: string) => void; file?: boolean;
  } = $props();
  type Data = { rows: Line[]; audio: Track[]; more: boolean };
  let data = $state<Record<number,Data>>({});
  const loading = new Set<number>();
  let expanded = $state<Record<number,boolean>>({});
  let chosen = $state<number[]>([]), mode = $state(''), scope = $state(0), editing = $state(0), text = $state('');
  let rename = $state(0), title = $state(''), exact = $state(0), menu = $state(0);
  let kind = $state('txt'), titles = $state(true), separate = $state(false), follow = $state(true);
  let player = $state<HTMLAudioElement>(), playing = $state(0), track = $state(0), panel = $state<HTMLDivElement>();
  let exportDialog: HTMLDialogElement;
  let requestIds = $state<number[]>([]), lineIds = $state<number[] | null>(null);
  const latest = $derived(items[0]?.id ?? 0);
  let previous = 0;
  const fail = (error: unknown) => feedback(String(error));
  const opened = (id: number) => expanded[id] ?? id === latest;
  const lines = (id: number) => id === active ? timeline(live,drafts) : data[id]?.rows ?? [];

  async function load(id: number, earlier = false) {
    if (loading.has(id)) return;
    loading.add(id);
    try {
      const prior = earlier ? data[id]?.rows ?? [] : [];
      const result = await records<Data>('read',{id,offset:prior.length});
      data[id] = {rows:[...result.rows,...prior],audio:result.audio,more:result.rows.length===200};
    } finally { loading.delete(id); }
  }

  $effect(() => {
    if (active && latest===active && previous!==active) {
      previous=active;
      untrack(()=>{expanded={};select('');follow=true;playing=0});
    }
    for (const item of items) {
      if (item.id !== active && opened(item.id) && !data[item.id]) void load(item.id).catch(fail);
    }
  });
  $effect(() => {
    if (active && latest === active && follow && opened(active) && !mode) {
      void live.length; void drafts.at(-1)?.text;
      void tick().then(() => { if (panel && follow) panel.scrollTop = panel.scrollHeight; });
    }
  });

  function select(next: string, id = 0) {
    mode = next; scope = id; chosen = []; menu = editing = 0;
    if (id) expanded[id] = true;
  }

  async function change(action: string, item: Session) {
    menu = 0;
    if (action === 'delete' && !confirm(`删除「${item.title}」及关联录音？此操作无法撤销。`)) return;
    await records(action,{id:action==='edit'?editing:item.id, text:action==='edit'?text:title,solo:!item.solo});
    if (action==='edit') {
      const row = data[item.id].rows.find(line=>line.id===editing);
      if (row) row.text = text.trim();
    }
    editing = rename = 0;
    await refresh();
  }

  async function seek(id: number, line: Line) {
    playing = id; track = Math.max(0,data[id].audio.findIndex(entry=>entry.speaker===line.speaker));
    await tick();
    if (player) { player.currentTime = line.start/1000; await player.play(); }
  }

  async function output(action: string, id = 0, all = false) {
    menu = 0;
    if (action !== 'save') {
      requestIds = id ? [id] : all || mode==='sessions' ? items.filter(item=>all || chosen.includes(item.id)).map(item=>item.id).reverse() : [scope || latest];
      lineIds = !id && !all && mode==='lines' ? [...chosen] : null;
      if (!requestIds.length || lineIds?.length===0) return feedback('请先选择内容');
    }
    if (action==='export') { exportDialog.showModal(); return; }
    exportDialog.close();
    const batches = separate && action==='save' ? requestIds.map(value=>[value]) : [requestIds];
    for (const ids of batches) {
      const result = await records<string|boolean>(action==='copy'?'copy':'export',{id:ids[0],ids,lines:lineIds,kind,titles,times:options.times,speakers:options.speakers});
      if (!result) return;
      if (typeof result==='string') await navigator.clipboard.writeText(result);
    }
    feedback(action==='copy'?'已复制':'已导出');
  }
</script>

<div class="paper" bind:this={panel} onscroll={({currentTarget})=>follow=currentTarget.scrollHeight-currentTarget.scrollTop-currentTarget.clientHeight<50}>
  {#if items.length}
    <div class="bar">
      <strong>{file?'文件转写':new Date(latest).toLocaleDateString()}</strong>
      <small>{items.length} 次 · {clock(items.reduce((sum,item)=>sum+(item.id===active?duration:item.duration),0))}</small><span class="fill"></span>
      {#if mode}
        <button onclick={()=>chosen=mode==='sessions'?items.map(item=>item.id):lines(scope).filter(line=>line.id).map(line=>line.id)}>全选{mode==='lines'?'已加载段落':''}</button>
        <button onclick={()=>select('')}>取消多选</button>
      {:else}
        {@const allOpen = items.every(item=>opened(item.id))}
        <button onclick={()=>{for(const item of items) expanded[item.id]=!allOpen;}}>{allOpen?'全部折叠':'全部展开'}</button>
        <button onclick={()=>select('sessions')}>多选</button>
      {/if}
    </div>
    {#each [...items].reverse() as item (item.id)}
      {@const id = item.id}
      {@const tracks = data[id]?.audio ?? []}
      {@const precise = exact===id || scope===id}
      <section>
        <div class="bar">
          {#if mode==='sessions'}<input aria-label="选择会话" type="checkbox" bind:group={chosen} value={id}>{/if}
          {#if rename===id}
            <input class="fill" aria-label="记录名称" bind:value={title}><button onclick={()=>change('rename',item).catch(fail)}>保存</button><button onclick={()=>rename=0}>取消</button>
          {:else}
            <button class="fill title" class:accent={active===id} onclick={()=>expanded[id]=!opened(id)}>{opened(id)?'⌄':'›'}　{new Date(id).toLocaleTimeString('zh-CN',{hour12:false})}　{item.title}</button>
            <small>{clock(id===active?duration:item.duration)}</small>
            {#if !mode}
              <button onclick={()=>select('lines',id)}>选择段落</button><button title="更多操作" onclick={()=>menu=menu===id?0:id}>···</button>
            {/if}
          {/if}
        </div>
        {#if menu===id}
          <div class="bar tools">
            <button onclick={()=>output('copy',id).catch(fail)}>复制本次</button><button onclick={()=>output('export',id).catch(fail)}>导出本次</button>
            {#if id!==active}
              <button onclick={()=>{exact=exact===id?0:id;expanded[id]=true;menu=0}}>{exact===id?'退出精确模式':'编辑与定位'}</button>
              <button onclick={()=>{rename=id;title=item.title;menu=0}}>重命名</button>
              {#if !['input','file'].includes(item.source)}<button onclick={()=>change('archive',item).catch(fail)}>{item.solo?'归入当天':'独立归档'}</button>{/if}
              <button class="err" onclick={()=>change('delete',item).catch(fail)}>删除本次</button>
            {/if}
          </div>
        {/if}
        {#if opened(id)}
          {#if id===active && clipped}<small>仅显示最近段落。导出本次包含全部定稿，结束后可加载更早段落。</small>{/if}
          {#if tracks.length}
            {#if playing===id}
              <div class="bar"><select aria-label="录音轨道" bind:value={track}>{#each tracks as entry,index}<option value={index}>{labels[entry.speaker]}</option>{/each}</select>
              <audio controls bind:this={player} src={convertFileSrc(tracks[track].path)}></audio></div>
            {:else}<button onclick={()=>{track=0;playing=id}}>显示录音播放器</button>{/if}
          {/if}
          {#if data[id]?.more}<button onclick={()=>load(id,true).catch(fail)}>加载更早的段落</button>{/if}
          {#each paragraphs(lines(id),precise) as line}
            <article class:draft={!line.id}>
              <div class="bar">
                {#if scope===id && line.id}<input aria-label="选择段落" type="checkbox" bind:group={chosen} value={line.id}>{/if}
                {#if options.speakers}<b class:mine={line.speaker==='mic'}>{labels[line.speaker]}</b>{/if}
                {#if options.times || tracks.length}<button disabled={!tracks.length} onclick={()=>seek(id,line).catch(fail)}>{clock(line.start)}{tracks.length?' ▶':''}</button>{/if}
                {#if exact===id && !mode}<button onclick={()=>{editing=line.id;text=line.text}}>编辑</button>{/if}
              </div>
              {#if editing && editing===line.id}
                <textarea aria-label="编辑段落" bind:value={text}></textarea><button onclick={()=>change('edit',item).catch(fail)}>保存</button><button onclick={()=>editing=0}>取消</button>
              {:else}<p>{line.text}</p>{/if}
            </article>
          {:else}<small>{id===active?'正在聆听，等待语音…':'暂无正文'}</small>{/each}
        {/if}
      </section>
    {/each}
  {:else}<div class="empty">{file?'选择文件后开始转写':'开始转写后，新的内容会追加到这里'}</div>{/if}
</div>
{#if items.length}
  <div class="bar bottom">
    {#if mode}已选 {chosen.length}{:else}
      {#if active===latest}<label><input type="checkbox" bind:checked={follow}> 自动跟随</label>{/if}
      {#if items.length>1}<button onclick={()=>output('copy',0,true).catch(fail)}>复制全部</button><button onclick={()=>output('export',0,true).catch(fail)}>导出全部</button>{/if}
    {/if}
    <span class="fill"></span>
    <button class="btn" onclick={()=>output('copy').catch(fail)}>复制{mode?'所选':'本次'}</button>
    <button class="btn pri" onclick={()=>output('export').catch(fail)}>导出{mode?'所选':'本次'}</button>
  </div>
{/if}
<dialog bind:this={exportDialog}>
  <h2>导出转写内容</h2><small>{requestIds.length} 次转写 {lineIds?`· ${lineIds.length} 段`:''}</small>
  <label>文件格式 <select bind:value={kind}>{#each ['txt','md','srt','vtt','json'] as format}<option value={format}>{format.toUpperCase()}</option>{/each}</select></label>
  {#if requestIds.length>1}<label><input type="checkbox" bind:checked={separate}> 分别选择保存位置</label>{/if}
  {#if !['srt','vtt'].includes(kind)}
    {#if requestIds.length>1 && !separate}<label><input type="checkbox" bind:checked={titles}> 保留分段标题</label>{/if}
    <label><input type="checkbox" bind:checked={options.times}> 时间戳</label>
  {/if}
  <label><input type="checkbox" bind:checked={options.speakers}> 说话来源</label>
  <button class="btn" onclick={()=>exportDialog.close()}>取消</button> <button class="btn pri" onclick={()=>output('save').catch(fail)}>确认导出</button>
</dialog>

<style>
  .paper{flex:1;min-height:130px;overflow:auto;user-select:text;padding-right:6px}.bar{display:flex;align-items:center;gap:9px;flex-wrap:wrap}.fill{flex:1;min-width:0}.title{text-align:left;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;font-size:14px}section,.bottom{border-top:1px solid var(--line);padding:10px 0;margin-top:8px}.bottom{padding-bottom:0}button:not(.btn){border:0;background:none;cursor:pointer;padding:6px;color:var(--fg2)}button:not(:disabled):hover,.accent,b{color:var(--accent)!important}.mine{color:var(--ok)!important}.tools{background:var(--card2);padding:5px;border-radius:9px}article{margin:10px 18px 18px}article .bar{font-size:12px}small,.draft,.empty{color:var(--fg2)}p,textarea{white-space:pre-wrap;overflow-wrap:anywhere;font:15px/1.9 var(--font);width:100%}textarea{height:100px;color:var(--fg);background:var(--card2)}audio{height:32px;flex:1}.empty{text-align:center;margin-top:12%}dialog label{display:block;margin:15px 0}
</style>
