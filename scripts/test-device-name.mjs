// Run with node --test scripts/test-device-name.mjs. No real device settings are used.
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import test from 'node:test';
import {setImmediate} from 'node:timers/promises';
import {runInNewContext} from 'node:vm';

const html = readFileSync(new URL('../ui/index.html', import.meta.url), 'utf8');
const script = readFileSync(new URL('../ui/app.js', import.meta.url), 'utf8');
const noop = () => {};

async function app() {
  const elements = new Map();
  for (const [, id] of html.matchAll(/\bid="([^"]+)"/g)) {
    elements.set(id, {
      value: '', disabled: false, innerHTML: '', textContent: '', selectionStart: 0, selectionEnd: 0,
      focus: noop, scrollIntoView: noop, setSelectionRange(start,end){this.selectionStart=start;this.selectionEnd=end},
      classList: {add: noop, remove: noop, toggle: noop},
      listeners: {},
      addEventListener(event, handler) { this.listeners[event] = handler; }
    });
  }
  const get = id => elements.get(id);
  const events = {};
  const card = {dataset:{peer:'mac'}};
  const chatButtons = new Map(), emojiButtons = new Map();
  const querySelectorAll = selector => {
    if(selector==='.device-card[data-peer]')return [card];
    if(selector==='[data-chat-id]')return [...(get('chat-members')?.innerHTML||'').matchAll(/data-chat-id="([^"]+)"/g)].map(([,chatId])=>{if(!chatButtons.has(chatId))chatButtons.set(chatId,{dataset:{chatId},onclick:null});return chatButtons.get(chatId)});
    if(selector==='[data-emoji]')return [...html.matchAll(/data-emoji="([^"]+)"/g)].map(([,emoji])=>{if(!emojiButtons.has(emoji))emojiButtons.set(emoji,{dataset:{emoji},onclick:null});return emojiButtons.get(emoji)});
    return [];
  };
  const classes = new Set();
  get('open-release').classList = {add:key=>classes.add(key),remove:key=>classes.delete(key),contains:key=>classes.has(key)};
  const calls = [];
  let name = 'Windows PC', poll;
  const backend = {
    get_state: () => ({settings: {device_name: name, appearance: 'light', language: 'zh-Hans'}}),
    set_device_name: args => (name = args.name)
  };
  const tauri = {
    dialog: {open: async () => backend.pick()},
    core: {invoke: async (key, args) => {
      if (key === 'set_device_name') calls.push(args.name);
      return backend[key]?.(args);
    }},
    event: {listen: async (key, callback) => {events[key] = callback}},
    webview: {getCurrentWebview: () => ({onDragDropEvent: noop})},
    notification: {isPermissionGranted: async () => true}
  };
  runInNewContext(script, {
    window: {__TAURI__: tauri, addEventListener: (key,handler)=>{events[key]=handler}}, document: {
      getElementById: get, documentElement: {}, body: {classList: {toggle: noop}},
      addEventListener: noop, querySelectorAll
    },
    setInterval: (callback, ms) => {if (ms === 5000) poll = callback},
    setTimeout: (fn,ms) => {if(ms===1200)events.startup=fn}, clearTimeout: noop
  }, {filename: 'ui/app.js'});
  await setImmediate();
  const input = get('device-name');
  const type = value => {input.value = value; input.oninput()};
  const enter = opts => input.onkeydown({key: 'Enter', preventDefault: noop, ...opts});
  events.navigate({payload: 'settings'});
  assert.equal(input.value, 'Windows PC');
  return {get, events, card, backend, calls, poll, input, type, enter, querySelectorAll, button: get('save-name')};
}

test('draft survives peer broadcasts, periodic refresh, navigation and IME composition', async () => {
  const {get, events, poll, input, type, enter, calls} = await app();
  type('  工作室电脑  ');
  events['peers-updated']({payload: []});
  await poll();
  events.navigate({payload: 'overview'});
  events.navigate({payload: 'settings'});
  assert.equal(input.value, '  工作室电脑  ');
  assert.equal(get('device-caption').textContent, 'Windows PC');
  input.listeners.compositionstart();
  enter();
  input.listeners.compositionend();
  enter({isComposing: true});
  enter({keyCode: 229});
  assert.deepEqual(calls, []);
  enter();
  await setImmediate();
  assert.deepEqual(calls, ['工作室电脑']);
  assert.equal(get('device-caption').textContent, '工作室电脑');
  assert.equal(input.value, '工作室电脑');
  await poll();
  assert.equal(input.value, '工作室电脑');
});

