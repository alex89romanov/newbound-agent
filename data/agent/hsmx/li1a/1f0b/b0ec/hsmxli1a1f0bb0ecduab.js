// agent.connectors — the "Build a connector" plugin (docs/connectors.md, K3).
// Grafted by the plugin registry into the Automations page's Connections tab
// (dev.plugins: target automations.automations, selector .au-connector-slot).
// The page knows nothing about it; it reuses the page's global au- classes
// (section head, table, dialog anatomy, fields, the details switch) so it
// looks like the rest of the tab. Its own classes are au-cx-*.
//
// A build is a chat with the agent run here, in the dialog: the model is
// agent.llm.chat_llm (whatever this instance is configured for), the system
// prompt and the nine build tools come from agent.connectors.start, and
// every tool call goes through agent.connectors.call, the server-side door
// that enforces the policy. Untrusted text (model replies, fetched pages,
// tool results) only ever goes in with textContent.
var me = this;
var ME = document.getElementById(me.UUID);
var ROOT = null;   // the page root (.au-page), where dialogs mount
var UI = null;     // the app.ui kit (document.body.ui)

// ---------------------------------------------------------------- DOM

function h(tag, props) {
  var e = document.createElement(tag);
  if (props) for (var k in props) {
    var v = props[k];
    if (v == null || v === false) continue;
    if (k === 'class') e.className = v;
    else if (k === 'text') e.textContent = v;
    else if (k === 'on') { for (var ev in v) e.addEventListener(ev, v[ev]); }
    else if (k === 'value') e.value = v;
    else if (k === 'checked' || k === 'disabled' || k === 'hidden') e[k] = true;
    else e.setAttribute(k, v === true ? '' : v);
  }
  for (var i = 2; i < arguments.length; i++) add(e, arguments[i]);
  return e;
}
function add(e) {
  for (var i = 1; i < arguments.length; i++) {
    var c = arguments[i];
    if (c == null || c === false) continue;
    if (Array.isArray(c)) { c.forEach(function(x) { add(e, x); }); continue; }
    e.appendChild(typeof c === 'object' ? c : document.createTextNode(String(c)));
  }
  return e;
}
function clear(e) { while (e.firstChild) e.removeChild(e.firstChild); return e; }
var SVGNS = 'http://www.w3.org/2000/svg';
function ic(name, cls) {
  // the page's icon sprite (#au-i-*)
  var s = document.createElementNS(SVGNS, 'svg');
  s.setAttribute('class', 'au-i' + (cls ? ' ' + cls : ''));
  s.setAttribute('aria-hidden', 'true');
  var u = document.createElementNS(SVGNS, 'use');
  u.setAttribute('href', '#au-i-' + name);
  s.appendChild(u);
  return s;
}
function key(t) { return h('span', { class: 'au-k' }, t); }
// a snake_case name that may break after each _ (long command names on a phone)
function snake(t) {
  var parts = String(t).split('_'), out = [];
  parts.forEach(function(p, i) { out.push(p + (i < parts.length - 1 ? '_' : '')); if (i < parts.length - 1) out.push(h('wbr')); });
  return out;
}
function esc(s) {
  return String(s == null ? '' : s).replace(/[&<>"']/g, function(c) {
    return { '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c];
  });
}
function btn(label, cls, onclick, icon) {
  return h('button', { type: 'button', class: 'au-btn' + (cls ? ' ' + cls : ''), on: { click: onclick } }, icon ? ic(icon) : null, label);
}
function toast(t) { if (UI) UI.snackbarMsg(esc(t)); }

// ---------------------------------------------------------------- commands

// agent.connectors commands by name, through ../app/exec (ids read once).
var IDS = null, IDWAIT = null;
function ids(cb) {
  if (IDS) { cb(null); return; }
  if (IDWAIT) { IDWAIT.push(cb); return; }
  IDWAIT = [cb];
  var done = function(err) { var w = IDWAIT; IDWAIT = null; w.forEach(function(f) { f(err); }); };
  var maps = {};
  var ctls = [['agent', 'connectors'], ['agent', 'llm']];
  var left = ctls.length;
  ctls.forEach(function(lc) {
    lookupID(lc[0], lc[1], function(id) {
      json('../app/read', 'lib=' + lc[0] + '&id=' + encodeURIComponent(id), function(r) {
        if (r && r.status === 'ok' && r.data) {
          maps[lc.join('.')] = {};
          (r.data.cmd || []).forEach(function(x) { maps[lc.join('.')][x.name] = x.id; });
        }
        if (--left === 0) {
          if (!maps['agent.connectors']) { done('The agent’s connector commands aren’t available on this instance.'); return; }
          IDS = maps; done(null);
        }
      });
    });
  });
}
function call(ctl, cmd, args, cb) {
  ids(function(err) {
    if (err) { cb({ status: 'err', msg: err }); return; }
    var id = IDS['agent.' + ctl] && IDS['agent.' + ctl][cmd];
    if (!id) { cb({ status: 'err', msg: 'This instance has no command agent.' + ctl + '.' + cmd + '.' }); return; }
    json('../app/exec', 'lib=agent&id=' + encodeURIComponent(id) + '&args=' + encodeURIComponent(JSON.stringify(args || {})),
      function(r) { cb(r || { status: 'err', msg: 'No answer from Newbound.' }); });
  });
}
function callP(ctl, cmd, args) { return new Promise(function(res) { call(ctl, cmd, args, res); }); }
function fail(r) {
  if (!r) return 'No answer from Newbound.';
  if (r.status !== 'ok') return r.msg || 'Something went wrong.';
  if (r.data && typeof r.data === 'object' && !Array.isArray(r.data) && r.data.status === 'err') return r.data.msg || 'Something went wrong.';
  return null;
}

// ---------------------------------------------------------------- hashes of what the person types

// The token rule of agent.connectors.tools: runs of [A-Za-z0-9-_.~+/=] of 16+
// characters, plus their pieces split at = / . + ~ of 16+, SHA-256 hex each.
// Only the hashes leave this page (note_typed), so the door can refuse code
// that contains something the person pasted.
function tokenRuns(text) {
  var out = [];
  (String(text).match(/[A-Za-z0-9\-_.~+\/=]{16,}/g) || []).forEach(function(r) {
    if (out.indexOf(r) < 0) out.push(r);
    r.split(/[=\/.+~]/).forEach(function(p) { if (p.length >= 16 && out.indexOf(p) < 0) out.push(p); });
  });
  return out;
}
function sha256(s) {
  // plain JS: crypto.subtle only exists on secure origins
  var K = [0x428a2f98,0x71374491,0xb5c0fbcf,0xe9b5dba5,0x3956c25b,0x59f111f1,0x923f82a4,0xab1c5ed5,0xd807aa98,0x12835b01,0x243185be,0x550c7dc3,0x72be5d74,0x80deb1fe,0x9bdc06a7,0xc19bf174,0xe49b69c1,0xefbe4786,0x0fc19dc6,0x240ca1cc,0x2de92c6f,0x4a7484aa,0x5cb0a9dc,0x76f988da,0x983e5152,0xa831c66d,0xb00327c8,0xbf597fc7,0xc6e00bf3,0xd5a79147,0x06ca6351,0x14292967,0x27b70a85,0x2e1b2138,0x4d2c6dfc,0x53380d13,0x650a7354,0x766a0abb,0x81c2c92e,0x92722c85,0xa2bfe8a1,0xa81a664b,0xc24b8b70,0xc76c51a3,0xd192e819,0xd6990624,0xf40e3585,0x106aa070,0x19a4c116,0x1e376c08,0x2748774c,0x34b0bcb5,0x391c0cb3,0x4ed8aa4a,0x5b9cca4f,0x682e6ff3,0x748f82ee,0x78a5636f,0x84c87814,0x8cc70208,0x90befffa,0xa4506ceb,0xbef9a3f7,0xc67178f2];
  var bytes = new TextEncoder().encode(s);
  var len = bytes.length, total = ((len + 9 + 63) >> 6) << 6;
  var m = new Uint8Array(total); m.set(bytes); m[len] = 0x80;
  var bits = len * 8;
  for (var i = 0; i < 8; i++) m[total - 1 - i] = Math.floor(bits / Math.pow(2, 8 * i)) & 0xff;
  var H = [0x6a09e667,0xbb67ae85,0x3c6ef372,0xa54ff53a,0x510e527f,0x9b05688c,0x1f83d9ab,0x5be0cd19];
  var w = new Array(64), rr = function(x, n) { return (x >>> n) | (x << (32 - n)); };
  for (var o = 0; o < total; o += 64) {
    for (var t = 0; t < 16; t++) w[t] = (m[o + 4 * t] << 24) | (m[o + 4 * t + 1] << 16) | (m[o + 4 * t + 2] << 8) | m[o + 4 * t + 3];
    for (t = 16; t < 64; t++) {
      var s0 = rr(w[t - 15], 7) ^ rr(w[t - 15], 18) ^ (w[t - 15] >>> 3), s1 = rr(w[t - 2], 17) ^ rr(w[t - 2], 19) ^ (w[t - 2] >>> 10);
      w[t] = (w[t - 16] + s0 + w[t - 7] + s1) | 0;
    }
    var a = H[0], b = H[1], c = H[2], d = H[3], e = H[4], f = H[5], g = H[6], hh = H[7];
    for (t = 0; t < 64; t++) {
      var t1 = (hh + (rr(e, 6) ^ rr(e, 11) ^ rr(e, 25)) + ((e & f) ^ (~e & g)) + K[t] + w[t]) | 0;
      var t2 = ((rr(a, 2) ^ rr(a, 13) ^ rr(a, 22)) + ((a & b) ^ (a & c) ^ (b & c))) | 0;
      hh = g; g = f; f = e; e = (d + t1) | 0; d = c; c = b; b = a; a = (t1 + t2) | 0;
    }
    H = [H[0] + a | 0, H[1] + b | 0, H[2] + c | 0, H[3] + d | 0, H[4] + e | 0, H[5] + f | 0, H[6] + g | 0, H[7] + hh | 0];
  }
  return H.map(function(x) { return ('00000000' + (x >>> 0).toString(16)).slice(-8); }).join('');
}

// ---------------------------------------------------------------- the section

var LIST = null, MODEL = '';
var MODELS = { CLAUDECODE: 'Claude Code', ANTHROPIC: 'Anthropic', OPENAI: 'OpenAI', GEMINI: 'Gemini', OLLAMA: 'Ollama', VLLM: 'vLLM', LOCAL: 'a local model' };
function modelLine() { return MODEL ? 'The agent uses ' + (MODELS[MODEL.toUpperCase()] || MODEL) : 'The agent has no model configured'; }
// Why a build can't run with this instance's model, or null. The Claude Code
// arm answers text only (it runs its own tools over MCP), so it can't call a
// build's tools; tests replace the model with window.__agConnectorsModel.
function modelProblem() {
  if (typeof window.__agConnectorsModel === 'function') return null;
  if (!MODEL) return 'The agent has no model configured, so it can’t build. Set one in the Agent app first.';
  if (MODEL.toUpperCase() === 'CLAUDECODE') return 'The agent is set to Claude Code, which can’t use a build’s tools yet. Choose an API provider (Anthropic, OpenAI, Gemini, vLLM or Ollama) in the Agent app to build connectors.';
  return null;
}
function load(then) {
  call('connectors', 'list', { nn_sessionid: '' }, function(r) {
    var e = fail(r);
    LIST = e ? null : (r.connectors || []);
    MODEL = e ? '' : (r.model || '');
    render(e);
    if (then) then();
  });
}
function render(err) {
  var box = clear(ME.querySelector('.au-cx'));
  var list = LIST || [];
  add(box, h('div', { class: 'au-head' },
    h('div', { class: 'au-head-left' },
      h('div', { class: 'au-head-title' }, h('h2', { class: 'au-h2' }, 'Connectors'), LIST ? h('span', { class: 'au-count' }, String(list.length)) : null),
      h('p', { class: 'au-desc au-hint' }, 'Small libraries the agent writes for a service that has no MCP server. Their commands show up in the step editor’s Command picker; they need the Automations app.'))));
  if (err) { add(box, h('p', { class: 'au-err', role: 'alert' }, err)); return; }
  var table = h('div', { class: 'au-table au-cxlist', role: 'table', 'aria-label': 'Connectors' });
  if (list.length) add(table, h('div', { class: 'au-thead', role: 'row' },
    h('span', { role: 'columnheader' }, 'Connector'), h('span', { class: 'au-c-n', role: 'columnheader' }, 'Commands'), h('span', { class: 'au-c-rd', role: 'columnheader' }, 'Readme')));
  list.forEach(function(c) { add(table, row(c)); });
  add(table, h('div', { class: 'au-emptyrow au-cx-cta', role: 'row' },
    h('span', { role: 'cell' }, 'Need a service that has no MCP server? ',
      h('button', { type: 'button', class: 'au-link au-cx-build', on: { click: function() { buildDialog(); } } }, 'Build a connector'))));
  add(box, table);
}
function row(c) {
  var good = c.finished && c.test_ok !== false;
  var state = !c.finished ? 'Build not finished' : c.test_ok === false ? 'Its test didn’t pass' : 'Built' + (c.credential ? ' · credential ' + c.credential : '');
  var cmds = (c.commands || []).join(', ');
  return h('div', { class: 'au-row', role: 'row', 'aria-label': c.service + ', ' + c.actions + ' commands. ' + state },
    h('span', { class: 'au-dot au-dot-' + (good ? 'on' : 'off'), role: 'cell', title: state }),
    h('div', { class: 'au-cell au-c-name', role: 'cell' },
      h('div', { class: 'au-name au-nk', title: c.service }, h('span', { class: 'au-ntext' }, c.service), key(c.lib)),
      h('div', { class: 'au-statusline' + (good ? '' : ' au-bad') }, state),
      cmds ? h('div', { class: 'au-cx-cmds', title: cmds }, cmds) : null),
    h('div', { class: 'au-cell au-c-n', role: 'cell' }, String(c.actions)),
    h('div', { class: 'au-cell au-c-rd', role: 'cell' }, c.readme
      ? h('a', { class: 'au-link', href: '/app/asset/' + encodeURIComponent(c.lib) + '/README.md', target: '_blank', rel: 'noopener', 'aria-label': 'README of ' + c.lib }, 'README')
      : h('span', { class: 'au-none' }, '—')));
}

// ---------------------------------------------------------------- dialogs (the page's anatomy)

var DLG = null;
function detailsSwitch(scope) {
  var on = ROOT.classList.contains('au-details');
  scope.classList.toggle('au-details', on);
  var input = h('input', { type: 'checkbox', class: 'au-details-in', checked: on, 'aria-label': 'Show details',
    on: { change: function() { scope.classList.toggle('au-details', input.checked); } } });
  return h('label', { class: 'au-helpsw', title: 'Show short explanations and the technical names' },
    'Show details ', h('span', { class: 'au-tg' }, input, h('span')));
}
function openDialog(o) {
  var tid = 'au-cx-dlg-t';
  var card = h('div', { class: 'card modal au-dlg' + (o.cls ? ' ' + o.cls : ''), role: 'dialog', 'aria-modal': 'true', 'aria-labelledby': tid });
  var status = h('div', { class: 'au-dlg-status', 'aria-live': 'polite' });
  var err = h('div', { class: 'au-dlg-err', role: 'alert', hidden: true });
  var btns = h('div', { class: 'au-dlg-btns' });
  var close = h('button', { type: 'button', class: 'au-dlg-close', 'aria-label': 'Close', title: 'Close' }, ic('close'));
  var title = h('div', { class: 'au-dlg-title', id: tid }, o.title);
  var sub = h('div', { class: 'au-dlg-sub' }, o.sub || '');
  var body = h('div', { class: 'au-dlg-body' });
  var extra = h('div', { class: 'au-cx-extra', hidden: true });
  add(card, h('div', { class: 'au-dlg-frame' },
    h('div', { class: 'au-dlg-head' }, h('div', { class: 'au-dlg-hl' }, title, sub),
      h('div', { class: 'au-dlg-hr' }, detailsSwitch(card), close)),
    body, extra,
    h('div', { class: 'au-dlg-foot' }, err, status, btns)));
  var opener = document.activeElement;
  var d = {
    card: card, body: body, extra: extra, buttons: btns,
    setTitle: function(t, s) { title.textContent = t; sub.textContent = s || ''; sub.title = s || ''; },
    setStatus: function(t) { status.textContent = t || ''; },
    setError: function(t) { err.textContent = t || ''; err.hidden = !t; },
    setButtons: function(list) { clear(btns); list.forEach(function(b) { add(btns, b); }); },
    close: function() { UI.closePopup(data); },
    beforeClose: o.beforeClose
  };
  ROOT.appendChild(card);
  var data = { modal: true, selector: card, closeselector: null, clientX: window.innerWidth / 2, clientY: window.innerHeight / 2,
    close: function() { card.remove(); DLG = null; if (o.onClose) o.onClose(); if (opener && opener.focus && document.contains(opener)) opener.focus(); } };
  var tryClose = function() { if (d.beforeClose) d.beforeClose(function(ok) { if (ok) d.close(); }); else d.close(); };
  close.addEventListener('click', tryClose);
  d.tryClose = tryClose;
  card.addEventListener('keydown', function(e) {
    if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); tryClose(); return; }
    if (e.key !== 'Tab') return;
    var f = [].slice.call(card.querySelectorAll('button, input, select, textarea, a[href], summary, [tabindex]:not([tabindex="-1"])'))
      .filter(function(x) { return !x.disabled && x.getClientRects().length; });
    if (!f.length) return;
    var first = f[0], last = f[f.length - 1];
    if (e.shiftKey && document.activeElement === first) { e.preventDefault(); last.focus(); }
    else if (!e.shiftKey && document.activeElement === last) { e.preventDefault(); first.focus(); }
  });
  DLG = d;
  UI.popup(data, function() { var first = o.focus ? card.querySelector(o.focus) : null; (first || close).focus(); });
  return d;
}

