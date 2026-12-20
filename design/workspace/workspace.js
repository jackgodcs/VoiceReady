const icons = {
  mic:'M9 5a3 3 0 0 1 6 0v7a3 3 0 0 1-6 0z M5 10v2a7 7 0 0 0 14 0v-2M12 19v3M9 22h6',
  wave:'M3 10v4M7 6v12M12 2v20M17 7v10M21 10v4', file:'M5 2h9l5 5v15H5zM14 2v6h5M9 12v5M12 11v7M15 13v3',
  history:'M3 4v6h6M3 10a9 9 0 1 1 1 7M12 7v5l3 2', settings:'M3 7h5m4 0h9M3 17h10m4 0h4M8 4h4v6H8zM13 14h4v6h-4z',
  panel:'M3 4h18v16H3zM9 4v16',down:'M6 9l6 6 6-6',right:'M9 6l6 6-6 6',back:'M20 12H4m7-7-7 7 7 7',
  moon:'M20 15a9 9 0 0 1-11-11 9 9 0 1 0 11 11z',sun:'M17 12a5 5 0 1 1-10 0 5 5 0 1 1 10 0M12 2v2m0 16v2M2 12h2m16 0h2M5 5l1 1m12 12 1 1M5 19l1-1M18 6l1-1',
  screen:'M2 4h20v13H2zM12 17v3M8 20h8', cc:'M2 4h20v16H2zM10 10a2.6 2.6 0 1 0 0 4M18 10a2.6 2.6 0 1 0 0 4',
  box:'M12 2l9 5v10l-9 5-9-5V7zM3 7l9 5 9-5M12 12v10',pause:'M8 5v14M16 5v14',stop:'M6 6h12v12H6z',play:'M6 4l13 8-13 8z',
  check:'M3 4h18v16H3zM7 12l3 3 7-7',more:'M5 12h.1M12 12h.1M19 12h.1',copy:'M8 8h13v13H8zM16 5V3H3v13h2',
  export:'M12 3v12m-5-5 5 5 5-5M4 15v6h16v-6',close:'M6 6l12 12M18 6 6 18',target:'M5 3l15 10-7 1-3 7z',
  upload:'M12 15V3M6 9l6-6 6 6M4 15v6h16v-6',calendar:'M3 5h18v16H3zM3 10h18M8 3v4M16 3v4',edit:'M4 16L17 3l4 4L8 20l-5 1zM14 6l4 4',
  lock:'M5 10h14v11H5zM8 10V7a4 4 0 0 1 8 0v3M12 14v3'
};
const icon = name => name ? `<svg viewBox="0 0 24 24" aria-hidden="true" stroke="currentColor" fill="${['stop','play'].includes(name)?'currentColor':'none'}" stroke-width="${['more','pause'].includes(name)?3.5:1.75}" stroke-linecap="round" stroke-linejoin="round"><path d="${icons[name]}"/></svg>` : '';
const esc = value => String(value).replaceAll('&','&amp;').replaceAll('<','&lt;').replaceAll('>','&gt;').replaceAll('"','&quot;');
const button = (title,action,symbol='',style='') => `<button class="${style}" data-do="${action}" title="${esc(title)}" aria-label="${esc(title)}">${icon(symbol)}${style.includes('icon')?'':esc(title)}</button>`;
const pad = value => String(value).padStart(2,'0');
const clock = seconds => [Math.floor(seconds/3600),Math.floor(seconds/60)%60,seconds%60].map(pad).join(':');
const shell = document.querySelector('#shell'), popup = document.querySelector('#popup'), toast = document.querySelector('#toast');
const pages = {mic:'语音输入',wave:'实时转写',file:'文件转写',history:'历史记录',settings:'设置'};
const groups = {general:'通用',model:'识别与模型',audio:'音频设备',keys:'快捷键',mic:'语音输入',wave:'转写',privacy:'云端授权'};
const channels = ['微信离线','豆包离线','豆包（云端）','千问（云端）'];
const devices = ['系统默认设备','耳机麦克风','会议麦克风'];
const config = {model:'微信离线',device:devices[0],waveModel:'跟随全局',micModel:'跟随全局',fileModel:'跟随全局',waveDevice:'跟随全局',micDevice:'跟随全局',waveSource:'麦克风 + 系统声音',micSource:'麦克风',app:'会议客户端',output:'自动输入到光标',sync:'智能暂停',history:false,save:false,size:'22',hide:'2',split:'700',follow:true,theme:'浅色',times:true,names:true,titles:true,format:'TXT'};
const samples = [
  ['电脑声音','我们先看一下新版工作台。用户在开会时，最常用的是实时转写和悬浮字幕。'],
  ['电脑声音','如果中途切到其他页面，也应该能看到会议还在录制。'],
  ['我','可以把任务状态放到底部，随时暂停或回到转写。这样切换页面就不用担心丢失内容了。'],
  ['电脑声音','那历史记录呢？一天开好几次会，列表会不会太长？'],
  ['我','按日期整理就好。重要的会议可以单独归档，普通讨论留在当天。'],
  ['电脑声音','好的，导出时也保留每次讨论的时间和来源，方便回看。']
];
const day = new Date();
const dateName = offset => {const date = new Date(day);date.setDate(day.getDate()-offset);return `${date.getMonth()+1}月${date.getDate()}日`;};
const dayLabel = offset => ['今天','昨天'][offset] || dateName(offset);
let serial=0;
function record(type,title,time,duration,offset,content){
  return {id:++serial,type,title,time,duration,offset,lines:content.map(([speaker,text],index)=>({speaker,text,at:index*9}))};
}
const records = [
  record('wave','产品体验评审','14:30',332,0,samples.slice(0,4)),
  record('file','用户访谈 · 第三期.mp4','13:05',1240,0,[['文件','平时我会用快捷键记下临时想法，再把重要的几句放进项目笔记。'],['文件','如果能直接选中想要的段落一起导出，就不需要来回复制了。']]),
  record('wave','设计同步','11:20',905,0,[['我','今天先统一图标和间距，深色模式也一起检查。'],['电脑声音','建议把常用操作放在标题栏右侧。']]),
  record('wave','项目晨会','09:15',1015,0,[['电脑声音','本周先完成桌面端的界面原型。'],['我','下午安排一次评审，重点看转写和历史记录。']]),
  record('wave','周会纪要','16:20',2592,1,[['我','下周一继续跟进访谈结果。']]),
  record('file','设计分享会.wav','11:00',1860,2,[['文件','今天分享的是如何设计清晰的桌面应用导航。']]),
  record('wave','需求整理','09:30',824,3,[['我','确认每个模块的配置边界。']])
];
let page='wave',group='general',filter='all',query='',detail='',recent=true,collapsed=false,caption=false,target=false,dictating=false,fileName='',fileId=0,mode='',scope=0,precise=0,notification,grants=[],pending='';
let task=records[0],paused=false,elapsed=0;
let lastInput=null;
const opened=new Set([task.id]);
let chosen=new Set(),captionUntil=0;
const get = id => records.find(item=>item.id===Number(id));
const key = item => item.type==='file'||item.solo?`one${item.id}`:item.type+item.offset;
const label = item => item.solo||item.type==='file'?item.title:`${dayLabel(item.offset)}的${pages[item.type]}`;
const collection = () => records.filter(item=>key(item)===(page==='history'?detail:page==='file'?`one${fileId}`:'wave0')).reverse();
const resolve = name => config[name]==='跟随全局'?config[name.endsWith('Model')?'model':'device']:config[name];
const model = type => resolve(type+'Model');
const duration = list => list.reduce((sum,item)=>sum+item.duration,0);
const stamp = (item,line) => clock((Number(item.time.slice(0,2))*3600+Number(item.time.slice(3,5))*60+Number(item.time.slice(6))+line.at)%86400);
const setting = (title,field) => `<div class="setting"><span>${title}</span>${field}</div>`;
const toggle = name => `<input type="checkbox" data-config="${name}" aria-label="${name}" ${config[name]?'checked':''}>`;
function select(name,options,title,symbol){
  const control=`<select data-config="${name}" aria-label="${title}">${options.map(value=>`<option ${config[name]===value?'selected':''} value="${value}">${value==='跟随全局'?`跟随全局（${resolve(name)}）`:value}</option>`).join('')}</select>`;
  return symbol?`<label class="pick" title="${title}">${icon(symbol)}${resolve(name)}${icon('down')}${control}</label>`:control;
}
function notify(text){clearTimeout(notification);toast.textContent=text;notification=setTimeout(()=>toast.textContent='',2600);}
function modal(title,body,drawer=false){
  popup.className=drawer?'drawer':'';
  popup.innerHTML=`<div class="row"><h2 class="grow">${esc(title)}</h2>${button('关闭','close','close','icon')}</div>${body}`;
  if(!popup.open)popup.showModal();
}
function buckets(list){
  const result=new Map();
  for(const item of list){if(!result.has(key(item)))result.set(key(item),[]);result.get(key(item)).push(item);}
  return [...result.values()];
}
function cards(list,mini=false){
  return buckets(list).slice(0,mini?6:Infinity).map(items=>{
    const item=items[0];
    return `<button class="list ${page==='history'&&detail===key(item)?'on':''}" data-do="detail:${key(item)}">${icon(item.type)}<span class="grow">${esc(label(item))}<small>${item.type==='file'||item.solo?`${dayLabel(item.offset)} ${item.time}`:items.length+' 次'} · ${clock(duration(items))}</small></span>${mini?'':icon('right')}</button>`;
  }).join('')||'<div class="empty">暂无记录</div>';
}
function sidebar(){
  return `<aside><div class="brand"><img src="../../app/src/assets/voiceready.svg" alt=""><span>VoiceReady</span>${button('折叠或展开导航','collapse','panel','icon')}</div>
  ${Object.keys(pages).slice(0,4).map(name=>`<button title="${pages[name]}" aria-label="${pages[name]}" class="${page===name?'on':''}" data-do="go:${name}">${icon(name)}<span>${pages[name]}</span>${task?.type===name?'<i class="dot hot"></i>':''}</button>`).join('')}
  <hr><div class="label row"><span class="grow">最近转写</span>${button('展开或收起最近转写','recent',recent?'down':'right','icon')}</div><div class="recent">${recent?cards(records.filter(item=>item.type!=='mic'),true):''}</div>
  <button class="bottom ${page==='settings'?'on':''}" data-do="go:settings" aria-label="设置" title="设置">${icon('settings')}<span>设置</span></button></aside>`;
}
function wave(active){
  return `<div class="wave ${active?'':'still'}">${Array.from({length:90},(_,index)=>`<i style="background:hsl(${193+index*1.43} 88% 67%);height:${8+Math.abs(Math.cos(index*1.6)*Math.sin(index*.18))*87}%;animation-delay:-${index%7*.21}s"></i>`).join('')}</div>`;
}
function controls(type){
  const source=config[type+'Source']||'';
  return `<div class="tools">${type!=='file'?select(type+'Source',['麦克风','系统声音','指定应用',...(type==='wave'?['麦克风 + 系统声音','麦克风 + 指定应用']:[])],'音频来源','mic'):''}
  ${select(type+'Model',['跟随全局',...channels],'识别渠道','box')}${source.includes('指定')?select('app',['会议客户端','浏览器'],'指定应用','screen'):''}<span class="grow"></span>
  ${type==='wave'?button(target?'已锁定光标':'光标输入','target','target',target?'on':'btn'):''}</div>`;
}
function consoleBar(type){
  const running=task?.type===type;
  return `<div class="console"><div><div class="state"><i class="dot ${running&&!paused?'hot':''}"></i>${running?paused?'已暂停':type==='file'?'文件转写中':'正在转写':task?'其他任务运行中':'准备就绪'}</div><div class="time" id="clock">${clock(running?task.duration:0)}</div></div>${wave(running&&!paused)}<div class="row">${running?button(paused?'继续':'暂停','pause',paused?'play':'pause')+button('结束','stop','stop','stop'):task?button('返回任务','go:'+task.type,'back'):button('开始转写','start:'+type,'play','primary')}</div></div>`;
}
function speech(item){
  const exact=mode==='lines'&&scope===item.id||precise===item.id;
  const chunks=[];
  item.lines.forEach((line,index)=>{
    const previous=chunks.at(-1);
    if(!exact&&previous?.speaker===line.speaker&&line.at-previous.last<15){previous.text+=line.text;previous.last=line.at;}
    else chunks.push({...line,index,last:line.at});
  });
  return chunks.map(line=>`<div class="speech"><div class="speaker">${mode==='lines'&&scope===item.id?checkbox(line.index):''}<span class="avatar ${line.speaker==='我'?'mine':''}">${icon(line.speaker==='我'?'mic':item.type==='file'?'file':'screen')}</span>${line.speaker}<small>${item.type==='file'?clock(line.at):stamp(item,line)}</small>${exact&&!mode?button('编辑','edit:'+item.id+':'+line.index,'edit'):''}</div><p>${esc(line.text)}</p></div>`).join('')||'<div class="empty">正在等待模拟语音…</div>';
}
const checkbox = id => `<input type="checkbox" aria-label="选择第 ${id} 项" data-select="${id}" ${chosen.has(id)?'checked':''}>`;
function inputResults(){
  const items=config.history?records.filter(item=>key(item)==='mic0'):lastInput?[lastInput]:[];
  return `<div class="date row"><strong>${config.history?'今天的输入':'最近一次输入'}</strong><small>${config.history?`${dateName(0)} · ${items.length} 次`:'仅临时显示，不保存到历史'}</small><span class="grow"></span>${config.history&&items.length?button('查看历史','detail:mic0','history'):''}</div>
    ${items.map(item=>`<div class="block row input-result"><small>${item.time}</small><p class="grow">${esc(item.lines[0].text)}</p>${button('复制输入结果','copyInput:'+item.id,'copy','icon')}</div>`).join('')||`<div class="block empty">${config.history?'今天还没有保存的输入':'完成一次语音输入后，结果会显示在这里'}</div>`}`;
}
function transcript(){
  const items=collection();
  return `<div class="scroll" id="body"><div class="date row">${page==='wave'?`<strong>今天</strong><small>${dateName(0)}</small>`:''}<small>${items.length} 次 · 累计 ${clock(duration(items))}</small><span class="grow"></span>${mode?button('全选','all','check'):button(items.every(item=>opened.has(item.id))?'全部折叠':'全部展开','expand','down')+button('多选','multi','check')}</div>
  ${items.map(item=>`<section class="block"><div class="session">${mode==='sessions'?checkbox(item.id):''}<button class="title grow ${task===item?'active':''}" data-do="fold:${item.id}">${icon(opened.has(item.id)?'down':'right')}${item.time}<span class="clip">${esc(item.title)}</span></button>${task===item?`<span class="pill">${paused?'已暂停':'转写中'}</span>`:`<small>${clock(item.duration)}</small>`}${!mode?button('选择段落','lines:'+item.id,'check','icon')+button('更多操作','more:'+item.id,'more','icon'):''}</div>${opened.has(item.id)?speech(item):''}</section>`).join('')||'<div class="empty">开始转写后，新的内容会追加到这里。</div>'}</div>
  ${items.length?`<div class="actions row">${mode?`${button('取消多选','cancel')}<small>已选 ${chosen.size} ${mode==='lines'?'段':'次'}</small>`:`<label>${toggle('follow')} 自动跟随</label>${button('精确编辑','precise:'+items.at(-1).id,'edit','optional')}`}<div class="grow"></div>${button(mode?'复制所选':'复制本次','copy','copy','btn')}${button(mode?'导出所选':'导出本次','export','export','primary')}${mode?'':button('更多范围','range','down','icon')}</div>`:''}`;
}
function historyList(){
  const list=records.filter(item=>filter==='all'||item.type===filter);
  const matches=new Set(list.filter(item=>[label(item),item.title,...item.lines.map(line=>line.text)].join(' ').toLowerCase().includes(query.toLowerCase())).map(key));
  return cards(list.filter(item=>matches.has(key(item))));
}
function settings(name){
  const card=body=>`<div class="card">${body}</div>`;
  if(name==='general')return card(setting('外观主题',select('theme',['浅色','深色'],'主题'))+setting('关闭窗口','隐藏至托盘'))+'<small>交互原型 · 所有数据仅在当前页面内模拟，刷新可重置。</small>';
  if(name==='model')return card(setting('默认识别渠道',select('model',channels,'默认识别渠道'))+setting('微信离线','已就绪 · 100 MB')+setting('豆包离线','已就绪 · 190 MB')+setting('渠道对比',button('查看示例','compare','wave','btn')));
  if(name==='audio')return card(setting('默认麦克风',select('device',devices,'默认麦克风'))+setting('语音输入期间',select('sync',['智能暂停','始终暂停麦克风','保持转写'],'音频协同')))+'<small>智能暂停只影响共用的麦克风，不暂停系统声音。</small>';
  if(name==='keys')return card(['长按说话','开始 / 结束','暂停 / 继续','悬浮字幕','打开工作台'].map((title,index)=>setting(title,`<kbd>${['右 Ctrl','Ctrl + Alt + R','Ctrl + Alt + S','Ctrl + Alt + L','Ctrl + Alt + T'][index]}</kbd>`)).join(''))+'<small>示例快捷键，不注册系统热键。</small>';
  if(name==='privacy')return `<p class="muted">仅模拟授权，不采集或上传音频。刷新后清空所有授权。</p>${grants.length?card(grants.map((grant,index)=>setting(`${grant.key}<br><small>${grant.period}</small>`,button('撤销','revoke:'+index,'','danger'))).join('')):'<div class="empty">暂无已记忆的云端授权</div>'}`;
  const common=setting('识别渠道',select(name+'Model',['跟随全局',...channels],'模块渠道'))+(name==='file'?'':setting('麦克风',select(name+'Device',['跟随全局',...devices],'模块麦克风')));
  if(name==='mic')return card(common+setting('输出方式',select('output',['自动输入到光标','复制到剪贴板'],'输出方式'))+setting('保存语音输入历史',toggle('history')));
  return card(common)+(name==='wave'?`<h3>字幕和分段</h3>${card(setting('字幕字号',select('size',['18','22','26','32'],'字幕字号'))+setting('自动隐藏（秒）',select('hide',['2','5','10'],'自动隐藏'))+setting('停顿断句（毫秒）',select('split',['500','700','1000'],'停顿断句'))+setting('保存分轨录音',toggle('save')))}<h3>文件转写</h3>${settings('file')}`:'')+'<small>识别与采集配置在下次任务生效。</small>';
}
function content(){
  if(page==='wave')return controls(page)+consoleBar(page)+transcript();
  if(page==='mic')return `<div class="scroll"><div class="row wrap">${controls(page)}<span class="grow"></span>${button('渠道对比','compare','wave','btn')}</div><div class="hero input-hero"><button class="orb" data-do="dictate" title="模拟语音输入">${icon('mic')}</button><h2>${dictating?'正在模拟语音输入…':'长按右 Ctrl 说话'}</h2><small>点击麦克风${dictating?'结束':'体验'}模拟输入 · 不调用设备</small>${wave(dictating)}</div>${inputResults()}</div>`;
  if(page==='file')return `${controls(page)}<div class="row wrap" style="margin-top:16px"><strong class="grow clip">${esc(fileName)}</strong>${fileName&&task?.type!=='file'?button('更换文件','choose','file','btn'):''}</div><input hidden id="file" type="file" accept="audio/*,video/*">${fileName?consoleBar('file')+(fileId?transcript():'<small>仅展示文件名，不读取文件内容。转写进度和结果使用模拟数据。</small>'):`<div class="hero file"><div class="orb" style="display:inline-flex">${icon('upload')}</div><h2>拖入音频或视频文件</h2><p class="muted">只使用文件名，不读取文件内容</p><br>${button('选择文件','choose','file','primary')} ${button('使用示例文件','sample','','btn')}</div>`}${task?.type==='file'?`<progress id="progress" max="30" value="${task.duration}" style="width:100%"></progress>`:''}`;
  if(page==='history')return detail?transcript():`<div class="tabs">${['all','mic','wave','file'].map(name=>button(pages[name]||'全部','filter:'+name,'',filter===name?'on':'')).join('')}</div><input type="search" id="search" value="${esc(query)}" placeholder="搜索标题或转写正文"><div id="results" class="scroll">${historyList()}</div>`;
  return `<div class="scroll settings"><div class="tabs">${Object.entries(groups).map(([name,title])=>button(title,'group:'+name,'',name===group?'on':'')).join('')}</div><h3>${groups[group]}</h3>${settings(group)}</div>`;
}
function render(reset=false){
  const old=document.querySelector('.scroll')?.scrollTop||0;
  const current=page==='history'&&detail?collection()[0]:null;
  document.documentElement.classList.toggle('dark',config.theme==='深色');
  shell.className=collapsed?'slim':'';
  shell.innerHTML=sidebar()+`<main><header>${current?button('返回历史','go:history','back','icon'):''}<h1 class="grow clip">${esc(current?label(current):pages[page])}</h1>${page==='wave'?button('悬浮字幕','caption','cc',caption?'on':'btn'):''}${['wave','mic','file'].includes(page)?button('快捷设置','drawer','settings','btn'):''}${button('切换主题','theme',config.theme==='浅色'?'moon':'sun','icon')}</header>${content()}</main>
  <footer><span class="dot ok"></span>${dictating?'模拟输入中':'语音输入就绪'}<span class="muted optional"> · 右 Ctrl</span><div class="grow"></div>${task?`<i class="dot hot"></i>${button(`${pages[task.type]}${paused?'已暂停':'中'}`,'go:'+task.type)}<span id="timer">${clock(task.duration)}</span>${button(paused?'继续任务':'暂停任务','pause',paused?'play':'pause','icon')}${button('结束任务','stop','stop','icon')}`:''}<div class="grow"></div><span class="muted">交互原型 · 模拟数据</span></footer>${caption?`<div class="caption" style="font-size:${config.size}px">${esc(task?.lines.at(-1)?.text||'等待新字幕…')}</div>`:''}`;
  if(Date.now()>captionUntil)document.querySelector('.caption')?.remove();
  const scroll=document.querySelector('.scroll');
  if(scroll&&!reset)scroll.scrollTop=old;
}
function clearSelection(){mode='';scope=0;precise=0;chosen.clear();}
function navigate(next,id=''){
  page=next;detail=id;clearSelection();
  if(id&&collection().length)opened.add(collection().at(-1).id);
  render(true);
}
function showDrawer(){modal(pages[page]+'设置',settings(page),true);}
function chooseFile(name){if(task?.type==='file')return;fileName=name;fileId=0;clearSelection();render();}
function authorization(type){
  const source=type==='file'?'文件':config[type+'Source'];
  return [pages[type],model(type),source,source.includes('麦克风')&&resolve(type+'Device'),source.includes('指定')&&config.app].filter(Boolean).join(' · ');
}
function start(type,allowed=false){
  if(task&&type!=='mic')return notify('请先结束当前任务');
  const identity=authorization(type);
  if(!allowed&&model(type).includes('云端')&&!grants.some(grant=>grant.key===identity)){
    pending=type;
    modal('云端识别授权',`<p style="margin:20px 0">${identity}</p><p class="muted">正式使用时，音频将发送至所选云端服务。本原型仅演示授权流程，不发送音频。</p><div class="card">${['仅本次任务','本次软件运行期间','始终允许此范围'].map((period,index)=>`<label class="setting">${period}<input type="radio" name="period" value="${period}" ${index===1?'checked':''}></label>`).join('')}</div><div class="row end">${button('取消','close')}${button('确认并开始','allow','','primary')}</div>`);return;
  }
  if(type==='mic'){dictating=true;render();return;}
  const time=new Date().toTimeString().slice(0,5);
  task=record(type,type==='file'?fileName:'实时转写',time,0,0,[]);
  task.source=config.waveSource;task.mic=resolve('waveDevice');
  records.unshift(task);elapsed=0;paused=false;clearSelection();
  if(type==='file')fileId=task.id;
  opened.clear();opened.add(task.id);render();follow();
}
function follow(){const area=document.querySelector('#body');if(area&&task?.type===page&&config.follow&&!mode)area.scrollTop=area.scrollHeight;}
function finish(){
  if(!task)return;
  if(!task.lines.length){records.splice(records.indexOf(task),1);if(task.type==='file')fileId=0;notify('没有模拟正文，未保留空记录');}
  else notify('已保存至本页模拟历史');
  task=null;paused=false;target=false;caption=false;
  if(detail&&!collection().length)detail='';render();
}
function selected(){
  if(mode==='lines')return [{...get(scope),lines:get(scope).lines.filter((line,index)=>chosen.has(index))}];
  if(mode==='sessions')return collection().filter(item=>chosen.has(item.id));
  return scope?[get(scope)]:collection().slice(-1);
}
function formatText(items,format){
  if(format==='JSON')return JSON.stringify(items.map(item=>({title:config.titles?item.title:undefined,lines:item.lines.map(line=>({text:line.text,speaker:config.names?line.speaker:undefined,seconds:config.times?line.at:undefined}))})),null,2);
  const subtitle=['VTT','SRT'].includes(format);
  const timestamp=seconds=>clock(seconds)+(format==='SRT'?',000':'.000');
  let offset=0,count=0;
  return (format==='VTT'?'WEBVTT\n\n':'')+items.map(item=>{
    const title=!subtitle&&config.titles?`${format==='MD'?'## ':''}${item.time} ${item.title}\n\n`:'';
    const text=item.lines.map((line,index)=>{
      const startTime=offset+line.at;
      const endTime=Math.min(offset+(item.lines[index+1]?.at??item.duration),startTime+6);
      const prefix=subtitle?`${++count}\n${timestamp(startTime)} --> ${timestamp(Math.max(startTime+1,endTime))}\n`:config.times?`[${item.type==='file'?clock(line.at):stamp(item,line)}] `:'';
      return prefix+(config.names?line.speaker+'：':'')+line.text;
    }).join('\n\n');
    offset+=item.duration;return title+text;
  }).join('\n\n');
}
function output(copy=false){
  if(mode&&!chosen.size)return notify('请先选择内容');
  const items=selected();
  const amount=items.reduce((sum,item)=>sum+item.lines.length,0);
  if(!amount){popup.close();scope=0;return notify('暂无可导出的正文');}
  if(copy){
    const text=formatText(items,'TXT');popup.close();
    const fallback=()=>modal('请选择并复制正文',`<textarea readonly>${esc(text)}</textarea>`);
    if(navigator.clipboard)navigator.clipboard.writeText(text).then(()=>notify(`已复制 ${amount} 段`)).catch(fallback);else fallback();
    if(!mode)scope=0;return;
  }
  const subtitle=['VTT','SRT'].includes(config.format);
  modal('导出转写内容',`<p class="muted" style="margin-top:10px">${items.length} 次转写 · ${amount} 个段落 · 模拟数据</p><div class="card">${setting('导出格式',select('format',['TXT','MD','SRT','VTT','JSON'],'导出格式'))}${subtitle?'':setting('保留分段标题',toggle('titles'))+setting('保留时间戳',toggle('times'))}${setting('保留说话来源',toggle('names'))}${items.length>1?setting('每次转写分别导出',toggle('separate')):''}</div><div class="row end">${button('取消','close')}${button('下载示例文件','download','export','primary')}</div>`);
}
function download(){
  const items=selected();
  for(const list of config.separate?items.map(item=>[item]):[items]){
    const link=document.createElement('a');
    link.href=URL.createObjectURL(new Blob([formatText(list,config.format)],{type:'text/plain;charset=utf-8'}));
    link.download=`VoiceReady-${list[0].id}.${config.format.toLowerCase()}`;link.click();setTimeout(()=>URL.revokeObjectURL(link.href),3000);
  }
  popup.close();if(!mode)scope=0;notify('已请求下载示例文件');
}
function more(item){
  modal(item.title,[['复制本次','copy','copy'],['导出本次','export','export'],['选择段落','lines','check'],['精确编辑','precise','edit'],['重命名','rename','edit'],...(item.type==='wave'&&item!==task?[[item.solo?'归入当天记录':'独立为一条记录','solo','calendar']]:[]),...(item!==task?[['删除本次','delete','close']]:[])].map(([title,action,symbol])=>button(title,action+':'+item.id,symbol,'menu')).join(''));
}
document.addEventListener('click',event=>{
  const control=event.target.closest('[data-do]');if(!control)return;
  const [action,value,index]=control.dataset.do.split(':');
  const item=get(value);
  if(control.closest('dialog'))popup.close();
  switch(action){
    case 'close':if(!mode)scope=0;return;
    case 'go':return navigate(value);
    case 'detail':return navigate('history',value);
    case 'collapse':collapsed=!collapsed;break;
    case 'recent':recent=!recent;break;
    case 'theme':config.theme=config.theme==='浅色'?'深色':'浅色';break;
    case 'group':group=value;break;
    case 'filter':filter=value;break;
    case 'drawer':return showDrawer();
    case 'caption':caption=!caption;captionUntil=Date.now()+Number(config.hide)*1000;break;
    case 'target':target=!target;notify(target?'已模拟锁定光标，不会向其他应用输入':'已取消模拟光标锁定');break;
    case 'choose':return document.querySelector('#file').click();
    case 'sample':return chooseFile('项目例会录音.wav');
    case 'start':return start(value);
    case 'allow':{
      const period=popup.querySelector(':checked').value;
      if(period!=='仅本次任务')grants.push({key:authorization(pending),period});
      return start(pending,true);
    }
    case 'revoke':grants.splice(Number(value),1);break;
    case 'copyInput':{
      const text=(item||lastInput).lines[0].text;
      const fallback=()=>modal('请选择并复制正文',`<textarea readonly>${esc(text)}</textarea>`);
      return navigator.clipboard?navigator.clipboard.writeText(text).then(()=>notify('已复制输入结果')).catch(fallback):fallback();
    }
    case 'dictate':
      if(!dictating)return start('mic');
      dictating=false;
      lastInput=record('mic','快捷输入',new Date().toTimeString().slice(0,8),6,0,[['我',['请整理今天下午的会议记录。','记得把评审意见发给设计组。','明天上午十点再确认一次进度。'][serial%3]]]);
      if(config.history)records.unshift(lastInput);
      break;
    case 'compare':return modal('渠道对比 · 示例','<div class="card"><div class="setting">微信离线<br>请整理今天下午的会议记录。</div><div class="setting">豆包离线<br>请整理今天下午的会议记录。</div></div>');
    case 'pause':paused=!paused;break;
    case 'stop':return finish();
    case 'fold':if(opened.has(item.id))opened.delete(item.id);else opened.add(item.id);break;
    case 'expand':{
      const expand=!collection().every(entry=>opened.has(entry.id));
      collection().forEach(entry=>expand?opened.add(entry.id):opened.delete(entry.id));break;
    }
    case 'more':return more(item);
    case 'range':return modal('操作范围',button('多选转写会话','multi','check','menu')+button('选择本次段落','lines:'+collection().at(-1).id,'check','menu')+button('复制全部','copyall','copy','menu')+button('导出全部','exportall','export','menu'));
    case 'precise':precise=precise===item.id?0:item.id;opened.add(item.id);break;
    case 'lines':case 'multi':clearSelection();mode=item?'lines':'sessions';if(item){scope=item.id;opened.add(item.id);}break;
    case 'all':case 'copyall':case 'exportall':{
      if(action!=='all'){clearSelection();mode='sessions';}
      chosen=new Set(mode==='lines'?get(scope).lines.map((line,position)=>position):collection().map(entry=>entry.id));
      if(action!=='all'){render();return output(action==='copyall');}break;
    }
    case 'cancel':clearSelection();break;
    case 'copy':case 'export':if(!mode)scope=item?.id||0;return output(action==='copy');
    case 'download':return download();
    case 'solo':item.solo=!item.solo;notify(item.solo?'已独立归档，可在历史记录查看':'已归入当天记录');if(detail)detail=key(item);break;
    case 'rename':case 'edit':return modal(index===undefined?'重命名':'编辑段落',`<textarea>${esc(index===undefined?item.title:item.lines[index].text)}</textarea>${button('保存','save:'+value+(index===undefined?'':':'+index),'','primary')}`);
    case 'save':{
      const text=popup.querySelector('textarea').value.trim();if(!text)return notify('内容不能为空');
      if(index===undefined)item.title=text;else item.lines[index].text=text;break;
    }
    case 'delete':return modal('删除这次模拟记录？',`<p style="margin:16px 0">${esc(item.title)} · 其他会话不受影响。</p>${button('取消','close')}${button('删除','remove:'+value,'','danger')}`);
    case 'remove':records.splice(records.indexOf(item),1);if(lastInput===item)lastInput=null;if(fileId===item.id)fileId=0;if(detail&&!collection().length)detail='';break;
  }
  render();
});
document.addEventListener('change',event=>{
  const field=event.target;
  if(field.id==='file'&&field.files[0])return chooseFile(field.files[0].name);
  if(field.dataset.select){const id=Number(field.dataset.select);if(field.checked)chosen.add(id);else chosen.delete(id);render();return;}
  const name=field.dataset.config;if(!name)return;
  config[name]=field.type==='checkbox'?field.checked:field.value;
  if(name==='format')return output();
  if(task&&['waveModel','waveSource','waveDevice','device','model','fileModel','app'].includes(name))notify('已更新下次任务配置，当前任务保持不变');
  render();
});
document.addEventListener('input',event=>{if(event.target.id==='search'){query=event.target.value;document.querySelector('#results').innerHTML=historyList();}});
document.addEventListener('dragover',event=>event.preventDefault());
document.addEventListener('drop',event=>{event.preventDefault();if(page==='file'&&event.dataTransfer.files[0])chooseFile(event.dataTransfer.files[0].name);});
popup.addEventListener('cancel',()=>{if(!mode)scope=0;});
setInterval(()=>{
  if(Date.now()>captionUntil)document.querySelector('.caption')?.remove();
  if(!task||paused)return;
  const micMuted=dictating&&task.type==='wave'&&task.source?.includes('麦克风')&&(config.sync==='始终暂停麦克风'||config.sync==='智能暂停'&&config.micSource==='麦克风'&&resolve('micDevice')===task.mic);
  if(micMuted&&task.source==='麦克风')return;
  task.duration++;elapsed++;
  for(const node of document.querySelectorAll('#timer,#clock'))node.textContent=clock(task.duration);
  const progress=document.querySelector('#progress');if(progress)progress.value=task.duration;
  if(task.type==='file'&&task.duration>=30)return finish();
  if(elapsed%5===2&&task.lines.length<samples.length){
    const [speaker,text]=samples[task.lines.length];
    task.lines.push({speaker:task.type==='file'?'文件':task.source==='麦克风'?'我':micMuted||!task.source?.includes('麦克风')?'电脑声音':speaker,text,at:task.duration});
    captionUntil=Date.now()+Number(config.hide)*1000;
    if(task.type===page&&!mode&&!popup.open){render();follow();}
    else if(caption){
      document.querySelector('.caption')?.remove();
      shell.insertAdjacentHTML('beforeend',`<div class="caption" style="font-size:${config.size}px">${esc(text)}</div>`);
    }
  }
},1000);
task.source=config.waveSource;task.mic=resolve('waveDevice');
render();
