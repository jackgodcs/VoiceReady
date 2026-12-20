<script lang="ts">
  import { onMount } from 'svelte';
  import { emitTo } from '@tauri-apps/api/event';
  import { getCurrentWebview } from '@tauri-apps/api/webview';
  import { getCurrentWindow, availableMonitors, PhysicalPosition, PhysicalSize } from '@tauri-apps/api/window';
  import { app, init, save } from './lib/store.svelte';
  import { call, CH, LOCAL, on, type Channel } from './lib/api';
  import { category, clock, day, groupKey, groupSessions, liveCaptions, preferences, records, studio, timeline, updateDraft, type Devices, type Line, type Session, type Speaker } from './lib/studio';
  import Logo from './lib/Logo.svelte';
  import Wave from './lib/Wave.svelte';
  import Onboard from './pages/Onboard.svelte';
  import Settings from './Settings.svelte';
  import Transcript from './Transcript.svelte';

  const pages:Record<string,string>={input:'语音输入',live:'实时转写',file:'文件转写',history:'历史记录',settings:'设置'};
  const icons:Record<string,string>={input:'M9 5a3 3 0 0 1 6 0v7a3 3 0 0 1-6 0z M5 10v2a7 7 0 0 0 14 0v-2M12 19v3M9 22h6',live:'M3 10v4M7 6v12M12 2v20M17 7v10M21 10v4',file:'M5 2h9l5 5v15H5zM14 2v6h5M9 12v5M12 11v7M15 13v3',history:'M3 4v6h6M3 10a9 9 0 1 1 1 7M12 7v5l3 2',settings:'M3 7h5m4 0h9M3 17h10m4 0h4M8 4h4v6H8zM13 14h4v6h-4z',panel:'M3 4h18v16H3zM9 4v16'};
  const sources:Record<string,string>={mic:'麦克风',system:'系统声音',app:'指定应用',both:'麦克风 + 系统声音',pair:'麦克风 + 指定应用',file:'文件'};
  const previous = JSON.parse(localStorage.getItem('studio-options') || '{}');
  const options = $state<typeof preferences>({...preferences,followLive:!previous.channel,followFile:!previous.fileChannel,...previous});
  let page=$state(localStorage.getItem('workspace-page')||'input'), collapsed=$state(localStorage.getItem('workspace-slim')==='true'), showRecent=$state(localStorage.getItem('workspace-recent')!=='false');
  let tab=$state('general'), onboarding=$state(false), ready=$state(false), hidden=$state(false), quickOpen=$state(false);
  let active=$state(0), task=$state(''), paused=$state(false), busy=$state(false), exiting=false, completed=0;
  let file=$state(''), fileId=$state(0), pid=$state(0), duration=$state(0), total=$state(0), directoryVersion=$state(0);
  let target=$state(false), locking=$state(false), positioning=$state(false), captions=$state(false), clipped=$state(false), inputActive=$state(false);
  let levels=$state({mic:0,system:0,file:0}), live=$state<Line[]>([]), drafts=$state<Line[]>([]), recent=$state<Line[]>([]);
  let devices=$state<Devices>({outputs:[],apps:[],sessions:[],process:false});
  let sessions=$state<Session[]>([]), latest=$state<[number,string]|null>(null), today=$state(day(Date.now()));
  let filter=$state(''), search=$state(''), detail=$state(''), matches=$state<string[]>([]), revision=0, query=0;
  let message=$state(''), drawer:HTMLDialogElement, authorization:HTMLDialogElement, period=$state('runtime');
  let inputNotice=$state(''), inputPaused=$state(false), inputProgress=$state({state:'hidden',text:''});
  const periods={once:'下一次任务',runtime:'本次运行',saved:'长期'};
  type Access={period:keyof typeof periods|null;pending:boolean};
  let access=$state<Access>({period:null,pending:false});
  const grant=$derived(access.period?periods[access.period]:'');
  const hold=$derived(app.info?.holdKeys.find(key=>key.id===app.s?.holdKey)?.name||'');
  const groups=$derived(groupSessions(sessions));
  const key=$derived(page==='history'?detail:page==='file'?String(fileId):'live'+(active&&task==='live'?day(active):today));
  const items=$derived(groups.find(group=>groupKey(group[0])===key)??[]);
  const inputs=$derived(sessions.filter(item=>item.source==='input'&&day(item.id)===today));
  const isFile=$derived(page==='file');
  const source=$derived(page==='input'?app.s?.inputSource||'mic':options.source);
  const hasMic=$derived(['mic','both','pair'].includes(source));
  const processSource=$derived(['app','pair'].includes(source));
  const channelFor=(name:string)=>name==='input'?app.s!.channel:name==='file'?options.followFile?app.s!.defaultChannel:options.fileChannel:options.followLive?app.s!.defaultChannel:options.channel;
  const subtitles=liveCaptions(options,lines=>recent=lines);
  const visible=$derived(positioning || (captions && recent.length>0));
  const feedback=(reason:unknown)=>{message=String(reason)};
  const sendCaption=()=>emitTo('captions','caption-data',{rows:captions?recent.slice(-options.lines):[],options,positioning});
  const groupTitle=(item:Session)=>item.solo||item.source==='file'?item.title:`${day(item.id)===today?'今天':day(item.id)}的${pages[category(item)]}`;

  $effect(()=>{
    localStorage.setItem('workspace-page',page);
    localStorage.setItem('workspace-slim',String(collapsed));
    localStorage.setItem('workspace-recent',String(showRecent));
    localStorage.setItem('studio-options',JSON.stringify(options));
  });
  $effect(()=>{void studio('caption',{visible,through:!positioning&&options.through}).catch(feedback)});
  $effect(()=>{void studio('input-page',ready&&!onboarding&&page==='input').catch(feedback)});
  $effect(()=>{if(visible)void sendCaption().catch(feedback)});
  $effect(()=>{
    const text=search.trim(), current=++query;
    void sessions.length;
    if(!text)return;
    const timer=setTimeout(()=>records<Session[]>('list',{text}).then(list=>{if(current===query)matches=list.map(groupKey)}).catch(feedback),180);
    return ()=>clearTimeout(timer);
  });

  function navigate(next:string,group='',section='general'){
    drawer?.close();page=next;detail=group;tab=section;message='';
  }
  async function refresh(){
    today=day(Date.now());
    const current=++revision;
    const [list,last]=await Promise.all([records<Session[]>('list',{inputs:app.s?.inputHistory}),studio<[number,string]|null>('latest')]);
    if(current!==revision)return;
    sessions=list;latest=last;
    if(detail&&!list.some(item=>groupKey(item)===detail))detail='';
  }
  async function devicesChanged(){
    devices=await studio<Devices>('sources');
    if(!devices.apps.some(entry=>entry[0]===pid))pid=0;
  }
  let accessRevision=0, savingAccess=false, refreshAccess=false;
  async function manage(action:string){
    if(savingAccess){if(action==='access')refreshAccess=true;return;}
    const current=++accessRevision;
    savingAccess=action!=='access';
    try {
      const result=await studio<Access>(action,{period});
      if(current!==accessRevision)return;
      access=result;
    }catch(reason){if(current===accessRevision){authorization.close();feedback(reason)}return;}
    finally{
      if(current===accessRevision)savingAccess=false;
      if(refreshAccess){refreshAccess=false;void manage('access')}
    }
    if(access.pending){if(!authorization.open){period='runtime';authorization.showModal()}}
    else if(!grant||action==='grant'||action==='dismiss')authorization.close();
    if(action==='grant'){
      inputNotice='';message='';
    }
  }
  async function choose(){
    if(task==='file'&&(active||busy))return;
    const path=await studio<string|null>('choose');
    if(path){file=path;fileId=0;}
  }
  async function start(name:string){
    if(busy||active||locking||!app.s)return;
    const fromFile=name==='file';
    if(fromFile&&!file)return feedback('请先选择音视频文件');
    const channel=channelFor(name);
    const title=fromFile?file.split(/[\\/]/).pop()!:'实时转写';
    const process=devices.apps.find(entry=>entry[0]===pid)?.[1]||'';
    busy=true;message='';task=name;
    try{
      const id=await studio<number>('start',{...options,mic:options.mic==='@default'?app.s.defaultMic:options.mic,pid,process,file:fromFile?file:'',title,channel,source:fromFile?'file':options.source});
      if(fromFile)fileId=id;
      if(completed===id)return;
      active=id;paused=false;subtitles.clear();
      await refresh();
    }finally{busy=false}
  }
  async function stop(){
    if(!active||busy)return;
    busy=true;
    try{await studio('stop')}catch(error){busy=false;throw error}
  }
  async function action(name:string){
    if(name==='authorize')return manage('access');
    if(name==='home'){hidden=false;await manage('access')}
    if(name==='studio')navigate('live');
    if(name==='settings'||name==='history'){hidden=false;navigate(name);}
    if(name==='import'){navigate('file');await choose()}
    if(name==='transcribe'){if(active)await stop();else await start('live')}
    if(name==='suspend'&&active&&!busy){await studio('pause',!paused);paused=!paused}
    if(name==='captions'){if(positioning)positioning=false;else captions=!captions}
    if(name==='confirm-exit'&&confirm('结束转写、保存已识别的内容并退出 VoiceReady？')){
      exiting=true;if(active)await stop();else await studio('exit');
    }
  }
  async function lock(){
    locking=true;message=target?'':'请在 10 秒内点击目标程序的文本输入框。';
    try{await studio('target',!target);target=!target;message=target?'已锁定。仅新定稿内容会输入聚焦的目标窗口。':'已停止光标输入'}finally{locking=false}
  }
  async function setup(){
    await init();onboarding=!app.s!.onboarded;
    if(app.info?.platform!=='win')options.source='mic';
    await on<boolean>('input-paused',value=>inputPaused=value);
    const config=await studio<{id:number;keyError:string;paused:boolean;inputPaused:boolean}>('status');
    active=config.id;paused=config.paused;inputPaused=config.inputPaused;message=config.keyError;
    await on<string>('studio-action',name=>{void action(name).catch(feedback)});
    await on('workspace-hide',()=>{drawer.close();hidden=true;app.recording=false});
    await on('input-result',()=>{inputNotice='';void refresh().catch(feedback)});
    await on('settings',()=>inputNotice='');
    await on<string>('input-notice',text=>{inputNotice=text;inputProgress={state:'hidden',text:''}});
    await on<typeof inputProgress>('input-progress',value=>inputProgress=value);
    await on('access-changed',()=>void manage('access'));
    await on<boolean>('input-active',value=>{inputActive=value;if(value){inputNotice='';inputProgress={state:'listen',text:''}}});
    await on('caption-ready',sendCaption);
    await on('caption-positioned',()=>positioning=false);
    await on<string>('studio-error',feedback);
    await on<{session:number;speaker:Speaker;level:number;elapsed:number;total:number}>('studio-level',data=>{
      if(data.session!==active)return;
      levels[data.speaker]=data.level;duration=Math.max(duration,data.elapsed);total=data.total;
    });
    await on<Line>('studio-draft',line=>{
      if(line.session===completed||(line.session!==active&&(active||!busy)))return;
      subtitles.push(line);drafts=updateDraft(drafts,line);
    });
    await on<Line>('studio-line',line=>{
      if(line.session===completed||(line.session!==active&&(active||!busy)))return;
      subtitles.push(line);live=timeline(live,[line]);
      if(live.length>400){live=live.slice(-200);clipped=true;}
    });
    await on<number>('studio-done',async id=>{
      if(id===completed||(active&&id!==active))return;
      completed=id;active=0;paused=target=clipped=false;busy=true;drafts=[];live=[];duration=total=0;levels={mic:0,system:0,file:0};
      if(exiting){await studio('exit');return;}
      await refresh().catch(feedback);busy=false;
      if(!message)feedback(sessions.some(item=>item.id===id)?'转写记录已保存':'未检测到可识别的语音，请检查音频来源。');
    });
    await getCurrentWebview().onDragDropEvent(({payload})=>{
      if(payload.type==='drop'&&!busy&&!(active&&task==='file')){navigate('file');file=payload.paths[0]||'';fileId=0;}
    }).catch(feedback);
    await Promise.all([refresh().catch(feedback),devicesChanged().catch(feedback)]);
    if(active){
      task=sessions.find(item=>item.id===active)?.source==='file'?'file':'live';
      if(task==='file')fileId=active;
      const id=active;
      const data=await records<{rows:Line[]}>('read',{id});
      if(active===id){live=timeline(data.rows,live.filter(line=>!data.rows.some(row=>row.id===line.id)));clipped=data.rows.length===200;}
    }
    ready=true;
    await manage('access');await action((window as any).__action);
  }
  async function bounds(){
    const win=getCurrentWindow(), saved=JSON.parse(localStorage.getItem('workspace-bounds')||'{}');
    if(saved.width && (await availableMonitors()).some(monitor=>saved.x>=monitor.position.x&&saved.x+100<monitor.position.x+monitor.size.width&&saved.y>=monitor.position.y&&saved.y+60<monitor.position.y+monitor.size.height)){
      await win.setSize(new PhysicalSize(saved.width,saved.height));await win.setPosition(new PhysicalPosition(saved.x,saved.y));
    }
    if(saved.maximized)await win.maximize();
    let timer:ReturnType<typeof setTimeout>;
    const remember=()=>{
      clearTimeout(timer);timer=setTimeout(async()=>{
        if(await win.isMinimized())return;
        saved.maximized=await win.isMaximized();
        if(!saved.maximized)Object.assign(saved,await win.outerPosition(),await win.innerSize());
        localStorage.setItem('workspace-bounds',JSON.stringify(saved));
      },250);
    };
    await win.onMoved(remember);await win.onResized(remember);
  }
  onMount(()=>{
    void setup().catch(feedback);void bounds().catch(feedback);
    const timer=setInterval(()=>{
      if(today!==day(Date.now()))void refresh().catch(feedback);
      if(['live','input'].includes(page)&&!document.hidden&&source!=='mic')void devicesChanged().catch(feedback);
    },6000);
    return ()=>{clearInterval(timer);subtitles.clear()};
  });