// ---------------------------------------------------------------- the build dialog: the form

function buildDialog() {
  if (DLG) return;
  var m = { service: '', goal: '', docs: '' };
  var d;
  var lib = function() {
    var s = m.service.trim().toLowerCase().replace(/[^a-z0-9]+/g, '_').replace(/^_+|_+$/g, '');
    return s ? 'conn_' + s : 'conn_<service>';
  };
  var svc = h('input', { class: 'au-in', id: 'au-cx-service', autocomplete: 'off', placeholder: 'Home Assistant',
    on: { input: function() { m.service = this.value; d.setTitle('Build a connector', 'agent · ' + lib()); } } });
  var goal = h('textarea', { class: 'au-ta au-cx-goal', id: 'au-cx-goal', rows: '4', placeholder: 'Turn lights on and off, and read a temperature sensor.',
    on: { input: function() { m.goal = this.value; } } });
  var docs = h('input', { class: 'au-in au-mono', id: 'au-cx-docs', autocomplete: 'off', placeholder: 'https://developers.example.com/api',
    on: { input: function() { m.docs = this.value; } } });
  var body = h('section', { class: 'au-dlg-sec' },
    h('div', { class: 'au-field' }, h('label', { class: 'au-lbl', for: 'au-cx-service' }, 'Service', key('service')), svc,
      h('div', { class: 'au-hint' }, 'The library becomes conn_ and this name in lowercase, e.g. conn_home_assistant.')),
    h('div', { class: 'au-field' }, h('label', { class: 'au-lbl', for: 'au-cx-goal' }, 'What should it do', key('goal')), goal,
      h('div', { class: 'au-hint' }, 'The actions you need, in your words. The agent first checks for an MCP server, then proposes 3 to 8 commands and asks you before it writes anything.')),
    h('div', { class: 'au-field' }, h('label', { class: 'au-lbl', for: 'au-cx-docs' }, 'Docs URL', h('span', { class: 'au-lbl-opt au-hint' }, 'optional'), key('docs_url')), docs,
      h('div', { class: 'au-hint' }, 'Where the service’s API is documented. A local address (your own server) can only be read when you type it here.')),
    h('div', { class: 'au-warn' }, 'Never type a token or password here or in the chat. Add it on the Credentials tab; a step passes it to the connector as {{secret:name}}.'));
  d = openDialog({ title: 'Build a connector', sub: 'agent · ' + lib(), focus: '#au-cx-service',
    beforeClose: function(cb) { if (BUILD && BUILD.running) stopAndClose(cb); else cb(true); },
    onClose: function() {
      BUILD = null;
      // the list re-renders, so focus the new Build link (the opener is gone)
      load(function() { var b = ME.querySelector('.au-cx-build'); if (b && (!document.activeElement || document.activeElement === document.body || !document.contains(document.activeElement) || document.activeElement.classList.contains('data-control'))) b.focus(); });
    } });
  add(d.body, body);
  d.setStatus(modelLine());
  var start = btn('Start', 'au-primary', function() {
    d.setError('');
    var mp = modelProblem();
    if (mp) { d.setError(mp); return; }
    if (!m.service.trim()) { d.setError('Name the service.'); svc.focus(); return; }
    if (!m.goal.trim()) { d.setError('Say what the connector should do.'); goal.focus(); return; }
    var u = m.docs.trim();
    if (u && !/^https?:\/\//i.test(u)) { d.setError('The docs URL must start with http:// or https://.'); docs.focus(); return; }
    start.disabled = true;
    d.setStatus('Starting…');
    call('connectors', 'start', { service: m.service.trim(), goal: m.goal.trim(), docs_url: u || null, base_url: null, nn_sessionid: '' }, function(r) {
      start.disabled = false;
      var e = fail(r);
      if (e) { d.setStatus(modelLine()); d.setError(e); return; }
      chatView(d, r, m);
    });
  });
  d.setButtons([btn('Cancel', 'au-outline', function() { d.tryClose(); }), start]);
}

// ---------------------------------------------------------------- the build dialog: the chat

var BUILD = null;
var TOOL_LABEL = { check_mcp: 'Checked for an MCP server', read_doc: 'Read', propose_plan: 'Proposed a plan', create_library: 'Created the library',
  write_command: 'Wrote', read_command: 'Read back', run_test: 'Ran the test', write_readme: 'Wrote the README', finish: 'Finished' };

function chatView(d, r, m) {
  BUILD = { id: r.build, lib: r.lib, rounds: r.rounds_per_turn || 40, tools: r.tools || [], running: false, stop: false, done: false,
    messages: [{ role: 'system', content: r.prompt }, { role: 'user', content: r.first_message }] };
  d.card.classList.add('au-cx-wide');
  d.setTitle('Build a connector', r.lib + ' · build ' + r.build);
  d.setError('');
  var thread = h('div', { class: 'au-cx-thread', role: 'log', 'aria-label': 'Build conversation', 'aria-live': 'polite' });
  clear(d.body); add(d.body, thread);
  BUILD.thread = thread; BUILD.dlg = d;
  var input = h('textarea', { class: 'au-ta au-cx-input', rows: '1', 'aria-label': 'Reply to the agent', placeholder: 'Reply to the agent',
    on: { keydown: function(e) { if (e.key === 'Enter' && !e.shiftKey) { e.preventDefault(); send(); } },
      input: function() { grow(input); } } });
  var sendBtn = btn('Send', 'au-outline', function() { send(); });
  BUILD.input = input; BUILD.sendBtn = sendBtn;
  clear(d.extra); d.extra.hidden = false;
  add(d.extra, h('div', { class: 'au-cx-compose' }, input, sendBtn),
    h('div', { class: 'au-hint au-cx-tip' }, 'Don’t paste credentials here: add them on the Credentials tab.'));
  function send() {
    var t = input.value.trim();
    if (!t || BUILD.running || BUILD.done) return;
    input.value = '';
    grow(input);
    var hs = tokenRuns(t).map(sha256);
    var go = function() { cell('you', t); BUILD.messages.push({ role: 'user', content: t }); turn(); };
    if (hs.length) call('connectors', 'note_typed', { build: BUILD.id, hashes: hs, nn_sessionid: '' }, go); else go();
  }
  cell('you', m.service.trim() + ': ' + m.goal.trim() + (m.docs.trim() ? '\nDocs: ' + m.docs.trim() : ''));
  turn();
}

// one line at rest (34px, like every field), growing with the text up to 160px
function grow(t) { t.style.height = ''; t.style.height = Math.min(160, Math.max(34, t.scrollHeight + 2)) + 'px'; }

function cell(kind, text, extraEl) {
  var who = kind === 'you' ? 'You' : kind === 'agent' ? 'Agent' : kind === 'error' ? 'Problem' : '';
  var el = h('div', { class: 'au-cx-cell au-cx-' + kind },
    who ? h('div', { class: 'au-cx-who' }, who) : null,
    text ? h('div', { class: 'au-cx-text' }, text) : null, extraEl || null);
  add(BUILD.thread, el);
  BUILD.thread.parentElement.scrollTop = BUILD.thread.parentElement.scrollHeight;
  return el;
}
function toolCell(name, args, ok, text) {
  var target = args && (args.cmd || args.url || args.service) || '';
  var label = (TOOL_LABEL[name] || name) + (target ? ' ' : '');
  var sum = h('summary', { class: 'au-cx-tool-s' }, ic(ok ? 'check' : 'close', ok ? null : 'au-cx-bad-i'), h('span', null, label),
    target ? h('span', { class: 'au-cx-tgt' }, target) : null, key(name));
  var det = h('details', { class: 'au-cx-tool' + (ok ? '' : ' au-cx-refused') }, sum,
    h('pre', { class: 'au-code au-cx-out' }, (text || '').length > 6000 ? text.slice(0, 6000) + '\n…' : (text || '')));
  add(BUILD.thread, det);
  BUILD.thread.parentElement.scrollTop = BUILD.thread.parentElement.scrollHeight;
  return det;
}

function setRunning(on, status) {
  BUILD.running = on;
  var d = BUILD.dlg;
  BUILD.input.disabled = on || BUILD.done;
  BUILD.sendBtn.disabled = on || BUILD.done;
  d.setStatus(status || '');
  if (on) d.setButtons([btn('Stop', 'au-outline', function() { BUILD.stop = true; d.setStatus('Stopping after this step…'); }, 'stop')]);
  else d.setButtons([btn('Close', BUILD.done ? 'au-primary' : 'au-outline', function() { d.tryClose(); })]);
}
function stopAndClose(cb) {
  UI.confirm({ title: 'Stop this build?', text: 'The agent stops after its current step. What it has written so far stays in ' + esc(BUILD.lib) + '.',
    ok: 'Stop and close', cancel: 'Keep building', cb: function(yes) { if (yes) { BUILD.stop = true; } cb(!!yes); } });
}

// One model call: agent.llm.chat_llm, or a scripted model in tests
// (window.__agConnectorsModel(messages, tools) -> Promise of the payload).
function model(messages, tools) {
  if (typeof window.__agConnectorsModel === 'function') return Promise.resolve(window.__agConnectorsModel(messages, tools));
  return callP('llm', 'chat_llm', { messages: messages, tools: tools }).then(function(r) {
    var e = fail(r);
    if (e) throw new Error(e);
    var p = r.data || {};
    if (p.kind === 'error') throw new Error(p.content || 'The model call failed.');
    return p;
  });
}

async function turn() {
  var B = BUILD;
  B.stop = false;
  setRunning(true, 'The agent is working…');
  var ka = setInterval(function() { json('../security/current_user', null, function() {}); }, Number(window.__agKeepaliveMs) || 60000);
  try {
    var answered = false;
    for (var round = 0; round < B.rounds; round++) {
      if (B.stop) { cell('note', 'Stopped. Send a message to go on.'); answered = true; break; }
      var p = await model(B.messages, B.tools);
      if (p.kind !== 'tool_calls') {
        B.messages.push({ role: 'assistant', content: p.content || '' });
        cell('agent', p.content || '(no answer)');
        answered = true; break;
      }
      B.messages.push(p.assistant_message);
      var said = p.assistant_message && typeof p.assistant_message.content === 'string' ? p.assistant_message.content.trim() : '';
      if (said) cell('agent', said);
      for (var i = 0; i < p.tool_calls.length; i++) {
        var tc = p.tool_calls[i];
        var content = await execTool(tc);
        B.messages.push({ role: 'tool', tool_call_id: tc.id, content: content });
      }
    }
    if (!answered) {
      B.messages.push({ role: 'user', content: '[The build used its whole tool budget for this turn. Do not request tools. Say what you finished, what failed and what is left.]' });
      var w = await model(B.messages, []);
      B.messages.push({ role: 'assistant', content: w.content || '' });
      cell('agent', w.content || '(no answer)');
    }
  } catch (e) {
    cell('error', (e && e.message) || 'The agent stopped with an error.');
  }
  clearInterval(ka);
  if (BUILD !== B) return;
  setRunning(false, B.done ? 'Finished' : B.waitingPlan ? 'Waiting for your answer to the plan' : 'Waiting for you');
  if (!B.done && !B.waitingPlan) B.input.focus();
}

async function execTool(tc) {
  var name = tc.name || (tc.function && tc.function.name) || '';
  var raw = tc.arguments != null ? tc.arguments : (tc.function && tc.function.arguments);
  var args = {};
  try { args = typeof raw === 'string' ? (raw.trim() ? JSON.parse(raw) : {}) : (raw || {}); } catch (e) {
    toolCell(name, null, false, 'The arguments weren’t valid JSON.');
    return 'ERROR: the arguments were not valid JSON. Call the tool again with a JSON object.';
  }
  var r = await callP('connectors', 'call', { build: BUILD.id, tool: name, args: args, nn_sessionid: '' });
  var e = fail(r);
  if (e) { toolCell(name, args, false, 'Refused: ' + e); return 'REFUSED: ' + e; }
  toolCell(name, args, r.ok !== false, r.content || '');
  if (name === 'propose_plan' && r.plan) planCard(r.plan);
  if (name === 'finish' && r.report) { BUILD.done = true; reportCard(r.report); }
  return r.content || '';
}

// ---------------------------------------------------------------- the plan card and the report

function planCard(plan) {
  BUILD.waitingPlan = true;
  var cred = plan.credential || {};
  var acts = h('ul', { class: 'au-cx-acts' });
  (plan.actions || []).forEach(function(a) {
    add(acts, h('li', null, h('span', { class: 'au-cx-act' }, snake(a.name)), h('span', { class: 'au-cx-does' }, a.does || ''),
      a.returns ? h('span', { class: 'au-cx-ret au-hint' }, 'returns ' + (typeof a.returns === 'string' ? a.returns : JSON.stringify(a.returns))) : null));
  });
  var answer = h('div', { class: 'au-callout-actions' });
  var card = h('div', { class: 'au-callout au-cx-plan', role: 'group', 'aria-label': 'The agent’s plan' },
    h('div', { class: 'au-callout-t' }, ic('info'), 'The plan: ' + (plan.actions || []).length + ' commands'),
    h('dl', { class: 'au-cx-dl' },
      h('dt', null, 'Sign-in'), h('dd', null, plan.auth || ''),
      h('dt', null, 'Credential to create'), h('dd', null, h('span', { class: 'au-cx-act' }, cred.name || ''), ' (' + (cred.kind || '') + ') ', cred.how_to_create || '')),
    acts, answer);
  var decide = function(decision) {
    answer.querySelectorAll('button').forEach(function(b) { b.disabled = true; });
    call('connectors', 'confirm_plan', { build: BUILD.id, decision: decision, plan: null, nn_sessionid: '' }, function(r) {
      var e = fail(r);
      if (e) { answer.querySelectorAll('button').forEach(function(b) { b.disabled = false; }); cell('error', e); return; }
      clear(answer); add(answer, h('span', { class: 'au-cx-decided' }, decision === 'confirm' ? 'You confirmed the plan.' : 'You declined the plan.'));
      BUILD.waitingPlan = false;
      BUILD.messages.push({ role: 'user', content: '[' + (r.note || '') + ']' });
      if (decision === 'confirm') turn();
      else { cell('note', 'Tell the agent what to change.'); setRunning(false, 'Waiting for you'); BUILD.input.focus(); }
    });
  };
  add(answer, btn('Decline', 'au-outline', function() { decide('decline'); }), btn('Confirm plan', 'au-primary', function() { decide('confirm'); }));
  cell('note', null, card);
}

function reportCard(rep) {
  var cmds = (rep.commands || []).filter(function(c) { return c !== 'about' && c !== 'ping' && c.indexOf('test_') !== 0; });
  var cred = rep.credential || {};
  var flagged = rep.flagged || [];
  var card = h('div', { class: 'au-callout au-cx-report', role: 'group', 'aria-label': 'What was built' },
    h('div', { class: 'au-callout-t' }, ic(rep.test_ok ? 'check' : 'info'), rep.test_ok ? 'Built, and its test passed' : 'Built, but its test didn’t pass'),
    h('dl', { class: 'au-cx-dl' },
      h('dt', null, 'Commands'), h('dd', null, h('span', { class: 'au-cx-act' }, cmds.map(function(c, i) { return [snake(c), i < cmds.length - 1 ? ', ' : '']; }))),
      cred.name ? h('dt', null, 'Next') : null,
      cred.name ? h('dd', null, 'Add the credential ', h('span', { class: 'au-cx-act' }, cred.name), ' on the Credentials tab, then use the commands in a Command step with {{secret:' + cred.name + '}}.') : null,
      h('dt', null, 'README'), h('dd', null, h('a', { class: 'au-link', href: rep.readme, target: '_blank', rel: 'noopener' }, rep.readme))),
    flagged.length ? h('div', { class: 'au-warn' }, 'Fetched pages contained text that tried to instruct the agent; it was not followed: ',
      h('ul', { class: 'au-cx-flags' }, flagged.map(function(f) { return h('li', null, f); }))) : null);
  cell('note', null, card);
}

// ---------------------------------------------------------------- start

function begin() {
  ROOT = ME.closest('.au-page') || document.body;
  UI = document.body.ui;
  if (!ME.querySelector('.au-cx')) add(ME, h('div', { class: 'au-cx' }));
  load();
}
me.ready = function() {
  // the kit installs itself on document.body; wait for it if the graft is early
  var tries = 0;
  (function wait() {
    if (document.body.ui || tries++ > 50) begin(); else setTimeout(wait, 100);
  })();
};
// for tests and the console: what is on screen
me.state = function() { return { list: LIST, build: BUILD && { id: BUILD.id, lib: BUILD.lib, running: BUILD.running, done: BUILD.done, waitingPlan: !!BUILD.waitingPlan } }; };
