<script>
  import { api, fmtAgo, fmtCount } from "./lib/api.js";
  import { prefs, setTheme } from "./lib/prefs.svelte.js";
  import Integrations from "./Integrations.svelte";
  import Hotkey from "./Hotkey.svelte";

  let { status, onrefresh, onrescan, onadd, notify } = $props();

  async function remove(path) {
    try {
      const n = await api.removeRoot(path);
      notify(`Removed ${path} · ${fmtCount(n)} files no longer searched. Nothing was deleted from disk.`);
      onrefresh();
    } catch (e) {
      notify(String(e));
    }
  }

  let ai = $state(null);
  let keyText = $state("");
  api.aiSettings().then((a) => (ai = a), () => (ai = { has_key: false, enabled: false, model: "", calls: 0, input_tokens: 0, output_tokens: 0 }));
  async function saveAi(o) {
    try {
      await api.setAiSettings(o);
      ai = await api.aiSettings();
      if (o.key !== undefined) { keyText = ""; notify(o.key ? "Key saved. Open Storage to see AI matches." : "Key cleared"); }
    } catch (e) {
      notify(String(e));
    }
  }
  const PRICES = { "claude-opus-5-5": [4, 20], "claude-haiku-5-5": [0.1, 0.5] };
  const spent = $derived(ai ? ((ai.input_tokens * (PRICES[ai.model]?.[0] ?? 4) + ai.output_tokens * (PRICES[ai.model]?.[1] ?? 20)) / 1e6) : 0);

  const label = (p) => p.replace(/\\+$/, "").split("\\").filter(Boolean).pop() ?? p;
</script>