test('blank names and failed writes leave the existing name intact and allow retry', async () => {
  const {get, backend, calls, poll, input, type, button} = await app();
  type('   ');
  await button.onclick();
  assert.deepEqual(calls, []);
  assert.match(get('toast').textContent, /本机名称/);
  type('New PC');
  const save = backend.set_device_name;
  backend.set_device_name = () => {throw new Error('write failed')};
  await button.onclick();
  assert.match(get('toast').textContent, /write failed/);
  assert.equal(button.disabled, false);
  await poll();
  assert.equal(input.value, 'New PC');
  assert.equal(get('device-caption').textContent, 'Windows PC');
  backend.set_device_name = save;
  await button.onclick();
  assert.equal(get('device-caption').textContent, 'New PC');
});

test('late state responses and successive edits do not overwrite a successful save or newer draft', async () => {
  const {get, backend, calls, poll, input, type, enter, button} = await app();
  const oldState = backend.get_state();
  let resolvePoll, resolveSave;
  backend.get_state = () => new Promise(resolve => {resolvePoll = resolve});
  backend.set_device_name = () => new Promise(resolve => {resolveSave = resolve});
  const reading = poll();
  type('Desk');
  const writing = button.onclick();
  assert.equal(button.disabled, true);
  enter();
  assert.deepEqual(calls, ['Desk']);
  type('Desk 2');
  resolveSave('Desk');
  await writing;
  resolvePoll(oldState);
  await reading;
  assert.equal(get('device-caption').textContent, 'Desk');
  assert.equal(input.value, 'Desk 2');
  assert.equal(button.disabled, false);
});

test('update results survive browser failure and the delayed startup check', async () => {
  const {get,events,backend,querySelectorAll}=await app();
  let requests=0;
  backend.check_update=()=>{requests++;return {available:true,latest:'1.5.10'}};
  backend.open_url=()=>{throw new Error('no browser')};
  await get('check-update').onclick();
  await events.startup();
  assert.equal(requests,1);
  assert.equal(get('open-release').classList.contains('hidden'),false);
  await get('open-release').onclick();
  assert.match(get('update-result').textContent,/1\.5\.10/);
  assert.match(get('toast').textContent,/github.com/);
  backend.check_update=()=>({available:false,latest:'1.5.3'});
  await get('check-update').onclick();
  assert.equal(get('open-release').classList.contains('hidden'),true);
  assert.equal(get('check-update').disabled,false);
});

test('a failed background check permits a manual retry', async () => {
  const {get,events,backend}=await app();
  backend.check_update=()=>{throw new Error('offline')};
  await events.startup();
  assert.match(get('update-result').textContent,/无法检查/);
  assert.equal(get('open-release').classList.contains('hidden'),false);
  backend.check_update=()=>({available:true,latest:'2.0.0'});
  await get('check-update').onclick();
  assert.match(get('update-result').textContent,/2\.0\.0/);
});

async function selectPeer(events,card){
  events['peers-updated']({payload:[{is_online:true,id:'mac',name:'Mac',platform:'darwin'}]});
  events.navigate({payload:'overview'});
  card.onclick();
  await setImmediate();
}

test('file selection errors are visible and retry sends only unfinished paths', async () => {
  const {get,events,backend,card}=await app();
  await selectPeer(events,card);
  backend.pick=()=>['missing','A','B','A'];
  backend.collect_files=({path})=>{
    if(path==='missing')throw new Error('moved');
    return [{name:path,path,size:5}];
  };
  const sent=[];
  backend.send_files=({peerId,paths})=>{
    sent.push([peerId,...paths]);
    return sent.length===1?{ok:false,completed_paths:['A']}:{ok:true,completed_paths:['B']};
  };
  await get('choose-files').onclick();
  assert.match(get('toast').textContent,/moved/);
  assert.equal(get('send-start').disabled,false);
  await get('send-start').onclick();
  assert.match(get('toast').textContent,/部分文件/);
  await get('send-start').onclick();
  assert.deepEqual(sent,[['mac','A','B'],['mac','B']]);
  assert.equal(get('queue-summary').textContent,'');
});

