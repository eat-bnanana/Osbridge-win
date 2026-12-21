const { invoke } = window.__TAURI__.core;
const tr={
zh:{overview:'概览',send:'发送文件',history:'传输记录',settings:'设置',workspace:'工作区',help:'使用帮助',heroTitle:'文件，直接抵达。',heroCopy:'选择附近设备，拖入文件，Osbridge 会通过局域网直接完成传输。',sendFiles:'发送文件',nearby:'附近设备',nearbyHint:'自动发现同一网络中的 Osbridge 设备',scanAgain:'重新扫描',recent:'最近传输',recentHint:'文件只在局域网内传递',viewAll:'查看全部',chooseDevice:'选择接收设备',addFiles:'添加文件',destination:'接收设备',destinationHint:'请选择同一局域网内的设备',addFilesHint:'支持多选，也可以直接拖入窗口',dropHere:'拖拽文件到这里',dropHint:'或点击按钮从电脑中选择',startSend:'开始发送　→',historyHint:'查看发送和接收记录',settingsHint:'管理本机名称、网络访问和接收偏好',deviceName:'本机名称',deviceNameHint:'其他设备会看到这个名称',save:'保存',appearance:'外观',appearanceHint:'选择应用的颜色外观',language:'语言',languageHint:'界面语言',saveLocation:'文件保存位置',chooseFolder:'选择文件夹',openFolder:'打开文件夹',autoReceive:'自动接收',autoReceiveHint:'只自动接收已发现设备发来的文件',networkAccess:'网络访问',firewallHint:'需要允许应用通过 UDP 48922 和 TCP 48921 通信',recheck:'重新检测',firewallSettings:'打开防火墙设置',startup:'开机启动',startupHint:'登录 Windows 后自动启动 Osbridge',tray:'系统托盘',trayHint:'关闭窗口后继续在托盘运行',about:'关于',checkUpdate:'检查更新',online:'在线',offline:'离线',noDevices:'暂未发现其他设备',noDevicesHint:'请确认两台电脑连接同一个网络并打开 Osbridge。',noRecords:'还没有传输记录',sent:'已发送',received:'已接收',failed:'失败',transferring:'传输中',deleted:'本地文件已删除',open:'打开所在文件夹',retry:'重新发送',deleteRecord:'删除记录',deleteFile:'删除本地文件',clear:'清空记录',selectPeer:'选择设备后即可发送文件',incoming:'想发送文件',accept:'接收',reject:'拒绝',keepBoth:'保留两个文件',overwrite:'覆盖',cancel:'取消',close:'关闭',yes:'确定',helpTitle:'使用帮助',helpBody:'1. 两台电脑连接同一局域网并打开 Osbridge。\n2. 选择对方设备。\n3. 拖入或选择文件后开始发送。\n4. 对方确认后，文件会保存到设定目录。',chooseFolderTitle:'选择保存文件夹',noNetwork:'当前没有可用网络，请连接 Wi-Fi 或以太网。',deviceOffline:'目标设备已离线，请重新选择设备。',sendFailed:'传输中断，请检查网络后重试。',sendDone:'文件传输完成。',updateLatest:'当前已是最新版本',updateFailed:'暂时无法检查更新，请稍后重试。',updateAvailable:'发现新版本',localAddress:'本机地址',listening:'局域网已连接',scanning:'正在扫描设备',nameSaved:'本机名称已更新',deleteConfirm:'这会删除磁盘上的文件，记录仍会保留。',deleteMissing:'本地文件已不存在。',deleteSuccess:'本地文件已删除。',deleteFailure:'无法删除本地文件，请检查权限后重试。',permission:'Osbridge 没有访问该文件夹的权限，请检查权限后重试。',transfers:'文件',size:'大小',saveTo:'保存位置',noPeer:'未选择接收设备',noFiles:'请先添加文件',recently:'刚刚',system:'跟随系统',light:'浅色',dark:'深色',zhName:'中文',enName:'English',networkFailure:'Osbridge 无法通过局域网通信，请在 Windows 防火墙中允许本应用，并放行 UDP 48922 和 TCP 48921。',willSend:'将发送到',files:'个文件',confirmClear:'确定清空传输记录吗？本地文件不会被删除。',unknownSender:'局域网设备'},
en:{overview:'Overview',send:'Send files',history:'Transfer history',settings:'Settings',workspace:'WORKSPACE',help:'Help',heroTitle:'Files, delivered directly.',heroCopy:'Choose a nearby device, add files, and transfer them directly over your local network.',sendFiles:'Send files',nearby:'Nearby devices',nearbyHint:'Discovering Osbridge devices on this network',scanAgain:'Scan again',recent:'Recent transfers',recentHint:'Files stay on your local network',viewAll:'View all',chooseDevice:'Choose a receiver',addFiles:'Add files',destination:'Receiver',destinationHint:'Choose a device on the same local network',addFilesHint:'Select multiple files or drop them into the window',dropHere:'Drop files here',dropHint:'or choose files from your computer',startSend:'Start transfer　→',historyHint:'View sent and received files',settingsHint:'Manage device name, network access, and receiving preferences',deviceName:'Device name',deviceNameHint:'This name is shown to nearby devices',save:'Save',appearance:'Appearance',appearanceHint:'Choose the app appearance',language:'Language',languageHint:'Interface language',saveLocation:'Save location',chooseFolder:'Choose folder',openFolder:'Open folder',autoReceive:'Auto receive',autoReceiveHint:'Automatically receive files from discovered devices only',networkAccess:'Network access',firewallHint:'Allow UDP 48922 and TCP 48921 through Windows Firewall',recheck:'Check again',firewallSettings:'Open firewall settings',startup:'Launch at sign-in',startupHint:'Start Osbridge when you sign in to Windows',tray:'System tray',trayHint:'Keep Osbridge running after closing the window',about:'About',checkUpdate:'Check for updates',online:'Online',offline:'Offline',noDevices:'No other devices found',noDevicesHint:'Check that both computers use the same network and have Osbridge open.',noRecords:'No transfers yet',sent:'Sent',received:'Received',failed:'Failed',transferring:'Transferring',deleted:'Local file deleted',open:'Show in folder',retry:'Send again',deleteRecord:'Delete record',deleteFile:'Delete local file',clear:'Clear history',selectPeer:'Choose a device to send files',incoming:'wants to send a file',accept:'Receive',reject:'Decline',keepBoth:'Keep both',overwrite:'Overwrite',cancel:'Cancel',close:'Close',yes:'Confirm',helpTitle:'How to use Osbridge',helpBody:'1. Connect both computers to the same local network and open Osbridge.\n2. Choose the other device.\n3. Drop or select files, then start the transfer.\n4. After approval, files are saved to the selected folder.',chooseFolderTitle:'Choose a save folder',noNetwork:'No network connection is available. Connect to Wi-Fi or Ethernet.',deviceOffline:'The destination is offline. Choose another device.',sendFailed:'Transfer interrupted. Check the network and try again.',sendDone:'Transfer complete.',updateLatest:'You are using the latest version',updateFailed:'Unable to check for updates. Try again later.',updateAvailable:'A new version is available',localAddress:'This device',listening:'Local network connected',scanning:'Scanning for devices',nameSaved:'Device name updated',deleteConfirm:'This removes the file from disk. Its transfer record will remain.',deleteMissing:'The local file no longer exists.',deleteSuccess:'Local file deleted.',deleteFailure:'Unable to delete the file. Check folder permissions and try again.',permission:'Osbridge cannot access this folder. Check folder permissions and try again.',transfers:'files',size:'Size',saveTo:'Save to',noPeer:'No receiver selected',noFiles:'Add files first',recently:'Just now',system:'System',light:'Light',dark:'Dark',zhName:'Chinese',enName:'English',networkFailure:'Osbridge cannot communicate on the local network. Allow the app through Windows Firewall and open UDP 48922 and TCP 48921.',willSend:'Sending to',files:'files',confirmClear:'Clear transfer history? Local files will remain.',unknownSender:'LAN device'}
};
const extraTr = {
  zh: {
    enterChat:'进入聊天室',
    chat: '聊天室', chatTitle: '局域网聊天室', chatHint: '消息会发送给当前在线的附近设备', chatMembers: '附近设备',
    chatYou: '本机', chatNoMessages: '开始聊天', chatNoMessagesHint: '发送一条消息给附近在线设备。',
    chatNoDevices: '当前没有在线设备', chatNoDevicesHint: '设备上线后即可向附近设备发送消息。',
    chatPlaceholder: '输入消息…', chatBroadcast: '发送给所有在线设备', chatSend: '发送',
    chatSending: '发送中', chatFailed: '发送失败', chatMemberCount: '{count} 位成员',
    clipboardTitle: '发送剪贴板', clipboardHint: '文本、图片、PDF 或复制的文件', clipboardRefresh: '刷新',
    clipboardSend: '发送剪贴板', clipboardShortcut: '快捷键 Ctrl+Shift+V', clipboardEmpty: '剪贴板为空',
    clipboardUnsupported: '当前剪贴板内容暂不支持发送', clipboardFiles: '个文件',
    clipboardKindEmpty: '空', clipboardKindText: '文本', clipboardKindImage: '图片',
    clipboardKindPdf: 'PDF', clipboardKindFiles: '文件', clipboardKindUnsupported: '不支持',
    clipboardNoDevice: '请先选择在线设备', clipboardSent: '剪贴板内容已加入发送',
    clipboardFailed: '无法发送剪贴板内容', receivedBannerTitle: '文件已接收',
    receivedBannerHint: '已保存到此设备', openFile: '打开文件', openFolderAction: '打开所在文件夹',
    dismiss: '关闭', noReceivedPath: '找不到该文件的保存位置'
  },
  en: {
    enterChat:'Enter chat room',
    chat: 'Chat', chatTitle: 'Local network chat', chatHint: 'Messages go to nearby devices that are online',
    chatMembers: 'Nearby devices', chatYou: 'This device', chatNoMessages: 'Start a conversation',
    chatNoMessagesHint: 'Send a message to nearby devices that are online.',
    chatNoDevices: 'No devices are online', chatNoDevicesHint: 'Nearby devices can join when they come online.',
    chatPlaceholder: 'Write a message…', chatBroadcast: 'Send to all online devices', chatSend: 'Send',
    chatSending: 'Sending', chatFailed: 'Failed to send', chatMemberCount: '{count} members',
    clipboardTitle: 'Send clipboard', clipboardHint: 'Text, images, PDFs, or copied files',
    clipboardRefresh: 'Refresh', clipboardSend: 'Send clipboard', clipboardShortcut: 'Shortcut Ctrl+Shift+V',
    clipboardEmpty: 'The clipboard is empty', clipboardUnsupported: 'This clipboard content cannot be sent',
    clipboardFiles: 'files', clipboardKindEmpty: 'Empty', clipboardKindText: 'Text',
    clipboardKindImage: 'Image', clipboardKindPdf: 'PDF', clipboardKindFiles: 'Files',
    clipboardKindUnsupported: 'Unsupported', clipboardNoDevice: 'Choose an online device first',
    clipboardSent: 'Clipboard content added to transfer', clipboardFailed: 'Unable to send clipboard content',
    receivedBannerTitle: 'File received', receivedBannerHint: 'Saved on this device',
    openFile: 'Open file', openFolderAction: 'Open containing folder', dismiss: 'Dismiss',
    noReceivedPath: 'The saved location could not be found'
  }
};
let state={settings:{},peers:[],records:[],chat_messages:[],unread_chat_count:0},page='overview',queue=[],selectedPeer=null,busy=false,busyChat=false,clipboardBusy=false,clipboardSnapshot=null,receivedFile=null,currentReceive=null,receiveQueue=[],toastTimer;
const $=id=>document.getElementById(id), esc=s=>String(s??'').replace(/[&<>"']/g,c=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c]));
function lang(){let x=state.settings.language||'system';return x==='en'||(x==='system'&&!navigator.language.toLowerCase().startsWith('zh'))?'en':'zh'}
function t(k){return tr[lang()][k]||extraTr[lang()][k]||k}
function bytes(n){n=Number(n)||0;return n<1024?n+' B':n<1048576?(n/1024).toFixed(1)+' KB':n<1073741824?(n/1048576).toFixed(1)+' MB':(n/1073741824).toFixed(2)+' GB'}
function stamp(v){if(!v)return t('recently');let d=new Date(v);return isNaN(+d)?'':d.toLocaleString(lang()==='en'?'en-US':'zh-CN',{month:'2-digit',day:'2-digit',hour:'2-digit',minute:'2-digit'})}
function toast(msg){$('toast').textContent=msg;$('toast').classList.remove('hidden');clearTimeout(toastTimer);toastTimer=setTimeout(()=>$('toast').classList.add('hidden'),2600)}
function go(to){
  if(!$('page-'+to))return;
  page=to;
  document.querySelectorAll('.page').forEach(x=>x.classList.add('hidden'));
  $('page-'+to).classList.remove('hidden');
  document.querySelectorAll('.nav').forEach(x=>x.classList.toggle('active',x.dataset.page===to));
  $('page-title').textContent=t(to);
  $('content').scrollTop=0;
  if(to==='chat')markChatRead();
  if(to==='send')refreshClipboard();
  render();
}
function applyLanguage(){
  document.documentElement.lang=lang()==='en'?'en':'zh-Hans';
  document.querySelectorAll('[data-i18n]').forEach(n=>{n.textContent=t(n.dataset.i18n)});
  document.querySelectorAll('[data-i18n-placeholder]').forEach(n=>{n.placeholder=t(n.dataset.i18nPlaceholder)});
  document.querySelectorAll('[data-i18n-aria]').forEach(n=>{n.setAttribute('aria-label',t(n.dataset.i18nAria))});
  $('page-title').textContent=t(page);
  $('device-caption').textContent=state.settings.device_name||'';
  $('open-folder').textContent=lang()==='en'?'Open receive folder':'打开接收文件夹';
  $('clear-history').textContent=t('clear');
  $('help-open-top').title=t('help');
  document.querySelectorAll('#appearance option').forEach(o=>o.textContent=t(o.value));
  document.querySelectorAll('#language option').forEach(o=>o.textContent=t(o.value==='en'?'enName':o.value==='zh-Hans'?'zhName':'system'));
  render();
}
function applyAppearance(){let a=state.settings.appearance||'system';document.body.classList.toggle('dark',a==='dark'||(a==='system'&&matchMedia('(prefers-color-scheme: dark)').matches))}
function render(){
  if(!state.settings)return;
  applyAppearance();
  $('service-label').textContent=state.network_error?t('networkFailure'):t(state.peers.some(p=>p.is_online)?'listening':'scanning');
  $('listening-label').textContent=state.is_listening?t('listening'):t('scanning');
  $('network-label').textContent=$('listening-label').textContent;
  $('hero-listening').textContent=state.is_listening?t('listening'):t('scanning');
  $('overview-status').textContent=state.is_listening?t('listening'):t('scanning');
  $('peer-count').textContent=(lang()==='en'?'Nearby devices ':'附近设备 ')+state.peers.filter(p=>p.is_online).length+(lang()==='en'?' devices':' 台');
  $('local-address').textContent=t('localAddress')+'：'+(state.local_ip||'—')+' · TCP 48921';
  $('status-detail').textContent=state.network_error?t('networkFailure'):'';
  renderPeers();
  renderQueue();
  renderHistory();
  renderSettings();
  renderClipboard();
  renderChat();
  renderReceivedBanner();
  updateUnreadBadge();
  updateSendButton();
  $('active-count').classList.toggle('hidden',!busy);
  $('active-count').textContent=busy?'1':'';
}
function deviceCard(p, selectable=false){let online=p.is_online;let mac=['darwin','macos','mac'].includes((p.platform||'').toLowerCase());return `<article class="device-card ${online?'':'offline'} ${selectable&&selectedPeer===p.id?'selected':''}" ${online?`data-peer="${esc(p.id)}"`:''}><img src="assets/${mac?'device-mac.png':'device-windows.png'}"><div><h3>${esc(p.name)}</h3><p>${mac?'Mac':'Windows'} · ${esc(p.host||'')}</p><small style="color:${online?'var(--green)':'var(--orange)'}">${online?t('online'):t('offline')}</small></div>${selectable&&selectedPeer===p.id?'<b class="device-check">✓</b>':''}</article>`}
function renderPeers(){let ps=[...state.peers].sort((a,b)=>Number(b.is_online)-Number(a.is_online)||(a.name||'').localeCompare(b.name||''));$('device-grid').innerHTML=ps.length?ps.map(p=>deviceCard(p)).join(''):`<div class="empty-card card"><img src="assets/empty-devices.png"><div><b>${t('noDevices')}</b><span>${t('noDevicesHint')}</span></div></div>`;$('send-devices').innerHTML=ps.filter(p=>p.is_online).length?ps.filter(p=>p.is_online).map(p=>deviceCard(p,true)).join(''):`<div class="empty-card"><img src="assets/empty-devices.png"><div><b>${t('noDevices')}</b><span>${t('noDevicesHint')}</span></div></div>`;document.querySelectorAll('.device-card[data-peer]').forEach(el=>el.onclick=()=>{selectedPeer=el.dataset.peer;if(page==='overview')go('send');else render()});}
function recordName(filename,id,receivedDone,deleted){
  // Keep duplicate numbers and short extensions visible, but leave dotfiles intact.
  const suffix=filename.match(/(?: \(\d{1,9}\))?\.(?:tar\.)?[^.\s]{1,16}$/iu);
  const split=suffix?.index||filename.length;
  const stem=`<span class="record-stem">${esc(filename.slice(0,split))}</span>`;
  const ext=split<filename.length?`<span class="record-ext">${esc(filename.slice(split))}</span>`:'';
  const title=esc(filename);
  if(receivedDone&&!deleted){
    return `<button type="button" class="record-name" data-action="open-folder" data-id="${esc(id)}" title="${title}" aria-label="${title} · ${t('open')}">${stem}${ext}</button>`;
  }
  return `<span class="record-name${deleted?' deleted-name':''}" title="${title}">${stem}${ext}</span>`;
}
function row(r,compact=false){
  let send=r.direction==='sending'||r.direction==='sent';
  let status=r.status==='failed'?'failed':r.status==='transferring'?'transferring':send?'sent':'received';
  let peer=r.peer_name||r.peerName||'';
  let filename=r.file_name||r.fileName||'';
  let size=r.total_bytes??r.size??0;
  let deleted=r.local_file_deleted||r.localFileDeleted;
  let done=(r.status||'')==='completed';
  let receivedDone=!send&&done&&!!(r.saved_path||r.savedPath);
  let actions='';
  if(receivedDone&&!deleted&&!compact)actions+='<button data-action="open-file" data-id="'+esc(r.id)+'">'+t('openFile')+'</button>';
  if(receivedDone&&!deleted&&!compact)actions+='<button data-action="open-folder" data-id="'+esc(r.id)+'">'+t('open')+'</button>';
  if(receivedDone&&!deleted&&!compact)actions+='<button class="delete-action" data-action="delete-file" data-id="'+esc(r.id)+'">'+t('deleteFile')+'</button>';
  if(send&&r.status==='failed'&&!compact)actions+='<button data-action="retry" data-id="'+esc(r.id)+'">'+t('retry')+'</button>';
  if(!compact)actions+='<button data-action="delete-record" data-id="'+esc(r.id)+'">'+t('deleteRecord')+'</button>';
  let pct=Math.min(100,Math.round(100*(r.transferred_bytes||0)/(size||1)));
  let speed=r.bytes_per_second||0;
  let remaining=speed>0?Math.ceil(Math.max(0,size-(r.transferred_bytes||0))/speed):0;
  let progress=status==='transferring'?'<div class="progress-track"><i style="width:'+pct+'%"></i></div><small>'+pct+'% · '+bytes(speed)+'/s · '+remaining+'s</small>':'';
  const name=recordName(filename,r.id,receivedDone,deleted);
  return '<div class="transfer-row"><div class="file-badge">'+(send?'↑':'↓')+'</div><div class="transfer-info">'+name+'<small>'+t(send?'sent':'received')+' · '+esc(peer)+' · '+bytes(size)+'</small>'+(deleted?'<span class="deleted-marker">'+t('deleted')+'</span>':'')+progress+(actions?'<div class="row-actions">'+actions+'</div>':'')+'</div><div class="transfer-state"><b style="color:'+(status==='failed'?'var(--red)':status==='transferring'?'var(--blue)':'var(--green)')+'">'+t(status)+'</b><small>'+stamp(r.finished_at||r.created_at||r.started_at)+'</small></div></div>';
}
function renderHistory(){
  let records=(state.records||[]).slice().sort((a,b)=>new Date(b.finished_at||b.created_at||b.started_at)-new Date(a.finished_at||a.created_at||a.started_at));
  $('recent-list').innerHTML=records.length?records.slice(0,4).map(r=>row(r,true)).join(''):'<div class="empty-card"><div><b>'+t('noRecords')+'</b></div></div>';
  $('history-list').innerHTML=records.length?records.map(r=>row(r,false)).join(''):'<div class="empty-card"><div><b>'+t('noRecords')+'</b></div></div>';
  document.querySelectorAll('[data-action]').forEach(b=>{
    b.onclick=()=>recordAction(b.dataset.action,b.dataset.id);
    b.onkeydown=e=>{if(e.key==='Enter'||e.key===' '){e.preventDefault();recordAction(b.dataset.action,b.dataset.id)}};
  });
}
function renderQueue(){$('queue-list').innerHTML=queue.map(f=>`<div class="queue-item"><span class="file-badge">▤</span><span title="${esc(f.path)}">${esc(f.name)}</span><small>${bytes(f.size)}</small><button data-remove="${esc(f.path)}" ${busy?'disabled':''}>×</button></div>`).join('');document.querySelectorAll('[data-remove]').forEach(b=>b.onclick=()=>{queue=queue.filter(x=>x.path!==b.dataset.remove);renderQueue();updateSendButton()});$('queue-summary').textContent=queue.length?`${queue.length} ${t('transfers')} · ${bytes(queue.reduce((a,x)=>a+x.size,0))}`:''}
function renderSettings(){let s=state.settings;$('device-name').value=s.device_name||'';$('appearance').value=s.appearance||'system';$('language').value=s.language||'system';$('save-path').textContent=s.download_directory||'';$('auto-receive').checked=!!s.auto_receive;$('launch-login').checked=!!s.launch_at_login;$('keep-tray').checked=!!s.keep_in_tray}
function updateSendButton(){
  let peer=state.peers.find(p=>p.id===selectedPeer&&p.is_online);
  $('send-start').disabled=busy||!peer||!queue.length;
  $('send-start').textContent=busy?(lang()==='en'?'Transferring…':'传输中…'):t('startSend');
  $('step-files').classList.toggle('active',!!peer);
  $('send-target').textContent=peer?t('willSend')+' '+peer.name+' · '+queue.length+' '+t('files'):'';
  $('send-hint').textContent=peer&&queue.length?t('willSend')+' '+peer.name+' · '+queue.length+' '+t('files'):t(peer?'noFiles':'selectPeer');
  updateClipboardButton();
}
function updateUnreadBadge(){
  const count=Math.max(0,Number(state.unread_chat_count)||0);
  const badge=$('chat-unread');
  badge.textContent=count>99?'99+':String(count);
  badge.classList.toggle('hidden',count===0);
}
function markChatRead(){
  state.unread_chat_count=0;
  updateUnreadBadge();
  invoke('mark_chat_read').catch(()=>{});
}
function renderChat(){
  const online=(state.peers||[]).filter(p=>p.is_online);
  const members=[{name:state.settings.device_name||t('chatYou'),platform:t('chatYou'),local:true},...online.map(p=>({name:p.name||t('unknownSender'),platform:['darwin','macos','mac'].includes(String(p.platform||'').toLowerCase())?'Mac':'Windows',local:false}))];
  $('chat-member-count').textContent=t('chatMemberCount').replace('{count}',String(members.length));
  $('chat-members').innerHTML=members.map(m=>'<div class="chat-member"><span class="chat-member-avatar">'+esc((m.name||'?').slice(0,1).toUpperCase())+'</span><div class="chat-member-copy"><b>'+esc(m.name)+'</b><small>'+esc(m.platform)+'</small></div><i class="chat-member-state" aria-hidden="true"></i></div>').join('')+(!online.length?'<div class="chat-empty-members">'+t('chatNoDevicesHint')+'</div>':'');
  const container=$('chat-messages');
  const shouldScroll=container.scrollHeight-container.scrollTop-container.clientHeight<60||page==='chat';
  const messages=Array.isArray(state.chat_messages)?state.chat_messages:[];
  if(!messages.length){
    container.innerHTML='<div class="chat-empty"><b>'+t('chatNoMessages')+'</b><span>'+t('chatNoMessagesHint')+'</span></div>';
  }else{
    container.innerHTML=messages.map(m=>{
      const local=!!m.is_local;
      const status=m.status==='sending'?'<span class="chat-message-status">'+t('chatSending')+'</span>':m.status==='failed'?'<span class="chat-message-status failed">'+t('chatFailed')+'</span>':'';
      return '<article class="chat-message'+(local?' local':'')+'"><div class="chat-message-meta"><span class="chat-message-name">'+esc(local?t('chatYou'):(m.sender_name||t('unknownSender')))+'</span><time>'+stamp(m.sent_at)+'</time></div><div class="chat-bubble">'+esc(m.text||'')+'</div>'+status+'</article>';
    }).join('');
  }
  if(shouldScroll)container.scrollTop=container.scrollHeight;
  const hasOnline=online.length>0;
  $('chat-send').disabled=busyChat||!hasOnline||!$('chat-draft').value.trim();
  $('chat-broadcast-note').textContent=hasOnline?t('chatBroadcast'):t('chatNoDevices');
}
function renderClipboard(){
  const snap=clipboardSnapshot||{kind:'empty',preview:'',item_count:0,byte_count:0};
  const kind=String(snap.kind||'empty').toLowerCase();
  const key='clipboardKind'+kind.charAt(0).toUpperCase()+kind.slice(1);
  $('clipboard-kind').textContent=t(key);
  let detail=String(snap.preview||'').trim();
  if(kind==='empty')detail=t('clipboardEmpty');
  else if(kind==='unsupported')detail=detail||t('clipboardUnsupported');
  else if(kind==='files'){
    const count=Number(snap.item_count)||0;
    detail=(count?count+' '+t('clipboardFiles'):'')+(Number(snap.byte_count)?' · '+bytes(snap.byte_count):'')+(detail?' · '+detail:'');
  }
  $('clipboard-detail').textContent=detail;
  updateClipboardButton();
}
function updateClipboardButton(){
  const peer=state.peers.find(p=>p.id===selectedPeer&&p.is_online);
  const kind=String((clipboardSnapshot||{}).kind||'empty').toLowerCase();
  $('clipboard-send').disabled=busy||clipboardBusy||!peer||!['text','image','pdf','files'].includes(kind);
}
async function refreshClipboard(){
  try{clipboardSnapshot=await invoke('get_clipboard_snapshot');renderClipboard()}
  catch(e){clipboardSnapshot={kind:'unsupported',preview:''};renderClipboard()}
}
async function sendClipboard(){
  const peer=state.peers.find(p=>p.id===selectedPeer&&p.is_online);
  if(!peer){toast(t('clipboardNoDevice'));return}
  if(busy||clipboardBusy)return;
  clipboardBusy=true;
  busy=true;
  render();
  updateClipboardButton();
  try{
    await invoke('send_clipboard',{peerId:peer.id});
    toast(t('clipboardSent'));
    await refresh();
  }catch(e){busy=false;render();toast(t('clipboardFailed')+': '+String(e))}
  finally{clipboardBusy=false;updateClipboardButton()}
}
async function sendChatMessage(){
  const input=$('chat-draft');
  const text=input.value.trim();
  if(!text||busyChat)return;
  if(!(state.peers||[]).some(p=>p.is_online)){toast(t('chatNoDevices'));return}
  if(text.length>4000){toast(t('chatFailed'));return}
  busyChat=true;
  $('chat-send').disabled=true;
  try{
    await invoke('send_chat_message',{text});
    input.value='';
    await refresh();
  }catch(e){toast(String(e))}
  finally{busyChat=false;renderChat();input.focus()}
}
function renderReceivedBanner(){
  const banner=$('received-banner');
  if(!receivedFile){banner.classList.add('hidden');return}
  const name=receivedFile.name||t('received');
  $('received-banner-detail').textContent=name+' · '+t('receivedBannerHint');
  banner.classList.remove('hidden');
}
async function openReceivedFile(){
  if(!receivedFile||!receivedFile.record_id){toast(t('noReceivedPath'));return}
  try{await invoke('open_saved_file',{recordId:receivedFile.record_id})}catch(e){toast(String(e))}
}
async function openReceivedFolder(){
  if(!receivedFile||!receivedFile.record_id){toast(t('noReceivedPath'));return}
  try{await invoke('open_received_folder_for_record',{recordId:receivedFile.record_id})}catch(e){toast(String(e))}
}
function handleReceivedFile(payload){
  receivedFile=payload||null;
  renderReceivedBanner();
  refresh();
}
async function refresh(){
  try{
    const data=await invoke('get_state');
    state={...state,...data,settings:data.settings||state.settings||{},peers:Array.isArray(data.peers)?data.peers:state.peers||[],records:Array.isArray(data.records)?data.records:state.records||[],chat_messages:Array.isArray(data.chat_messages)?data.chat_messages:state.chat_messages||[],unread_chat_count:Number.isFinite(Number(data.unread_chat_count))?Number(data.unread_chat_count):state.unread_chat_count||0};
    applyLanguage();
  }catch(e){toast(String(e))}
}
async function addPath(p){let files=await invoke('collect_files',{path:p});for(const f of files)if(!queue.some(x=>x.path===f.path))queue.push(f)}async function chooseFiles(){let paths=await window.__TAURI__.dialog.open({multiple:true,directory:false});if(!paths)return;for(let p of (Array.isArray(paths)?paths:[paths]))try{await addPath(p)}catch{}if(page!=='send')go('send');renderQueue();updateSendButton()}
async function send(){let peer=state.peers.find(p=>p.id===selectedPeer&&p.is_online);if(!peer){toast(t('deviceOffline'));return}if(!queue.length){toast(t('noFiles'));return}busy=true;render();try{await invoke('send_files',{peerId:peer.id,paths:queue.map(x=>x.path)});}catch(e){busy=false;toast(String(e));render()}}
async function recordAction(action,id){
  let r=state.records.find(x=>x.id===id);
  if(!r)return;
  try{
    if(action==='open-file')await invoke('open_saved_file',{recordId:id});
    else if(action==='open-folder')await invoke('open_received_folder_for_record',{recordId:id});
    else if(action==='delete-record')await invoke('delete_record',{recordId:id});
    else if(action==='delete-file'){
      modal('<h2>'+t('deleteFile')+'？</h2><p>'+t('deleteConfirm')+'</p><div class="modal-actions"><button class="button button-secondary" data-close>'+t('cancel')+'</button><button class="button button-primary" id="delete-confirm">'+t('deleteFile')+'</button></div>');
      $('delete-confirm').onclick=async()=>{
        closeModal();
        try{let result=await invoke('delete_local_file',{recordId:id});toast(result==='missing'?t('deleteMissing'):t('deleteSuccess'))}
        catch(e){toast(t('deleteFailure'))}
        await refresh();
      };
      return;
    }else if(action==='retry'){
      selectedPeer=r.peer_id;
      queue=(r.source_paths||[]).map(p=>({path:p,name:p.split(/[\\\\/]/).pop(),size:0}));
      go('send');
      send();
      return;
    }
    await refresh();
  }catch(e){toast(String(e))}
}
function modal(html){$('modal-body').innerHTML=html;$('modal').classList.remove('hidden');document.querySelectorAll('[data-close]').forEach(b=>b.onclick=closeModal)}function closeModal(){$('modal').classList.add('hidden');if(currentReceive){let x=currentReceive;currentReceive=null;invoke('resolve_receive',{requestId:x.id,accept:false,overwrite:false}).catch(()=>{});setTimeout(showNextReceive,0)}}
function receiveRequest(req){receiveQueue.push(req);showNextReceive()}function showNextReceive(){if(currentReceive||!receiveQueue.length)return;currentReceive=receiveQueue.shift();let req=currentReceive,conflict=req.has_conflict;modal(`<h2>${esc(req.sender_name)} ${t('incoming')}</h2><div class="modal-label"><span>${t('transfers')}</span><b>${esc(req.file_name)}</b></div><div class="modal-label"><span>${t('size')}</span><b>${bytes(req.size)}</b></div><div class="modal-label"><span>${t('saveTo')}</span><b>${esc(req.save_directory)}</b></div>${conflict?`<p>${lang()==='en'?'A file with this name already exists.':'目标目录中已有同名文件。'}</p>`:''}<div class="modal-actions"><button class="button button-secondary" id="receive-reject">${t('reject')}</button><span class="spacer"></span>${conflict?`<button class="button button-secondary" id="receive-both">${t('keepBoth')}</button><button class="button button-primary" id="receive-overwrite">${t('overwrite')}</button>`:`<button class="button button-primary" id="receive-accept">${t('accept')}</button>`}</div>`);let resolve=async(accept,overwrite)=>{let x=currentReceive;currentReceive=null;$('modal').classList.add('hidden');await invoke('resolve_receive',{requestId:x.id,accept,overwrite});showNextReceive()};$('receive-reject').onclick=()=>resolve(false,false);if(conflict){$('receive-both').onclick=()=>resolve(true,false);$('receive-overwrite').onclick=()=>resolve(true,true)}else $('receive-accept').onclick=()=>resolve(true,false)}
document.querySelectorAll('.nav').forEach(b=>b.onclick=()=>go(b.dataset.page));
document.querySelectorAll('[data-go]').forEach(b=>b.onclick=()=>go(b.dataset.go));
$('choose-files').onclick=chooseFiles;
$('send-start').onclick=send;
$('clipboard-refresh').onclick=refreshClipboard;
$('clipboard-send').onclick=sendClipboard;
$('chat-form').onsubmit=e=>{e.preventDefault();sendChatMessage()};
$('chat-draft').oninput=renderChat;
$('chat-draft').onkeydown=e=>{if(e.key==='Enter'&&!e.shiftKey&&!e.isComposing&&e.keyCode!==229){e.preventDefault();sendChatMessage()}};
$('chat-send').onclick=e=>{e.preventDefault();sendChatMessage()};
$('received-open-file').onclick=openReceivedFile;
$('received-open-folder').onclick=openReceivedFolder;
$('received-banner-close').onclick=()=>{receivedFile=null;renderReceivedBanner()};
$('scan-again').onclick=async()=>{await invoke('rescan');await refresh();toast(t('scanAgain'))};
$('rescan-network').onclick=$('scan-again').onclick;
$('open-folder').onclick=$('open-folder-settings').onclick=()=>invoke('open_receive_folder');
$('choose-folder').onclick=async()=>{let p=await window.__TAURI__.dialog.open({directory:true,multiple:false,defaultPath:state.settings.download_directory});if(p)await invoke('set_download_directory',{path:p});refresh()};
$('save-name').onclick=async()=>{await invoke('set_device_name',{name:$('device-name').value});toast(t('nameSaved'));refresh()};
$('appearance').onchange=e=>invoke('set_setting',{key:'appearance',value:e.target.value}).then(refresh);
$('language').onchange=e=>invoke('set_setting',{key:'language',value:e.target.value}).then(refresh);
$('auto-receive').onchange=e=>invoke('set_setting',{key:'auto_receive',value:String(e.target.checked)}).then(refresh);
$('launch-login').onchange=e=>invoke('set_setting',{key:'launch_at_login',value:String(e.target.checked)}).then(refresh);
$('keep-tray').onchange=e=>invoke('set_setting',{key:'keep_in_tray',value:String(e.target.checked)}).then(refresh);
$('firewall-open').onclick=()=>invoke('open_firewall_settings');
$('clear-history').onclick=()=>{
  modal('<h2>'+t('clear')+'</h2><p>'+t('confirmClear')+'</p><div class="modal-actions"><button class="button button-secondary" data-close>'+t('cancel')+'</button><button class="button button-primary" id="clear-confirm">'+t('clear')+'</button></div>');
  $('clear-confirm').onclick=async()=>{closeModal();await invoke('clear_history');refresh()};
};
$('check-update').onclick=async()=>{
  $('update-result').textContent=lang()==='en'?'Checking…':'正在检查…';
  try{let x=await invoke('check_update');$('update-result').textContent=x.message;if(x.url)await invoke('open_url',{url:x.url})}
  catch(e){$('update-result').textContent=t('updateFailed')}
};
$('help-open').onclick=$('help-open-top').onclick=()=>modal('<h2>'+t('helpTitle')+'</h2><p>'+t('helpBody')+'</p><div class="modal-actions"><button class="button button-primary" data-close>'+t('close')+'</button></div>');
$('modal-close').onclick=closeModal;
$('modal').onclick=e=>{if(e.target===$('modal'))closeModal()};
$('drop-zone').onclick=chooseFiles;
$('drop-zone').ondragover=e=>{e.preventDefault();$('drop-zone').classList.add('drag')};
$('drop-zone').ondragleave=()=>$('drop-zone').classList.remove('drag');
$('drop-zone').ondrop=async e=>{e.preventDefault();$('drop-zone').classList.remove('drag');for(const f of [...e.dataTransfer.files]){let p=f.path;if(p)try{await addPath(p)}catch{}}renderQueue();updateSendButton()};
document.addEventListener('keydown',e=>{
  if(e.ctrlKey&&e.shiftKey&&String(e.key).toLowerCase()==='v'){
    const target=e.target;
    if(target instanceof HTMLElement&&(target.isContentEditable||['INPUT','TEXTAREA'].includes(target.tagName)))return;
    e.preventDefault();
    sendClipboard();
  }
});
async function setupEvents(){
  try{
    await window.__TAURI__.event.listen('peers-updated',e=>{state.peers=e.payload;render()});
    await window.__TAURI__.event.listen('history-updated',e=>{state.records=e.payload;renderHistory()});
    await window.__TAURI__.event.listen('chat-updated',e=>{
      const payload=e.payload||{};
      state.chat_messages=Array.isArray(payload.messages)?payload.messages:[];
      state.unread_chat_count=page==='chat'?0:Number(payload.unread_chat_count)||0;
      if(page==='chat'&&Number(payload.unread_chat_count)>0)invoke('mark_chat_read').catch(()=>{});
      renderChat();
      updateUnreadBadge();
    });
    await window.__TAURI__.event.listen('received-file',e=>handleReceivedFile(e.payload));
    await window.__TAURI__.event.listen('incoming-request',e=>receiveRequest(e.payload));
    await window.__TAURI__.event.listen('send-progress',e=>{
      let p=e.payload;
      let r=state.records.find(x=>x.id===p.id);
      if(r)Object.assign(r,p);else state.records.unshift(p);
      renderHistory();
    });
    await window.__TAURI__.event.listen('send-finished',e=>{
      busy=false;
      if(e.payload.ok&&!e.payload.from_clipboard)queue=[];
      toast(e.payload.ok?t('sendDone'):t('sendFailed'));
      refresh();
    });
    await window.__TAURI__.event.listen('network-status',e=>{state.network_error=e.payload.error;render()});
    await window.__TAURI__.event.listen('navigate',e=>go(e.payload));
    await window.__TAURI__.event.listen('tray-check-update',async()=>{go('settings');$('check-update').click()});
    let w=window.__TAURI__.webview.getCurrentWebview();
    await w.onDragDropEvent(e=>{
      if(e.payload.type==='drop'){
        for(const p of e.payload.paths||[])addPath(p).then(()=>{
          if(page!=='send')go('send');
          renderQueue();
          updateSendButton();
        }).catch(()=>{});
      }
    });
  }catch(e){console.error(e)}
}
setupEvents();
refresh();
window.__TAURI__.notification.isPermissionGranted().then(ok=>ok?null:window.__TAURI__.notification.requestPermission()).catch(()=>{});
setTimeout(async()=>{
  try{
    const result=await invoke('check_update');
    if(result.url){
      $('update-result').textContent=result.message;
      toast(result.message);
    }
  }catch{}
},1200);
setInterval(refresh,5000);