<section class="settings">
  <h1>Settings</h1>

  <div class="sec">
    <div class="about">
      <h2>Places</h2>
      <p>Ferret searches these. Removing one only takes it out of search; your files are not touched.</p>
    </div>
    <div class="body">
      {#if status?.scanning}
        <div class="banner">
          <span class="dot"></span>
          <span class="num">Updating · {fmtCount(status.scan_files)} files in {fmtCount(status.scan_folders)} folders</span>
          {#if status.scan_current}<span class="ellipsis cur">{status.scan_current}</span>{/if}
        </div>
      {/if}
      <div class="list">
        {#each status?.roots ?? [] as r (r.path)}
          <div class="item">
            <span class="tile">
              <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true">
                <path d={r.is_whole_drive ? "M1.5 5h13v6.5h-13zM11.5 8.25h.01" : "M1.5 4.5v8.5h13V6h-6.5L6.5 3.5h-5z"} fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" />
              </svg>
            </span>
            <span class="info">
              <b class="ellipsis">{r.is_whole_drive ? `Drive ${r.path.replace(/\\+$/, "")}` : label(r.path)}</b>
              <span class="ellipsis">{r.path} · updated {fmtAgo(r.last_scan_at)}</span>
            </span>
            <button class="btn small" onclick={() => remove(r.path)} disabled={status?.scanning}>Remove</button>
          </div>
        {:else}
          <div class="none">No places yet. Add a folder to start searching.</div>
        {/each}
      </div>
      <div class="row-actions">
        <button class="btn primary" onclick={onadd} disabled={status?.scanning}>
          <svg width="14" height="14" viewBox="0 0 16 16" aria-hidden="true"><path d="M8 3v10M3 8h10" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" /></svg>
          Add a folder
        </button>
        <button class="btn" onclick={onrescan} disabled={status?.scanning}>{status?.scanning ? "Updating…" : "Update now"}</button>
      </div>
    </div>
  </div>

  <div class="sec">
    <div class="about">
      <h2>Appearance</h2>
      <p>Light, Glass (your wallpaper shows softly through) or Dark. Quick search follows too.</p>
    </div>
    <div class="body looks">
      {#each [["light", "Light", "Clean white, best for reading"], ["glass", "Glass", "Blends with your wallpaper"], ["dark", "Dark", "Easy on the eyes at night"]] as [id, name, sub] (id)}
        <button class="look" class:on={prefs.theme === id} aria-pressed={prefs.theme === id} onclick={() => setTheme(id)}>
          <span class="pv {id}"><i></i><i></i></span>
          <span class="lt"><b>{name}</b><small>{sub}</small></span>
        </button>
      {/each}
    </div>
  </div>

  <div class="sec">
    <div class="about">
      <h2>Quick search</h2>
      <p>Opens over any app. Type, then press Enter to open the file. Pick other keys if another app already uses these.</p>
    </div>
    <div class="body">
      <div class="inline"><Hotkey editable /><button class="btn" onclick={() => api.showQuick()}>Try it</button></div>
    </div>
  </div>

  <div class="sec">
    <div class="about">
      <h2>Windows</h2>
      <p>How Ferret fits into Windows. Each switch works right away, and uninstalling Ferret takes all of them away.</p>
    </div>
    <div class="body"><Integrations /></div>
  </div>

  <div class="sec">
    <div class="about">
      <h2>AI matching</h2>
      <p>Ferret groups loose photos on this PC first, then sends Claude 4 small thumbnails per group and the names of your photo folders. Never whole folders, never documents. Each group is asked about once.</p>
    </div>
    <div class="body ai">
      {#if ai}
        <label class="row"><input type="checkbox" checked={ai.enabled} onchange={(e) => saveAi({ enabled: e.currentTarget.checked })} /> Use AI to match photos to folders</label>
        <div class="row">
          {#if ai.has_key}
            <span class="faint">Claude API key {ai.key_hint} saved</span>
            <button class="btn small" onclick={() => saveAi({ key: "" })}>Clear key</button>
          {:else}
            <input class="key" type="password" placeholder="Paste a Claude API key (sk-ant-...)" bind:value={keyText} />
            <button class="btn small primary" disabled={!keyText.trim()} onclick={() => saveAi({ key: keyText })}>Save</button>
          {/if}
        </div>
        <label class="row">Model
          <select value={ai.model} onchange={(e) => saveAi({ model: e.currentTarget.value })}>
            <option value="claude-opus-5-5">Claude Opus 5.5 · best matches</option>
            <option value="claude-haiku-5-5">Claude Haiku 5.5 · about 40x cheaper</option>
          </select>
        </label>
        <span class="faint sm">{ai.calls ? `${fmtCount(ai.calls)} groups asked about so far · about $${spent.toFixed(spent < 0.1 ? 3 : 2)}` : "Nothing sent yet"}. Get a key at console.anthropic.com.</span>
      {/if}
    </div>
  </div>

  <div class="sec">
    <div class="about">
      <h2>Index</h2>
      <p>Names and dates only. Nothing leaves this PC.</p>
    </div>
    <div class="body facts">
      <div class="fact">
        <span>Last full update</span>
        {#if status?.last_scan}
          {@const s = status.last_scan}
          <b class="num">{fmtCount(s.files)} files and {fmtCount(s.folders)} folders in {s.seconds.toFixed(1)} s</b>
        {:else}
          <b>Not since Ferret started</b>
        {/if}
      </div>
      <div class="fact">
        <span>Skipped on purpose</span>
        <b>Windows and program folders, AppData, Recycle Bin, and developer caches and build output (node_modules, .git, .cargo, Rust target…)</b>
      </div>
      <div class="fact">
        <span>Stored at</span>
        <b class="path ellipsis" title={status?.db_path}>{status?.db_path}</b>
      </div>
    </div>
  </div>
</section>

<style>
  .settings { flex: 1; min-width: 0; overflow-y: auto; padding: 28px 32px 40px; }
  h1 { margin: 0 0 8px; font-size: 26px; font-weight: 600; letter-spacing: -0.03em; }
  .sec { display: grid; grid-template-columns: 240px minmax(0, 1fr); gap: 32px; padding: 26px 0; border-bottom: 1px solid var(--line); }
  .sec:last-child { border-bottom: 0; }
  h2 { margin: 0; font-size: 14px; font-weight: 600; }
  .about p { margin: 6px 0 0; font-size: 13px; line-height: 1.5; color: var(--ink-3); }
  .body { min-width: 0; }

  .banner { display: flex; align-items: center; gap: 10px; margin-bottom: 10px; padding: 10px 12px; border-radius: 10px; background: var(--soft); font-size: 12.5px; color: var(--ink-2); }
  .cur { min-width: 0; flex: 1; color: var(--ink-3); }
  .dot { width: 7px; height: 7px; border-radius: 50%; background: #d97706; animation: pulse 1.2s ease-in-out infinite; flex-shrink: 0; }
  @keyframes pulse { 50% { opacity: 0.3; } }
  .list { border: 1px solid var(--line); border-radius: 12px; background: var(--card); }
  .item { display: flex; align-items: center; gap: 12px; padding: 12px 14px; }
  .item + .item { border-top: 1px solid var(--line-2); }
  .tile { width: 34px; height: 34px; border-radius: 9px; background: var(--soft); color: var(--ink-2); display: flex; align-items: center; justify-content: center; flex-shrink: 0; }
  .info { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 2px; }
  .info b { font-size: 13.5px; font-weight: 600; }
  .info span { font-size: 12px; color: var(--ink-3); }
  .none { padding: 28px; text-align: center; font-size: 13px; color: var(--ink-3); }
  .row-actions { margin-top: 12px; display: flex; gap: 8px; }

  .looks { display: grid; grid-template-columns: repeat(3, minmax(0, 200px)); gap: 12px; }
  .look { display: flex; flex-direction: column; gap: 10px; padding: 8px 8px 12px; border-radius: 12px; border: 1px solid var(--line); background: var(--card); text-align: left; transition: border-color 0.12s, box-shadow 0.12s; }
  .look:hover { border-color: #cfcfcf; }
  .look.on { border-color: var(--ink); box-shadow: 0 0 0 1px var(--ink); }
  .pv { position: relative; height: 84px; border-radius: 8px; overflow: hidden; display: flex; gap: 6px; padding: 8px; }
  .pv i { display: block; border-radius: 5px; }
  .pv i:first-child { width: 30%; }
  .pv i:last-child { flex: 1; }
  .pv.light { background: #f4f4f4; }
  .pv.light i { background: #fff; box-shadow: 0 0 0 1px #e6e6e6; }
  .pv.dark { background: #0c0c0c; }
  .pv.dark i { background: #1c1c1c; box-shadow: 0 0 0 1px #2c2c2c; }
  .pv.glass { background: linear-gradient(135deg, #f0abfc, #93c5fd 50%, #fcd34d); }
  .pv.glass i { background: rgba(255, 255, 255, 0.6); backdrop-filter: blur(6px); box-shadow: 0 0 0 1px rgba(255, 255, 255, 0.7); }
  .lt { padding: 0 4px; display: flex; flex-direction: column; gap: 2px; }
  .lt b { font-size: 13px; font-weight: 600; }
  .lt small { font-size: 12px; color: var(--ink-3); }

  .inline { display: flex; align-items: center; gap: 16px; }
  .keys { display: flex; align-items: center; gap: 4px; }
  .keys .kc { height: 26px; min-width: 30px; font-size: 12px; padding: 0 8px; }
  .plus { font-size: 12px; color: var(--ink-4); }

  .facts { display: flex; flex-direction: column; gap: 12px; }
  .fact { display: grid; grid-template-columns: 150px minmax(0, 1fr); gap: 12px; font-size: 13px; }
  .fact span { color: var(--ink-3); }
  .fact b { font-weight: 500; color: var(--ink); }
  .path { font-size: 12.5px; }
  .ai { display: flex; flex-direction: column; gap: 10px; font-size: 13px; }
  .ai .row { display: flex; align-items: center; gap: 10px; }
  .ai .key { flex: 1; max-width: 360px; height: 32px; border: 1px solid var(--line); border-radius: 8px; padding: 0 10px; font: inherit; font-size: 13px; }
  .ai select { height: 32px; border: 1px solid var(--line); border-radius: 8px; padding: 0 8px; font: inherit; font-size: 13px; background: var(--card); }
  .ai .sm { font-size: 12px; }
</style>