</script>

<svelte:window onfocus={()=>{hidden=false;if(ready&&!authorization.open)void manage('access')}}/>
{#snippet icon(name:string)}<svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d={icons[name]}/></svg>{/snippet}
{#snippet card(group:Session[])}
  {@const first=group[0]}
  <button class="record" onclick={()=>navigate('history',groupKey(first))}>
    {@render icon(category(first))}<span>{groupTitle(first)}<small>{first.solo||first.source==='file'?new Date(first.id).toLocaleString():`${group.length} 次`} · {clock(group.reduce((sum,item)=>sum+item.duration,0))}</small></span>
  </button>
{/snippet}
{#snippet settings(initial:string, quick:boolean)}
  <Settings {initial} {quick} {options} {grant} {manage} {refresh} folderChanged={()=>{directoryVersion++;fileId=0;detail='';search=''}} rerun={()=>{drawer.close();onboarding=true}}/>
{/snippet}
{#if onboarding}<Onboard done={()=>onboarding=false}/>
{:else if ready && app.s && app.info}
  <div class="workspace" class:collapsed>
    <aside>
      <div class="brand">{#if !collapsed}<Logo/>VoiceReady{/if}<button title="折叠或展开导航" onclick={()=>collapsed=!collapsed}>{@render icon('panel')}</button></div>
      {#each ['input','live','file','history'] as name}
        <button title={pages[name]} class:chosen={page===name} onclick={()=>navigate(name)}>{@render icon(name)}{#if !collapsed}{pages[name]}{/if}{#if active && task===name}<i></i>{/if}</button>
      {/each}
      {#if !collapsed}<hr><button class="muted" onclick={()=>showRecent=!showRecent}>最近转写 <span class="fill"></span>{showRecent?'⌄':'›'}</button>{/if}
      <div class="fill scroll">{#if !collapsed && showRecent}{#each groups.filter(group=>group[0].source!=='input').slice(0,8) as group}{@render card(group)}{/each}{/if}</div>
      <button title="设置" class:chosen={page==='settings'} onclick={()=>navigate('settings')}>{@render icon('settings')}{#if !collapsed}设置{/if}</button>
    </aside>
    <main>
      <header>
        {#if detail}<button class="btn" onclick={()=>navigate('history')}>‹ 返回</button>{/if}
        <div class="heading fill">
          <h1>{detail&&items.length?groupTitle(items[0]):pages[page]}</h1>
          {#if page!=='history'}
            {@const channel=channelFor(page)}
            {@const offline=page!=='settings'&&(channel==='all'?app.s.multi.every(item=>LOCAL[item]):!!LOCAL[channel])}
            {@const status=grant?`云端上传已授权 · ${grant}`:'云端上传未授权'}
            <button class="btn upload" class:allowed={!!grant} class:offline title={`${status}，点击${grant?'查看或撤销':'授权'}`} onclick={()=>grant?authorization.showModal():manage('request-access')}>
              <span aria-live="polite">{offline?'离线免授权':grant?'云端已授权':'云端未授权'}</span>
            </button>
          {/if}
        </div>
        {#if page==='live'||isFile}
          <button class="btn" class:pri={positioning} onclick={()=>positioning=!positioning}>{positioning?'完成调整':'调整字幕位置'}</button>
          {#if !positioning}<button class="btn" class:pri={captions} onclick={()=>action('captions')}>{captions?'关闭字幕':'悬浮字幕'}</button>
            {#if captions}<label><input type="checkbox" bind:checked={options.through}> 鼠标穿透</label>{/if}
          {/if}
        {/if}
        {#if page!=='settings'&&page!=='history'}<button class="btn" onclick={()=>{quickOpen=true;drawer.showModal()}}>{@render icon('settings')} 快捷设置</button>{/if}
        <button title="切换主题" onclick={()=>save({theme:document.documentElement.classList.contains('dark')?'light':'dark'})}>◐</button>
      </header>
      {#if message}<div class="message" role="status"><span class="fill">{message}</span><button onclick={()=>message=''}>×</button></div>{/if}
      {#if page==='settings'}{#if !hidden}{@render settings(tab,false)}{/if}
      {:else if page==='history' && !detail}
        <div class="bar">{#each ['','input','live','file'] as name}<button class="btn" class:pri={name===filter} onclick={()=>filter=name}>{pages[name]||'全部'}</button>{/each}</div>
        <input type="search" placeholder="搜索标题或正文" bind:value={search}>
        <div class="scroll history">{#each groups.filter(group=>(!filter||category(group[0])===filter)&&(!search.trim()||matches.includes(groupKey(group[0])))) as group}{@render card(group)}{:else}暂无匹配记录{/each}</div>
      {:else}
        {#if page!=='history'}
          {@const input=page==='input'}
          {@const channel=channelFor(page)}
          {@const model=app.models[channel]}
          {@const follow=input?app.s.followChannel:isFile?options.followFile:options.followLive}
          <fieldset disabled={input?inputActive:task===page&&(!!active||busy)}>
            {#if isFile}<button class="drop" onclick={()=>choose().catch(feedback)}>{file||'＋ 选择音视频文件，或拖入此窗口'}</button>
            {:else}
              <select aria-label="音频来源" value={source} onchange={event=>{if(input)save({inputSource:event.currentTarget.value});else options.source=event.currentTarget.value}}>
                {#each Object.entries(sources).filter(([name])=>name!=='file'&&(!input||!['both','pair'].includes(name))) as [name,label]}
                  <option value={name} disabled={(name!=='mic'&&app.info.platform!=='win')||(['app','pair'].includes(name)&&!devices.process)}>{label}</option>
                {/each}
              </select>
              {#if hasMic&&!input}<select aria-label="麦克风" bind:value={options.mic}><option value="@default">跟随全局（{app.s.defaultMic||'系统默认'}）</option><option value="">系统默认</option>{#each app.mics as mic}<option>{mic}</option>{/each}</select>{/if}
              {#if processSource}<select aria-label="指定应用" value={input?app.s.inputPid:pid} onchange={event=>{
                const value=Number(event.currentTarget.value);
                if(input)save({inputPid:value,inputProcess:devices.apps.find(item=>item[0]===value)?.[1]||''});else pid=value;
              }}><option value={0}>选择应用及子进程</option>{#each devices.apps as [number,name]}<option value={number}>{devices.sessions.includes(number)?'♫ ':''}{name} · {number}</option>{/each}</select>
              {:else if source!=='mic'}<select aria-label="播放设备" value={input?app.s.playback:options.output} onchange={event=>{if(input)save({playback:event.currentTarget.value});else options.output=event.currentTarget.value}}><option value="">默认播放设备</option>{#each devices.outputs as device}<option value={device.id}>{device.name}</option>{/each}</select>{/if}
            {/if}
            <select aria-label="识别渠道" value={follow?'':channel} onchange={event=>{
              const value=event.currentTarget.value as Channel;
              if(input)save(value?{channel:value}:{followChannel:true});
              else if(isFile){options.followFile=!value;if(value)options.fileChannel=value;}
              else{options.followLive=!value;if(value)options.channel=value;}
            }}><option value="">跟随全局（{CH[app.s.defaultChannel].name}）</option>{#each app.info.channels.filter(engine=>input||engine!=='all') as engine}<option value={engine}>{CH[engine].name}</option>{/each}</select>
            {#if LOCAL[channel]&&model?.state!=='ready'}<button class="btn" disabled={model?.state==='downloading'} onclick={()=>call('model_download',{ch:channel}).catch(feedback)}>{model?.state==='downloading'?`下载中 ${Math.round(model.progress!*100)}%`:'下载模型'}</button>{model?.error||''}{/if}
            <span class="fill"></span>
            {#if input}<button class="btn" onclick={()=>navigate('settings','','model')}>渠道对比</button>{/if}
          </fieldset>
          {#if input}
            <div class="scroll">
              <div class="hero">
                <div class="orb">{@render icon('input')}</div>
                <h2>{inputActive?'正在聆听…':inputProgress.state==='wait'?'正在识别…':inputPaused?'语音快捷键已暂停':`长按 ${hold} 说话`}</h2>
                <small>{inputActive||inputProgress.state==='wait'?CH[channel].name:inputPaused?'请在托盘菜单取消勾选「暂停监听」':app.s.tapShortcut?`也可以点按 ${app.s.tapShortcut.name} 开始输入`:CH[channel].name}</small>
                <Wave level={inputActive?app.level:0} height={48}/>
                {#if inputNotice||inputProgress.text}<div class="message" role="status">{inputNotice||inputProgress.text}</div>{/if}
              </div>
              <div class="bar"><h2 class="fill">{app.s.inputHistory?'今天的输入':'最近一次输入'}</h2>{#if app.s.inputHistory&&inputs.length}<button onclick={()=>navigate('history','input'+today)}>查看历史 ›</button>{:else if !app.s.inputHistory}<small>仅临时显示，不保存到历史</small>{/if}</div>
              {#each app.s.inputHistory?inputs:latest?[{id:latest[0],text:latest[1]}]:[] as result}
                <div class="result"><small>{new Date(result.id).toLocaleTimeString()}</small><p class="fill">{result.text}</p><button class="btn" onclick={()=>navigator.clipboard.writeText(result.text||'').then(()=>feedback('已复制')).catch(feedback)}>复制</button></div>
              {:else}<small>完成语音输入后，结果会显示在这里。</small>{/each}
            </div>
          {:else}
            <div class="console">
              {#if active&&task===page}
                <div><small>{paused?'已暂停':'正在转写'}</small><strong>{clock(duration)}</strong></div>
                <div class="fill"><Wave level={Math.max(...Object.values(levels))} height={54}/></div>
                {#if isFile&&total}<progress value={duration} max={total}></progress>{/if}
                <button class="btn" disabled={busy} onclick={()=>action('suspend').catch(feedback)}>{paused?'继续':'暂停'}</button>
                <button class="btn err" disabled={busy} onclick={()=>stop().catch(feedback)}>{isFile?'取消':'结束'}</button>
              {:else if active}<span class="fill">请先结束当前任务</span><button class="btn" onclick={()=>navigate(task)}>返回{pages[task]}</button>
              {:else}<span>{busy?'处理中…':'准备就绪'}</span><div class="fill"><Wave idle height={46}/></div><button class="btn pri" disabled={busy||locking} onclick={()=>start(page).catch(feedback)}>开始转写</button>{/if}
            </div>
            <div class="bar">
              {#if !isFile&&hasMic}<label>麦克风 <meter value={levels.mic}></meter></label>{/if}
              {#if !isFile&&source!=='mic'}<label>电脑 <meter value={levels.system}></meter></label>{/if}
              <span class="fill"></span><small>{options.saveAudio?'已开启分轨录音':'不保存原始录音'}</small>
              {#if app.info.platform==='win'&&(!active||page===task)}<button class="btn" disabled={busy||locking} onclick={()=>lock().catch(feedback)}>{locking?'等待切换窗口…':target?'停止光标输入':'锁定光标窗口'}</button>{/if}
            </div>
          {/if}
        {/if}
        {#if page!=='input'}{#key `${directoryVersion}:${key}`}<Transcript {items} {active} {live} {drafts} {clipped} {duration} {options} {refresh} {feedback} file={isFile}/>{/key}{/if}
      {/if}
    </main>
    <footer><span class:ok={app.perms.accessibility&&!inputPaused}>● {inputActive?'语音采集中':inputPaused?'语音快捷键已暂停':app.perms.accessibility?`语音输入就绪 · ${hold}`:'需要辅助功能权限'}</span><span class="fill"></span>
      {#if active}<i></i><button onclick={()=>navigate(task)}>{pages[task]} · {paused?'已暂停':clock(duration)}</button><button disabled={busy} onclick={()=>action('suspend').catch(feedback)}>{paused?'继续':'暂停'}</button><button disabled={busy} onclick={()=>stop().catch(feedback)}>结束</button>{/if}
      <span class="fill"></span>VoiceReady · {app.info.version}
    </footer>
  </div>
{:else}<p>{message||'正在加载工作台…'}</p>{/if}
<dialog class="drawer" bind:this={drawer} onclose={()=>quickOpen=false}>
  <header><h2 class="fill">{pages[page]} · 快捷设置</h2><button onclick={()=>drawer.close()}>关闭</button></header>
  {#if quickOpen && ready && !hidden && ['input','live','file'].includes(page)}{@render settings(page,true)}{/if}
</dialog>
<dialog bind:this={authorization} oncancel={()=>manage('dismiss')}>
  <h2>云端音频上传 · 全局授权</h2>
  <p>语音输入、渠道对比、实时转写和文件转写共用此授权。使用云端识别时，麦克风、系统或指定应用的声音、所选文件音频会按你的选择发送给对应服务商。多渠道可能同时发送给多家服务商。</p>
  {#if access.pending}
    <p>有效期内切换渠道和音源不再询问。离线识别不上传音频。允许后请重新触发操作。</p>
    <select aria-label="授权有效期" bind:value={period}><option value="once">仅下一次云端任务</option><option value="runtime">本次软件运行期间</option><option value="saved">长期允许</option></select>
    <button class="btn" onclick={()=>manage('dismiss')}>取消</button> <button class="btn pri" onclick={()=>manage('grant')}>允许</button>
  {:else if grant}
    <p><strong>已授权 · {grant}</strong>。撤销仅影响后续任务，正在运行的任务请手动结束。</p>
    <button class="btn" onclick={()=>authorization.close()}>关闭</button> <button class="btn" onclick={()=>manage('revoke')}>撤销授权</button>
  {/if}
</dialog>

<style>
  .heading.fill{display:flex;align-items:center;gap:12px;flex-basis:max-content}
  .btn.upload{--tone:#994400;flex:none;gap:5px;font-size:12px;font-weight:600;color:var(--tone);border:0;background:none;padding:5px 0;white-space:nowrap}
  .btn.upload::before{content:'';width:6px;height:6px;border-radius:50%;background:currentColor}
  .btn.upload.allowed{--tone:#087347}.btn.upload.offline{--tone:#325c98}
  :global(.dark) .btn.upload{--tone:#ffc57b}:global(.dark) .btn.upload.allowed{--tone:#63e7b4}:global(.dark) .btn.upload.offline{--tone:#a7ceff}
  .btn.upload:hover span,.btn.upload:focus-visible span{text-decoration:underline;text-underline-offset:3px}
  .workspace{height:100vh;display:grid;grid-template-columns:225px minmax(0,1fr);grid-template-rows:minmax(0,1fr) 38px;background:var(--card);font-size:14px}.collapsed{grid-template-columns:68px minmax(0,1fr)}
  main,aside{display:flex;flex-direction:column;min-height:0;min-width:0}aside,footer{background:var(--win)}aside{padding:20px 12px 10px;gap:5px;border-right:1px solid var(--line)}main{padding:24px clamp(20px,3vw,52px) 12px;gap:14px;overflow:auto}header,.bar,footer,.brand,.console,.message,fieldset,.result{display:flex;align-items:center;gap:10px;flex-wrap:wrap}header{margin-bottom:6px}.brand{padding:0 4px 22px;font-size:18px;font-weight:700}.brand button{margin-left:auto}.fill{flex:1;min-width:0;min-height:0}.scroll{overflow:auto;scrollbar-width:thin}h1{font-size:24px;white-space:nowrap;text-overflow:ellipsis;overflow:hidden}h2{font-size:17px}button{display:inline-flex;align-items:center;justify-content:center;gap:8px}button:not(.btn){background:none;border:0;cursor:pointer;color:var(--fg2);padding:7px;border-radius:9px}aside>button:not(.btn),.record{width:100%;justify-content:flex-start;gap:12px;padding:11px 13px;text-align:left}.record span{flex:1;min-width:0;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}.record small,small{display:block;color:var(--fg2);font-size:12px;margin:4px 0}button.chosen:not(.btn),button:not(.btn):hover{background:color-mix(in srgb,var(--accent) 11%,transparent);color:var(--accent)}.record{font-size:13px}.history .record{border-bottom:1px solid var(--line);font-size:15px;padding:15px}.muted{font-size:12px}hr{border:0;border-top:1px solid var(--line);margin:14px 0 3px}i{border-radius:100%;background:var(--err);width:7px;height:7px;flex:none}.collapsed i{display:none}.collapsed .brand{padding-inline:0}.collapsed .brand button{margin:auto}footer{grid-column:1/-1;border-top:1px solid var(--line);font-size:12px;padding:0 18px;color:var(--fg2)}
  fieldset{border:0;min-width:0}fieldset select{max-width:205px}.drop{width:100%;padding:15px!important;border:1px dashed var(--accent)!important;overflow-wrap:anywhere}.console,.hero{background:linear-gradient(110deg,color-mix(in srgb,#599dfc 10%,var(--card)),color-mix(in srgb,#9760ff 11%,var(--card)),color-mix(in srgb,#ff88c0 9%,var(--card)));padding:18px 24px;border-radius:16px;gap:16px}.console strong{font-size:25px;font-variant-numeric:tabular-nums}.console .btn{padding:11px 18px;border-radius:10px}.console .err{background:var(--err);color:white}.hero{text-align:center;margin-bottom:20px;padding:36px 15px 14px}.hero :global(canvas){max-width:300px;margin:auto}.orb{display:grid;place-items:center;margin:0 auto 20px;border-radius:50%;width:74px;height:74px;background:linear-gradient(130deg,#64bcff,#7156fd 65%,#df78e2);color:white;box-shadow:0 0 0 9px #8877ff14}.orb svg{width:34px;height:34px}.result{border-top:1px solid var(--line);padding:14px 0;gap:16px}.result p{user-select:text;white-space:pre-wrap;overflow-wrap:anywhere;font-size:15px}.message{padding:6px 12px;background:var(--card2);border-radius:9px;overflow-wrap:anywhere}.bar{font-size:12px;color:var(--fg2)}meter{width:62px}
  :global(dialog){background:var(--card);color:var(--fg);border:none;margin:auto;padding:24px;width:440px;max-width:95vw;border-radius:16px;box-shadow:var(--shadow);overflow-wrap:anywhere}:global(dialog::backdrop){background:#13162e42}dialog p{margin:16px 0}dialog.drawer{margin:0 0 0 auto;width:480px;height:100%;max-height:100%;border-radius:16px 0 0 16px}dialog.drawer[open]{display:flex;flex-direction:column}.workspace :global(select),.workspace :global(input:not([type=checkbox])),:global(dialog select),:global(dialog input:not([type=checkbox])){background-color:var(--card);border:1px solid var(--line);border-radius:8px;padding:8px 12px;min-width:0;color:var(--fg)}:global(input){accent-color:var(--accent)}
  @media(max-width:960px){.workspace:not(.collapsed){grid-template-columns:190px minmax(0,1fr)}.brand{font-size:15px;gap:5px}.brand :global(img){width:28px;height:28px}main{padding:18px;gap:10px}.console{padding:12px;gap:9px}h1{font-size:20px}}
</style>
