/* Sahtein UI — plain JS, no build step. Talks to the Rust core through Tauri commands. */
(() => {
  'use strict';

  // ------------------------------------------------------------------ bridge
  const T = window.__TAURI__;
  const demo = !(T && T.core);
  const bus = {};
  const emitMock = (ev, payload) => (bus[ev] || []).forEach((cb) => cb({ payload }));
  const invoke = demo ? mockInvoke : T.core.invoke;
  const listen = demo
    ? async (ev, cb) => {
        (bus[ev] = bus[ev] || []).push(cb);
        return () => { bus[ev] = bus[ev].filter((x) => x !== cb); };
      }
    : T.event.listen;

  // ----------------------------------------------------------------- helpers
  const $ = (s, r = document) => r.querySelector(s);
  const $$ = (s, r = document) => [...r.querySelectorAll(s)];
  const esc = (s) => String(s ?? '').replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
  const ls = {
    get(k, d) { try { const v = localStorage.getItem(k); return v === null ? d : JSON.parse(v); } catch { return d; } },
    set(k, v) { try { localStorage.setItem(k, JSON.stringify(v)); } catch { /* private mode */ } },
  };
  const URL_RE = /https?:\/\/[^\s<>"'“”]+/;
  const app = $('#app');
  const sheetRoot = $('#sheet-root');

  const I = {
    plus: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round"><path d="M12 5v14M5 12h14"/></svg>',
    back: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><path d="M15 5l-7 7 7 7"/></svg>',
    gear: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.7 1.7 0 00.3 1.9l.1.1a2 2 0 11-2.8 2.8l-.1-.1a1.7 1.7 0 00-1.9-.3 1.7 1.7 0 00-1 1.5V21a2 2 0 11-4 0v-.1a1.7 1.7 0 00-1.1-1.5 1.7 1.7 0 00-1.9.3l-.1.1a2 2 0 11-2.8-2.8l.1-.1a1.7 1.7 0 00.3-1.9 1.7 1.7 0 00-1.5-1H3a2 2 0 110-4h.1a1.7 1.7 0 001.5-1.1 1.7 1.7 0 00-.3-1.9l-.1-.1a2 2 0 112.8-2.8l.1.1a1.7 1.7 0 001.9.3H9a1.7 1.7 0 001-1.5V3a2 2 0 114 0v.1a1.7 1.7 0 001 1.5 1.7 1.7 0 001.9-.3l.1-.1a2 2 0 112.8 2.8l-.1.1a1.7 1.7 0 00-.3 1.9V9a1.7 1.7 0 001.5 1H21a2 2 0 110 4h-.1a1.7 1.7 0 00-1.5 1z"/></svg>',
    search: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round"><circle cx="11" cy="11" r="7"/><path d="M20 20l-3.5-3.5"/></svg>',
    link: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M10 14a5 5 0 007 0l3-3a5 5 0 00-7-7l-1 1"/><path d="M14 10a5 5 0 00-7 0l-3 3a5 5 0 007 7l1-1"/></svg>',
    text: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M4 6h16M4 12h16M4 18h10"/></svg>',
    video: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="5" width="13" height="14" rx="3"/><path d="M16 10l5-3v10l-5-3z"/></svg>',
    check: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="3.2" stroke-linecap="round" stroke-linejoin="round"><path d="M5 12.5l4.5 4.5L19 7.5"/></svg>',
    copy: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="9" y="9" width="11" height="11" rx="3"/><path d="M5 15V6a2 2 0 012-2h9"/></svg>',
    share: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 16V4M7 9l5-5 5 5"/><path d="M5 13v5a2 2 0 002 2h10a2 2 0 002-2v-5"/></svg>',
    edit: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M4 20h4L19 9a2.8 2.8 0 00-4-4L4 16z"/></svg>',
    trash: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M4 7h16M10 11v6M14 11v6M6 7l1 12a2 2 0 002 2h6a2 2 0 002-2l1-12M9 7V4h6v3"/></svg>',
    out: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><path d="M14 4h6v6M20 4l-9 9M18 14v5a1 1 0 01-1 1H5a1 1 0 01-1-1V7a1 1 0 011-1h5"/></svg>',
    clip: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="6" y="4" width="12" height="17" rx="3"/><path d="M9 4V3h6v1M9.5 11h5M9.5 15h3"/></svg>',
    sparkle: '<svg viewBox="0 0 24 24" fill="currentColor"><path d="M12 2l1.8 5.2L19 9l-5.2 1.8L12 16l-1.8-5.2L5 9l5.2-1.8z"/></svg>',
    pot: '<svg viewBox="0 0 120 120" fill="none" stroke="currentColor" stroke-width="3.5" stroke-linecap="round" stroke-linejoin="round"><path d="M22 54h76v8c0 20-14 34-38 34S22 82 22 62z" fill="currentColor" fill-opacity="0.1"/><path d="M14 54h92M16 62h-8M104 62h8"/><path d="M44 54c0-6 3-9 0-14s0-9 0-9M60 54c0-6 3-9 0-14s0-9 0-9M76 54c0-6 3-9 0-14s0-9 0-9" opacity="0.55"/></svg>',
  };

  const state = {
    recipes: [],
    q: '',
    speech: null,
    lang: ls.get('lang', 'auto'),
  };

  // ------------------------------------------------------------------- toast
  let toastTimer;
  function toast(msg) {
    const el = $('#toast');
    el.textContent = msg;
    el.classList.add('show');
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => el.classList.remove('show'), 2400);
  }

  // ------------------------------------------------------------------ clipboard
  async function readClipboard() {
    try {
      if (!demo && T.clipboardManager) return (await T.clipboardManager.readText()) || '';
      if (navigator.clipboard && navigator.clipboard.readText) return (await navigator.clipboard.readText()) || '';
    } catch { /* permission denied or empty */ }
    return '';
  }
  async function writeClipboard(text) {
    try {
      if (!demo && T.clipboardManager) { await T.clipboardManager.writeText(text); return true; }
      await navigator.clipboard.writeText(text);
      return true;
    } catch { return false; }
  }

  // ------------------------------------------------------------------- sheets
  let sheetKind = null;
  let sheetClose = null;

  function openSheet(kind, html, { onClose } = {}) {
    sheetKind = kind;
    sheetClose = onClose || null;
    sheetRoot.innerHTML = `<div class="scrim"></div><div class="sheet" role="dialog" aria-modal="true"><div class="grab"></div><div id="sheet-body">${html}</div></div>`;
    $('.scrim', sheetRoot).addEventListener('click', requestClose);
  }
  function setSheet(html) {
    const body = $('#sheet-body', sheetRoot);
    if (body) body.innerHTML = html;
  }
  function removeSheet() {
    const cb = sheetClose;
    sheetKind = null;
    sheetClose = null;
    const root = sheetRoot;
    if (!root.firstChild) return;
    root.classList.add('closing');
    setTimeout(() => { root.classList.remove('closing'); if (!sheetKind) root.innerHTML = ''; }, 190);
    if (cb) cb();
  }
  function requestClose() {
    if (sheetKind === 'add' || sheetKind === 'settings') {
      if (location.hash === '#/add' || location.hash === '#/settings') history.back();
      else removeSheet();
    } else {
      removeSheet();
    }
  }
  function confirmSheet(title, text, label) {
    return new Promise((resolve) => {
      let answered = false;
      openSheet('confirm', `
        <h2>${esc(title)}</h2><p class="sub">${esc(text)}</p>
        <button class="btn primary block" id="c-yes" style="background:var(--danger);color:#fff">${esc(label)}</button>
        <button class="btn block" id="c-no" style="margin-top:10px">Cancel</button>`,
        { onClose: () => { if (!answered) resolve(false); } });
      $('#c-yes').onclick = () => { answered = true; removeSheet(); resolve(true); };
      $('#c-no').onclick = () => removeSheet();
    });
  }

  // ------------------------------------------------------------------ routing
  function go(hash) { location.hash = hash; }
  function replace(hash) { location.replace(hash); }
  function back() { if (history.length > 1) history.back(); else go('#/'); }

  function route() {
    const h = location.hash || '#/';
    const m = h.match(/^#\/recipe\/(.+)$/);
    if (m) {
      if (sheetKind === 'add' || sheetKind === 'settings') removeSheet();
      const r = state.recipes.find((x) => x.id === decodeURIComponent(m[1]));
      if (!r) return replace('#/');
      return renderRecipe(r, false);
    }
    if (!$('#list')) renderHome();
    if (h === '#/add') { if (sheetKind !== 'add') openAdd(); }
    else if (h === '#/settings') { if (sheetKind !== 'settings') openSettings(); }
    else if (sheetKind === 'add' || sheetKind === 'settings') removeSheet();
  }

  // --------------------------------------------------------------------- home
  function sourceLabel(r) {
    return { caption: 'From description', audio: 'From audio', text: 'Pasted text' }[r.source] || 'Recipe';
  }
  const plural = (n, w) => `${n} ${w}${n === 1 ? '' : 's'}`;
  const countIng = (r) => r.ingredients.filter((x) => !x.startsWith('# ')).length;

  function renderHome() {
    document.title = 'Sahtein';
    app.innerHTML = `
      <div class="topbar"><div></div><button class="icon-btn" id="btn-settings" aria-label="Settings">${I.gear}</button></div>
      <div class="home-head">
        <div class="brand" dir="ltr">Sahtein</div>
        <div class="tagline">Recipes from the videos you love.</div>
      </div>
      <label class="search" id="search-wrap" ${state.recipes.length ? '' : 'hidden'}>${I.search}
        <input id="q" type="search" placeholder="Search recipes" dir="auto" autocomplete="off" value="${esc(state.q)}" />
      </label>
      <div id="list" class="list"></div>
      <div class="fab-wrap"><button class="fab" id="btn-add">${I.plus}<span>Add recipe</span></button></div>`;
    $('#btn-add').onclick = () => go('#/add');
    $('#btn-settings').onclick = () => go('#/settings');
    $('#q').oninput = (e) => { state.q = e.target.value; renderList(); };
    renderList();
  }

  function renderList() {
    const list = $('#list');
    if (!list) return;
    $('#search-wrap').hidden = !state.recipes.length;
    if (!state.recipes.length) {
      list.innerHTML = `<div class="empty">${I.pot}
        <h2>Your cookbook is empty</h2>
        <p>Copy a link from TikTok, Instagram or YouTube, tap <b>Add recipe</b>, and I'll write the recipe down for you.</p></div>`;
      return;
    }
    const q = state.q.trim().toLowerCase();
    const items = q
      ? state.recipes.filter((r) => [r.title, ...r.ingredients, ...r.steps].join('\n').toLowerCase().includes(q))
      : state.recipes;
    if (!items.length) {
      list.innerHTML = `<div class="empty"><h2>No matches</h2><p>Nothing in your cookbook matches “${esc(state.q)}”.</p></div>`;
      return;
    }
    list.innerHTML = items.map((r) => `
      <button class="card" data-id="${esc(r.id)}">
        <h3 dir="auto">${esc(r.title)}</h3>
        <div class="meta">
          <span>${plural(countIng(r), 'ingredient')} · ${plural(r.steps.length, 'step')}</span>
          <span class="chip">${esc(sourceLabel(r))}</span>
          ${r.needs_review ? '<span class="chip warn">Check me</span>' : ''}
        </div>
      </button>`).join('');
    $$('.card', list).forEach((c) => (c.onclick = () => go('#/recipe/' + encodeURIComponent(c.dataset.id))));
  }

  // ------------------------------------------------------------------- recipe
  const checkKey = (id) => 'checks:' + id;

  function renderRecipe(r, editing) {
    document.title = r.title;
    if (editing) return renderEdit(r);
    const saved = ls.get(checkKey(r.id), { i: [], s: [] });
    const iSet = new Set(saved.i);
    const sSet = new Set(saved.s);
    const persist = () => ls.set(checkKey(r.id), { i: [...iSet], s: [...sSet] });

    let ingHtml = '';
    r.ingredients.forEach((line, idx) => {
      if (line.startsWith('# ')) {
        ingHtml += `<li class="group-title" dir="auto">${esc(line.slice(2))}</li>`;
      } else {
        ingHtml += `<li><button dir="auto" class="ing ${iSet.has(idx) ? 'done' : ''}" data-i="${idx}"><span class="box">${I.check}</span><span class="txt">${esc(line)}</span></button></li>`;
      }
    });
    const stepsHtml = r.steps.map((s, idx) => `
      <li><button dir="auto" class="step ${sSet.has(idx) ? 'done' : ''}" data-s="${idx}"><span class="num">${idx + 1}</span><span class="txt">${esc(s)}</span></button></li>`).join('');

    app.innerHTML = `
      <div class="topbar">
        <button class="icon-btn" id="btn-back" aria-label="Back">${I.back}</button>
        <button class="icon-btn" id="btn-edit" aria-label="Edit">${I.edit}</button>
      </div>
      <div class="recipe selectable">
        <h1 dir="auto">${esc(r.title)}</h1>
        <div class="meta">
          <span class="chip">${esc(sourceLabel(r))}</span>
          ${r.author ? `<span dir="auto">${esc(r.author)}</span>` : ''}
          ${r.source_url ? `<a class="link" id="open-src" href="${esc(r.source_url)}" target="_blank" rel="noopener">Original ${I.out}</a>` : ''}
        </div>
        ${r.needs_review ? `<div class="banner"><span>${r.source === 'audio' ? 'Written from the video’s audio, so give it a quick look.' : 'This was a best guess, so give it a quick look.'}</span><button id="banner-edit">Edit</button></div>` : ''}
        <div class="section-title"><span>Ingredients</span><small>${plural(countIng(r), 'item')}</small></div>
        <ul class="ing-list">${ingHtml || '<li class="hint">No ingredients were found.</li>'}</ul>
        <div class="section-title"><span>Steps</span><small>${plural(r.steps.length, 'step')}</small></div>
        <ul class="step-list">${stepsHtml || '<li class="hint">No steps were found.</li>'}</ul>
        ${r.transcript ? `<details class="transcript"><summary>What was said in the video</summary><p dir="auto">${esc(r.transcript)}</p></details>` : ''}
        <div class="actions">
          <button class="btn" id="btn-copy">${I.copy} Copy</button>
          <button class="btn" id="btn-share">${I.share} Share</button>
          <button class="btn danger wide" id="btn-del">${I.trash} Delete recipe</button>
        </div>
      </div>`;
    window.scrollTo(0, 0);

    $('#btn-back').onclick = back;
    $('#btn-edit').onclick = () => renderRecipe(r, true);
    const be = $('#banner-edit'); if (be) be.onclick = () => renderRecipe(r, true);
    $$('.ing').forEach((b) => (b.onclick = () => {
      const i = +b.dataset.i;
      iSet.has(i) ? iSet.delete(i) : iSet.add(i);
      b.classList.toggle('done'); persist();
    }));
    $$('.step').forEach((b) => (b.onclick = () => {
      const i = +b.dataset.s;
      sSet.has(i) ? sSet.delete(i) : sSet.add(i);
      b.classList.toggle('done'); persist();
    }));
    $('#btn-copy').onclick = async () => toast((await writeClipboard(recipeText(r))) ? 'Copied' : 'Couldn’t copy');
    $('#btn-share').onclick = async () => {
      try {
        if (navigator.share) { await navigator.share({ title: r.title, text: recipeText(r) }); return; }
      } catch (e) { if (e && e.name === 'AbortError') return; }
      toast((await writeClipboard(recipeText(r))) ? 'Copied to clipboard' : 'Sharing isn’t available');
    };
    $('#btn-del').onclick = async () => {
      if (!(await confirmSheet('Delete this recipe?', 'It will be removed from your cookbook.', 'Delete'))) return;
      await invoke('delete_recipe', { id: r.id });
      state.recipes = state.recipes.filter((x) => x.id !== r.id);
      try { localStorage.removeItem(checkKey(r.id)); } catch { /* ignore */ }
      toast('Recipe deleted');
      back();
    };
  }

  function recipeText(r) {
    const ing = r.ingredients.map((l) => (l.startsWith('# ') ? `\n${l.slice(2)}:` : `- ${l}`)).join('\n');
    const steps = r.steps.map((s, i) => `${i + 1}. ${s}`).join('\n');
    return `${r.title}\n\nIngredients\n${ing}\n\nSteps\n${steps}${r.source_url ? `\n\n${r.source_url}` : ''}`;
  }

  function renderEdit(r) {
    app.innerHTML = `
      <div class="topbar">
        <button class="icon-btn" id="btn-cancel" aria-label="Cancel">${I.back}</button>
        <span style="font-weight:650">Edit recipe</span>
        <span style="width:42px"></span>
      </div>
      <div class="recipe">
        <label class="field"><span>Title</span><input class="input" id="e-title" dir="auto" value="${esc(r.title)}" /></label>
        <label class="field"><span>Ingredients (one per line)</span><textarea class="textarea tall" id="e-ing" dir="auto">${esc(r.ingredients.join('\n'))}</textarea></label>
        <p class="hint">Start a line with “# ” to make a group heading, like “# For the dough”.</p>
        <label class="field"><span>Steps (one per line)</span><textarea class="textarea tall" id="e-steps" dir="auto">${esc(r.steps.join('\n'))}</textarea></label>
        <button class="btn primary block" id="e-save">Save changes</button>
      </div>`;
    window.scrollTo(0, 0);
    $('#btn-cancel').onclick = () => renderRecipe(r, false);
    $('#e-save').onclick = async () => {
      const lines = (v) => v.split('\n').map((l) => l.trim()).filter(Boolean);
      const updated = {
        ...r,
        title: $('#e-title').value.trim() || 'Untitled recipe',
        ingredients: lines($('#e-ing').value),
        steps: lines($('#e-steps').value),
        needs_review: false,
      };
      try {
        await invoke('save_recipe', { recipe: updated });
      } catch (e) { return toast('Couldn’t save: ' + e); }
      const i = state.recipes.findIndex((x) => x.id === r.id);
      if (i >= 0) state.recipes[i] = updated;
      ls.set(checkKey(r.id), { i: [], s: [] });
      toast('Saved');
      renderRecipe(updated, false);
    };
  }

  // ---------------------------------------------------------------------- add
  let add = null;
  let unlisten = [];
  const STAGES = {
    fetching: 'Opening the link',
    reading_caption: 'Reading the description',
    downloading: 'Downloading the video',
    decoding: 'Preparing the audio',
    transcribing: 'Listening to the recipe',
    structuring: 'Writing it down',
  };
  const STAGE_ORDER = Object.keys(STAGES);

  function hostOf(u) {
    try { const x = new URL(u); return x.host.replace(/^www\./, '') + (x.pathname.length > 1 ? x.pathname.slice(0, 18) + '…' : ''); } catch { return u; }
  }

  async function openAdd(prefill) {
    add = { tab: 'link', link: prefill || '', title: '', text: '', clip: '', cancelled: false, last: null };
    openSheet('add', '', { onClose: () => { if (add) add.cancelled = true; cleanupListeners(); } });
    renderAddForm();
    if (!prefill) {
      const clip = await readClipboard();
      const m = clip.match(URL_RE);
      if (m && add && sheetKind === 'add' && !add.link && add.tab === 'link' && !add.busy) {
        add.clip = m[0];
        renderAddForm();
      }
    }
  }

  function cleanupListeners() { unlisten.forEach((f) => { try { f(); } catch { /* ignore */ } }); unlisten = []; }

  function renderAddForm() {
    if (!add || sheetKind !== 'add') return;
    const t = add.tab;
    let body = '';
    if (t === 'link') {
      body = `
        ${add.clip && !add.link ? `<button class="clip" id="use-clip">${I.clip}<span>Use copied link · ${esc(hostOf(add.clip))}</span></button>` : ''}
        <textarea class="textarea" id="in-link" dir="auto" placeholder="Paste a TikTok, Instagram or YouTube link" autocapitalize="off" autocorrect="off" spellcheck="false">${esc(add.link)}</textarea>
        <button class="btn primary block" id="go" style="margin-top:12px">${I.sparkle} Get recipe</button>`;
    } else if (t === 'text') {
      body = `
        <label class="field"><span>Title (optional)</span><input class="input" id="in-title" dir="auto" value="${esc(add.title)}" /></label>
        <label class="field"><span>Recipe text</span><textarea class="textarea tall" id="in-text" dir="auto" placeholder="Paste the caption or the recipe here…">${esc(add.text)}</textarea></label>
        <button class="btn primary block" id="go">${I.sparkle} Make recipe</button>`;
    } else {
      body = `
        <label class="filebtn">${I.video}<strong>Choose a video</strong><span>The app listens to it and writes the recipe down.<br/>Works with any video saved on your phone.</span>
          <input type="file" id="in-file" accept="video/*,audio/*" /></label>`;
    }
    setSheet(`
      <h2>Add a recipe</h2>
      <p class="sub">Share a cooking video, or paste the text.</p>
      <div class="seg">
        <button data-tab="link" class="${t === 'link' ? 'on' : ''}">${I.link} Link</button>
        <button data-tab="text" class="${t === 'text' ? 'on' : ''}">${I.text} Text</button>
        <button data-tab="file" class="${t === 'file' ? 'on' : ''}">${I.video} Video</button>
      </div>
      ${body}`);
    $$('.seg button', sheetRoot).forEach((b) => (b.onclick = () => { add.tab = b.dataset.tab; renderAddForm(); }));
    const link = $('#in-link', sheetRoot);
    if (link) link.oninput = (e) => { add.link = e.target.value; };
    const ti = $('#in-title', sheetRoot); if (ti) ti.oninput = (e) => { add.title = e.target.value; };
    const tx = $('#in-text', sheetRoot); if (tx) tx.oninput = (e) => { add.text = e.target.value; };
    const clip = $('#use-clip', sheetRoot);
    if (clip) clip.onclick = () => { add.link = add.clip; add.clip = ''; renderAddForm(); };
    const goBtn = $('#go', sheetRoot);
    if (goBtn) goBtn.onclick = () => {
      if (add.tab === 'link') {
        if (!URL_RE.test(add.link)) return toast('Paste a link first');
        run({ kind: 'link', input: add.link });
      } else {
        if (add.text.trim().length < 10) return toast('Paste some text first');
        run({ kind: 'text', text: add.text, title: add.title });
      }
    };
    const file = $('#in-file', sheetRoot);
    if (file) file.onchange = () => {
      const f = file.files && file.files[0];
      if (f) run({ kind: 'file', file: f });
    };
  }

  function renderWorking(req, current, pct) {
    const base = req.kind === 'file' ? ['decoding', 'transcribing', 'structuring'] : ['fetching', 'reading_caption'];
    const reached = STAGE_ORDER.indexOf(current);
    const visible = STAGE_ORDER.filter((s) => base.includes(s) || STAGE_ORDER.indexOf(s) <= reached);
    const rows = visible.map((s) => {
      const i = STAGE_ORDER.indexOf(s);
      const cls = i < reached ? 'ok' : i === reached ? 'on' : '';
      let label = STAGES[s];
      if (s === 'downloading' && i === reached && pct != null) label += ` ${Math.round(pct * 100)}%`;
      return `<div class="${cls}">${label}</div>`;
    }).join('');
    const headline = { fetching: 'Opening the link…', reading_caption: 'Reading the description…', downloading: 'Getting the video…', decoding: 'Preparing the audio…', transcribing: 'Listening…', structuring: 'Almost done…' }[current] || 'Working…';
    const sub = current === 'transcribing' ? 'This can take a minute for longer videos. It all happens on your phone.' : 'One moment.';
    setSheet(`
      <div class="working">
        <div class="spinner"></div>
        <h2>${headline}</h2><p class="sub">${sub}</p>
        ${pct != null && current === 'downloading' ? `<div class="bar"><i style="width:${Math.round(pct * 100)}%"></i></div>` : ''}
        <div class="steps-mini">${rows}</div>
        <button class="btn block" id="cancel" style="margin-top:24px">Cancel</button>
      </div>`);
    $('#cancel', sheetRoot).onclick = () => { if (add) add.cancelled = true; requestClose(); };
  }

  async function run(req) {
    if (!add) return;
    add.last = req;
    add.cancelled = false;
    add.busy = true;
    cleanupListeners();
    const startStage = req.kind === 'file' ? 'decoding' : req.kind === 'link' ? 'fetching' : null;
    let current = startStage;
    let pct = null;
    if (startStage) {
      renderWorking(req, current, pct);
      unlisten.push(await listen('progress', (e) => {
        if (!add || add.cancelled || sheetKind !== 'add') return;
        const p = e.payload || {};
        current = p.stage || current;
        pct = typeof p.pct === 'number' ? p.pct : null;
        renderWorking(req, current, pct);
      }));
    } else {
      setSheet('<div class="working"><div class="spinner"></div><h2>Reading…</h2></div>');
    }

    try {
      let outcome;
      if (req.kind === 'link') {
        outcome = await invoke('extract_from_link', { input: req.input, language: state.lang });
      } else if (req.kind === 'text') {
        outcome = await invoke('extract_from_text', { text: req.text, title: req.title || null, url: null });
      } else {
        if (req.file.size > 150 * 1024 * 1024) throw new Error('That video is larger than 150 MB. Try a shorter clip.');
        const buf = new Uint8Array(await req.file.arrayBuffer());
        const name = req.file.name.replace(/\.[^.]+$/, '');
        const useName = /\p{L}{3,}/u.test(name) && !/^(img|vid|video|screen|pxl|mov)[_\-\s]?\d/i.test(name);
        outcome = await invoke('extract_from_file', buf, {
          headers: { 'x-title': useName ? encodeURIComponent(name) : '', 'x-lang': state.lang },
        });
      }
      add.busy = false;
      cleanupListeners();
      if (!add || add.cancelled || sheetKind !== 'add') return;
      await handleOutcome(outcome);
    } catch (err) {
      add.busy = false;
      cleanupListeners();
      if (!add || add.cancelled || sheetKind !== 'add') return;
      renderFailure(String(err && err.message ? err.message : err));
    }
  }

  async function handleOutcome(o) {
    if (o.status === 'recipe') {
      const saved = await invoke('save_recipe', { recipe: o.recipe });
      state.recipes.unshift(saved);
      removeSheet();
      renderList();
      replace('#/recipe/' + encodeURIComponent(saved.id));
    } else if (o.status === 'needs_model') {
      renderModelPrompt();
    } else {
      renderNoRecipe(o);
    }
  }

  function renderFailure(msg) {
    setSheet(`
      <h2>That didn’t work</h2>
      <p class="sub">${esc(msg)}</p>
      <button class="btn primary block" id="retry">Try again</button>
      <button class="btn block" id="back-form" style="margin-top:10px">Back</button>`);
    $('#retry', sheetRoot).onclick = () => add && add.last && run(add.last);
    $('#back-form', sheetRoot).onclick = renderAddForm;
  }

  function renderNoRecipe(o) {
    const cap = o.caption ? o.caption.trim() : '';
    setSheet(`
      <h2>No recipe found</h2>
      <p class="sub">${esc(o.reason)}</p>
      ${cap ? `<button class="btn primary block" id="edit-cap">${I.edit} Turn the description into a recipe</button>` : ''}
      <button class="btn block" id="pick-video" style="margin-top:10px">${I.video} Pick a saved video</button>
      <button class="btn block" id="paste-text" style="margin-top:10px">${I.text} Paste the recipe text</button>`);
    const ec = $('#edit-cap', sheetRoot);
    if (ec) ec.onclick = () => { add.tab = 'text'; add.text = cap; add.title = o.title || ''; renderAddForm(); };
    $('#pick-video', sheetRoot).onclick = () => { add.tab = 'file'; renderAddForm(); };
    $('#paste-text', sheetRoot).onclick = () => { add.tab = 'text'; renderAddForm(); };
  }

  // ------------------------------------------------------------- speech models
  async function refreshSpeech() {
    try { state.speech = await invoke('speech_status'); } catch { state.speech = { available: false, models: [] }; }
    return state.speech;
  }

  function modelRows(models) {
    return models.map((m) => `
      <div class="model" data-id="${esc(m.id)}">
        <div class="info"><b>${esc(m.label)} <span style="font-weight:500;color:var(--ink-3)">· ${m.approx_mb} MB</span></b><small>${esc(m.note)}</small>
          <div class="bar" hidden style="margin:8px 0 0"><i></i></div></div>
        ${m.installed
          ? `<button class="mini-btn ghost" data-act="remove">Remove</button>`
          : `<button class="mini-btn" data-act="get">Download</button>`}
      </div>`).join('');
  }

  function bindModelRows(container, onInstalled) {
    $$('.model', container).forEach((row) => {
      const id = row.dataset.id;
      const btn = $('button', row);
      const bar = $('.bar', row);
      btn.onclick = async () => {
        if (btn.dataset.act === 'remove') {
          await invoke('delete_model', { id });
          await refreshSpeech();
          return onInstalled(false);
        }
        btn.disabled = true; btn.textContent = 'Downloading…'; bar.hidden = false;
        const off = await listen('model-progress', (e) => {
          if (e.payload && e.payload.id === id) $('i', bar).style.width = Math.round(e.payload.pct * 100) + '%';
        });
        try {
          await invoke('download_model', { id });
          off();
          await refreshSpeech();
          toast('Speech model ready');
          onInstalled(true);
        } catch (err) {
          off();
          btn.disabled = false; btn.textContent = 'Retry'; bar.hidden = true;
          toast('Download failed: ' + String(err).slice(0, 80));
        }
      };
    });
  }

  async function renderModelPrompt() {
    const sp = await refreshSpeech();
    if (!sp.available) {
      return renderNoRecipe({ reason: 'This video has no written recipe, and this version of the app can’t listen to videos. Paste the text instead.', caption: '' });
    }
    setSheet(`
      <h2>Let the app listen</h2>
      <p class="sub">This video has no written recipe, so I’ll listen to what’s said in it. That needs a small speech model, downloaded once and kept on your phone. Wi-Fi recommended.</p>
      ${modelRows(sp.models)}
      <button class="btn block" id="skip" style="margin-top:6px">Not now</button>`);
    bindModelRows(sheetRoot, (installed) => {
      if (installed && add && add.last) run(add.last);
      else renderModelPrompt();
    });
    $('#skip', sheetRoot).onclick = renderAddForm;
  }

  // ----------------------------------------------------------------- settings
  async function openSettings() {
    openSheet('settings', '<div class="working"><div class="spinner"></div></div>');
    const sp = await refreshSpeech();
    if (sheetKind !== 'settings') return;
    drawSettings(sp);
  }

  function drawSettings(sp) {
    setSheet(`
      <h2>Settings</h2>
      <p class="sub">Everything stays on your phone. No account, no ads, no cost.</p>
      <label class="field"><span>Language spoken in videos</span>
        <select class="select" id="lang">
          ${[['auto', 'Detect automatically'], ['en', 'English'], ['ar', 'العربية'], ['fr', 'Français']]
            .map(([v, l]) => `<option value="${v}" ${state.lang === v ? 'selected' : ''}>${l}</option>`).join('')}
        </select></label>
      <div class="section-title" style="margin-top:20px;font-size:18px"><span>Speech models</span></div>
      ${sp.available
        ? `<p class="hint" style="margin-top:0">Used only when a video has no written recipe.</p>${modelRows(sp.models)}`
        : '<p class="hint">This build doesn’t include speech recognition. Written descriptions still work.</p>'}
      <button class="btn block" id="done" style="margin-top:10px">Done</button>`);
    $('#lang', sheetRoot).onchange = (e) => { state.lang = e.target.value; ls.set('lang', state.lang); };
    $('#done', sheetRoot).onclick = requestClose;
    if (sp.available) bindModelRows(sheetRoot, () => drawSettings(state.speech));
  }

  // -------------------------------------------------------- Android share sheet
  // The native side calls this with the text of a shared link (see docs/share-sheet.md).
  window.__sahteinShare = (text) => {
    if (!text) return;
    if (sheetKind) removeSheet();
    replace('#/');
    renderHome();
    history.pushState(null, '', '#/add');
    openAdd(String(text));
  };

  // -------------------------------------------------------------------- start
  async function start() {
    try {
      state.recipes = await invoke('list_recipes');
    } catch (e) {
      state.recipes = [];
      toast('Couldn’t load recipes');
    }
    window.addEventListener('hashchange', route);
    route();
    const pending = window.__sahteinPendingShare;
    if (pending) { window.__sahteinPendingShare = null; window.__sahteinShare(pending); }
  }

  // --------------------------------------------------------------- demo (browser preview)
  function mockInvoke(cmd, args) {
    const wait = (ms, v) => new Promise((r) => setTimeout(() => r(v), ms));
    mockInvoke.db = mockInvoke.db || [
      { id: 'd1', title: 'Creamy garlic pasta', source_url: 'https://www.tiktok.com/@chef/video/1', author: 'Chef Rima', source: 'caption', created_at: 3,
        ingredients: ['200 g spaghetti', '3 cloves garlic', '1 cup cream', '30 g parmesan', 'Salt and pepper'],
        steps: ['Boil the pasta in salted water until al dente.', 'Fry the garlic in butter for one minute.', 'Add the cream and let it bubble for two minutes.', 'Toss the pasta in the sauce and finish with parmesan.'], needs_review: false },
      { id: 'd2', title: 'كبة مقلية', source: 'audio', created_at: 2, needs_review: true, transcript: 'اليوم رح نعمل كبة مقلية...',
        ingredients: ['# للعجينة', '2 كوب برغل ناعم', '500 غرام لحمة مفرومة', 'بصلة'],
        steps: ['انقع البرغل بالماء لمدة عشر دقائق.', 'اخلط اللحمة مع البصل والبهارات.', 'شكل الكبة واقلها بالزيت الساخن.'] },
    ];
    switch (cmd) {
      case 'list_recipes': return wait(80, [...mockInvoke.db].sort((a, b) => b.created_at - a.created_at));
      case 'save_recipe': {
        const i = mockInvoke.db.findIndex((r) => r.id === args.recipe.id);
        if (i >= 0) mockInvoke.db[i] = args.recipe; else mockInvoke.db.push(args.recipe);
        return wait(40, args.recipe);
      }
      case 'delete_recipe': mockInvoke.db = mockInvoke.db.filter((r) => r.id !== args.id); return wait(40);
      case 'speech_status': return wait(60, { available: true, models: [
        { id: 'base', label: 'Standard', approx_mb: 60, note: 'Fast and small. Good for clear English and French.', installed: !!mockInvoke.base },
        { id: 'small', label: 'Better', approx_mb: 190, note: 'Slower but noticeably better with Arabic and noisy videos.', installed: false }] });
      case 'download_model':
        return new Promise((res) => { let p = 0; const t = setInterval(() => { p += 0.1; emitMock('model-progress', { id: args.id, pct: Math.min(p, 1) }); if (p >= 1) { clearInterval(t); mockInvoke.base = true; res(); } }, 150); });
      case 'extract_from_link':
        return new Promise((res) => {
          const seq = ['fetching', 'reading_caption'];
          let i = 0;
          const t = setInterval(() => {
            if (i < seq.length) emitMock('progress', { stage: seq[i++] });
            else {
              clearInterval(t);
              res({ status: 'recipe', recipe: { id: 'n' + Date.now(), title: 'Shakshuka', source: 'caption', source_url: args.input, author: null, created_at: Date.now(),
                ingredients: ['4 eggs', '1 can tomatoes', '1 onion', '1 tsp cumin'], steps: ['Soften the onion.', 'Add tomatoes and cumin.', 'Crack in the eggs and cover until set.'], needs_review: false } });
            }
          }, 500);
        });
      case 'extract_from_text': return wait(300, { status: 'no_recipe', reason: 'Demo mode.', caption: args.text, title: null });
      default: return wait(10);
    }
  }

  start();
})();