test('returning after copying enables clipboard sending to the selected peer', async () => {
  const {get,events,backend,card}=await app();
  backend.get_clipboard_snapshot=()=>({kind:'empty'});
  await selectPeer(events,card);
  assert.equal(get('clipboard-send').disabled,false);
  backend.get_clipboard_snapshot=()=>({kind:'text',preview:'你好'});
  events.focus();
  await setImmediate();
  assert.equal(get('clipboard-send').disabled,false);
  let target;
  backend.send_clipboard=({peerId})=>{target=peerId;return {ok:true,completed_paths:['clipboard.txt']}};
  await get('clipboard-send').onclick();
  assert.equal(target,'mac');
  assert.equal(get('clipboard-send').disabled,false);
});

test('both send buttons explain missing selection and rescan without sending', async()=>{
  const {get,events,backend}=await app();
  let scans=0,sends=0;
  backend.rescan=()=>scans++;
  backend.send_files=backend.send_clipboard=()=>sends++;
  events.navigate({payload:'send'});
  for(const id of ['send-start','clipboard-send']){
    assert.equal(get(id).disabled,false);
    await get(id).onclick();
    assert.match(get('toast').textContent,/重新扫描/);
  }
  assert.equal(scans,2);
  events['peers-updated']({payload:[{id:'mac',is_online:true}]});
  await get('clipboard-send').onclick();
  assert.match(get('toast').textContent,/点击接收设备/);
  assert.equal(sends,0);
});

test('clipboard send shows feedback and recovers without completion events', async()=>{
  const {get,events,backend,card}=await app();
  await selectPeer(events,card);
  let reject;
  backend.send_clipboard=()=>new Promise((_,fail)=>{reject=fail});
  const action=get('clipboard-send').onclick();
  assert.match(get('send-hint').textContent,/准备发送/);
  assert.equal(get('clipboard-send').disabled,true);
  reject('剪贴板没有可发送的内容');
  await action;
  assert.equal(get('clipboard-send').disabled,false);
  assert.match(get('toast').textContent,/剪贴板/);
});

test('chat conversations filter private messages and send to the selected device', async()=>{
  const {get,events,backend,querySelectorAll}=await app();
  let sendArgs;
  backend.send_chat_message=args=>{sendArgs=args};
  events['peers-updated']({payload:[{id:'mac',name:'MacBook',platform:'darwin',is_online:true}]});
  events.navigate({payload:'chat'});
  events['chat-updated']({payload:{messages:[
    {id:'group',sender_id:'win',sender_name:'Windows',text:'group only',sent_at:'2026-12-24T00:00:00Z',is_local:false,status:'sent'},
    {id:'incoming',sender_id:'mac',sender_name:'MacBook',text:'private incoming',sent_at:'2026-12-24T00:00:00Z',is_local:false,status:'sent',recipient_id:'this-device'},
    {id:'outgoing',sender_id:'this-device',sender_name:'Windows',text:'private outgoing',sent_at:'2026-12-24T00:00:00Z',is_local:true,status:'sent',recipient_id:'mac',recipient_name:'MacBook'}
  ],unread_chat_count:2,unread_chat_by_conversation:{mac:1,broadcast:1}}});
  const buttons=querySelectorAll('[data-chat-id]');
  buttons.find(button=>button.dataset.chatId==='mac').onclick();
  assert.match(get('chat-messages').innerHTML,/private incoming/);
  assert.match(get('chat-messages').innerHTML,/private outgoing/);
  assert.doesNotMatch(get('chat-messages').innerHTML,/group only/);
  get('chat-draft').value='direct hello';
  await get('chat-form').onsubmit({preventDefault:noop});
  assert.equal(sendArgs.text,'direct hello');
  assert.equal(sendArgs.recipientId,'mac');
  const emoji=querySelectorAll('[data-emoji]').find(button=>button.dataset.emoji==='😀');
  emoji.onclick();
  assert.match(get('chat-draft').value,/😀/);
});
