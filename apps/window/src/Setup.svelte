<script>
  import { ui } from "./lib/ui.svelte.js";
  import Integrations from "./Integrations.svelte";
  import SortGame from "./SortGame.svelte";
  import Logo from "./Logo.svelte";
  import { onMount } from "svelte";
  import { api, fmtCount, fmtSize } from "./lib/api.js";

  let { status, onrefresh, ondone, onback, notify } = $props();

  let step = $state(1);
  let folders = $state([]);
  let drives = $state([]);
  let extra = $state([]);
  let started = $state(false);

  onMount(async () => {
    let s;
    try { s = await api.suggestPlaces(); }
    catch { s = { folders: [], drives: [] }; } // "Add a folder" still works
    folders = s.folders.map((f) => ({ ...f, on: f.recommended }));
    drives = s.drives.map((d) => ({ ...d, on: false }));
  });

  const chosen = $derived([
    ...folders.filter((f) => f.on).map((f) => f.path),
    ...extra.filter((f) => f.on).map((f) => f.path),
    ...drives.filter((d) => d.on).map((d) => d.path),
  ]);

  async function addFolder() {
    const p = await api.pickFolder();
    if (p && !extra.some((x) => x.path === p) && !folders.some((x) => x.path === p)) {
      extra.push({ name: p.split("\\").filter(Boolean).pop() ?? p, path: p, on: true });
    }
  }

  async function startScan() {
    try {
      await api.startScan(chosen);
      started = true;
      step = 2;
      onrefresh();
    } catch (e) {
      notify(String(e));
    }
  }

  const scanning = $derived(!!status?.scanning);
  const last = $derived(status?.last_scan);
  const done = $derived(started && !scanning && !!last);
  const used = (d) => (d.total_bytes - d.free_bytes) / Math.max(1, d.total_bytes);

  const RING = 2 * Math.PI * 104;
  const checklist = $derived([
    { name: "Reading names and dates", sub: done ? `${fmtCount(last.files)} files, ${fmtCount(last.folders)} folders` : `${fmtCount(status?.scan_files)} files so far`, st: done ? "done" : "now" },
    { name: "Building the search index", sub: "Makes every search instant", st: done ? "done" : "todo" },
    { name: "Previews and icons", sub: "Load as you browse, no waiting", st: done ? "done" : "todo" },
  ]);
  const bigCount = $derived(fmtCount(done ? last?.files : status?.scan_files) || "0");
</script>

{#snippet check(on)}
  <svg width="12" height="12" viewBox="0 0 16 16" aria-hidden="true"><path d="M3 8.5 6.5 12 13 4.5" fill="none" stroke={on ? "var(--on-solid)" : "var(--pine)"} stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round" /></svg>
{/snippet}

<div class="setup">
  <header class="top" data-tauri-drag-region>
    <div class="brand"><Logo size={24} /><span>ferret</span></div>
    <ol class="steps" aria-label="Step {step} of 3">
      {#each ["Places", "Indexing", "Shortcut"] as label, i}
        {#if i > 0}<li class="link" class:on={i < step} aria-hidden="true"></li>{/if}
        <li class="step" class:now={i + 1 === step} class:past={i + 1 < step} aria-current={i + 1 === step ? "step" : undefined}>
          <span class="n">{#if i + 1 < step}{@render check(false)}{:else}{i + 1}{/if}</span>{label}
        </li>
      {/each}
    </ol>
  </header>

  {#if step === 1}
    <div class="content">
      <div class="narrow">
        <h1>Where do your files live?</h1>
        <p class="lead">Pick what Ferret should search. You can change this any time in Places.</p>
        <div class="list">
          {#each [...folders, ...extra] as f (f.path)}
            <label class="place" class:on={f.on}>
              <span class="tile"><svg width="18" height="18" viewBox="0 0 16 16" aria-hidden="true"><path d="M1.5 4.5v8.5h13V6h-6.5L6.5 3.5h-5z" fill="none" stroke="var(--ink-2)" stroke-width="1.5" stroke-linejoin="round" /></svg></span>
              <span class="grow"><b>{f.name}</b><span class="ellipsis">{f.note ?? f.path}</span></span>
              <input type="checkbox" bind:checked={f.on} />
            </label>
          {/each}
          {#each drives as d (d.path)}
            <label class="place" class:on={d.on}>
              <span class="tile"><svg width="18" height="18" viewBox="0 0 16 16" aria-hidden="true"><path d="M1.5 5h13v6.5h-13zM11.5 8.25h.01" fill="none" stroke="var(--ink-2)" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" /></svg></span>
              <span class="grow"><b>{d.label} ({d.letter})</b><span class="ellipsis">Whole drive{d.is_system ? ". Windows and program folders are skipped." : ""}</span></span>
              <span class="drive">
                <span class="num">{fmtSize(d.free_bytes)} free of {fmtSize(d.total_bytes)}</span>
                <span class="bar"><span style="width:{Math.round(used(d) * 100)}%" class:full={used(d) > 0.9}></span></span>
              </span>
              <input type="checkbox" bind:checked={d.on} />
            </label>
          {/each}
          <button class="add" onclick={addFolder}>
            <svg width="14" height="14" viewBox="0 0 16 16" aria-hidden="true"><path d="M8 3v10M3 8h10" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" /></svg>
            Add another folder
          </button>
        </div>
      </div>
    </div>
    <footer class="bottom">
      <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true"><path d="M4 7.5h8v6H4zM5.5 7.5V5a2.5 2.5 0 0 1 5 0v2.5" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round" /></svg>
      <span class="note">Ferret only reads names and dates. Nothing is moved, changed or uploaded.</span>
      <span class="faint">{chosen.length === 1 ? "1 place selected" : `${chosen.length} places selected`}</span>
      <button class="btn ghost" onclick={onback}>Back</button>
      <button class="btn primary" disabled={chosen.length === 0} onclick={startScan}>
        Continue <svg width="14" height="14" viewBox="0 0 16 16" aria-hidden="true"><path d="M3 8h10M9 4l4 4-4 4" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" /></svg>
      </button>
    </footer>
  {:else if step === 2}
    <div class="content">
      <div class="center">
        <h1>{done ? "Your files are ready" : "Getting to know your files"}</h1>
        <p class="lead">Names and dates first, so you can search in under a minute.</p>
        <div class="pair">
          <div class="card ringcard">
            <svg width="240" height="240" viewBox="0 0 240 240" aria-hidden="true" class:spin={!done}>
              <circle cx="120" cy="120" r="104" fill="none" stroke="var(--soft)" stroke-width="12" />
              <circle cx="120" cy="120" r="104" fill="none" stroke="var(--ink-2)" stroke-width="12" stroke-linecap="round"
                stroke-dasharray={done ? `${RING} ${RING}` : `${RING * 0.28} ${RING}`} transform="rotate(-90 120 120)" />
            </svg>
            <div class="ringtext">
              <div class="huge num" class:long={bigCount.length > 7} class:longer={bigCount.length > 9}>{bigCount}</div>
              <div class="muted">files found</div>
              <div class="badge num">{done ? `Done in ${last.seconds.toFixed(1)} s` : `${fmtCount(status?.scan_folders)} folders`}</div>
            </div>
          </div>
          <div class="card checks">
            {#each checklist as c}
              <div class="ck">
                <span class="mark {c.st}">{#if c.st === "done"}{@render check(true)}{/if}</span>
                <div><b class:todo={c.st === "todo"}>{c.name}</b><span class="num">{c.sub}</span></div>
              </div>
            {/each}
            <div class="now ellipsis">
              {#if done}{last.unreadable ? `${fmtCount(last.unreadable)} protected folders were skipped.` : "Every folder was read."}{:else}Looking in {status?.scan_current ?? "…"}{/if}
            </div>
          </div>
        </div>
        {#if done && last.error}<p class="err">{last.error}</p>{/if}
        <div class="gamewrap"><SortGame {done} /></div>
      </div>
    </div>
    <footer class="bottom">
      <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true"><path d="M4 7.5h8v6H4zM5.5 7.5V5a2.5 2.5 0 0 1 5 0v2.5" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round" /></svg>
      <span class="note">Everything stays on this PC. You can keep using Windows while this runs.</span>
      <button class="btn ghost" onclick={() => (step = 1)} disabled={scanning}>Back</button>
      <button class="btn primary" onclick={() => (step = 3)} disabled={!done}>
        Continue <svg width="14" height="14" viewBox="0 0 16 16" aria-hidden="true"><path d="M3 8h10M9 4l4 4-4 4" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" /></svg>
      </button>
    </footer>
  {:else}
    <div class="content">
      <div class="center">
        <span class="ok">{@render check(false)}</span>
        <h1>You’re all set. Try it now.</h1>
        <p class="lead">Press these keys anywhere in Windows, type a few letters, then press Enter.</p>
        <div class="keys">
          {#each ui.hotkey.split("+") as k, i (i)}<kbd class:wide={k === "Space"} style="--d:{200 + i * 140}ms">{k}</kbd>{/each}
        </div>
        <div class="stats">
          <div class="card"><b class="num">{fmtCount(last?.files)}</b><span>files ready to find</span></div>
          <div class="card"><b class="num">{fmtCount(last?.folders)}</b><span>folders</span></div>
          <div class="card"><b class="num">{status?.roots.length ?? chosen.length}</b><span>{(status?.roots.length ?? 0) === 1 ? "place searched" : "places searched"}</span></div>
          <div class="card"><b class="num">{last ? `${last.seconds.toFixed(0)} s` : "–"}</b><span>to build the index</span></div>
        </div>
        <div class="win">
          <h2>Make Ferret part of Windows</h2>
          <Integrations compact />
        </div>
        <button class="btn primary big" onclick={ondone}>
          Open Ferret <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true"><path d="M3 8h10M9 4l4 4-4 4" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" /></svg>
        </button>
        <p class="faint tray">Closing the window keeps Ferret in the tray, so the shortcut keeps working.</p>
      </div>
    </div>
  {/if}
</div>

<style>
  .gamewrap { width: 100%; max-width: 976px; }
  .win { width: min(560px, 100%); margin: 6px auto 18px; text-align: left; }
  .win h2 { margin: 0 0 10px; font-size: 14px; font-weight: 600; }
  .setup { flex: 1; min-height: 0; display: flex; flex-direction: column; }
  .top { height: 56px; flex-shrink: 0; display: flex; align-items: center; padding: 0 20px; position: relative; }
  .brand { display: flex; align-items: center; gap: 10px; font-size: 15px; font-weight: 600; }
  .steps { position: absolute; left: 50%; transform: translateX(-50%); display: flex; align-items: center; gap: 8px; margin: 0; padding: 0; list-style: none; font-size: 13px; font-weight: 500; }
  .step { display: inline-flex; align-items: center; gap: 8px; padding: 6px 12px 6px 6px; color: var(--ink-3); border-radius: 999px; border: 1px solid transparent; }
  .step.now { background: var(--card); border-color: var(--line); color: var(--ink); }
  .step.past { color: var(--ink-2); }
  .n { width: 20px; height: 20px; border-radius: 50%; border: 1px solid var(--line-strong); display: inline-flex; align-items: center; justify-content: center; font-size: 11px; }
  .now .n { background: var(--pine); border-color: var(--pine); color: var(--on-solid); }
  .past .n { background: var(--sel); border-color: var(--sel); }
  .link { width: 24px; height: 1px; background: var(--line-strong); }
  .link.on { background: var(--pine); }

  .content { flex: 1; min-height: 0; overflow-y: auto; display: flex; justify-content: center; padding: 32px 32px 24px; }
  .narrow { width: 640px; }
  .center { display: flex; flex-direction: column; align-items: center; text-align: center; margin: auto 0; }
  h1 { margin: 0; font-size: 32px; line-height: 1.15; }
  .lead { margin: 10px 0 0; font-size: 15px; line-height: 1.5; color: var(--ink-2); }

  .list { margin-top: 28px; display: flex; flex-direction: column; gap: 10px; }
  .place { display: flex; align-items: center; gap: 16px; padding: 14px 16px; border-radius: 14px; border: 1px solid var(--line); background: var(--card); cursor: pointer; transition: background 0.15s, border-color 0.15s; }
  .place:hover { border-color: var(--line-strong); }
  .place.on { background: var(--soft); border-color: var(--solid); }
  .tile { width: 40px; height: 40px; border-radius: 10px; background: var(--soft); display: flex; align-items: center; justify-content: center; flex-shrink: 0; }
  .place.on .tile { background: var(--card); }
  .grow { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 3px; }
  .grow b { font-size: 15px; font-weight: 600; }
  .grow span { font-size: 13px; color: var(--ink-3); }
  .drive { width: 150px; display: flex; flex-direction: column; align-items: flex-end; gap: 6px; font-size: 12px; color: var(--ink-3); flex-shrink: 0; }
  .bar { width: 120px; height: 4px; border-radius: 2px; background: var(--line); overflow: hidden; }
  .bar span { display: block; height: 100%; background: #525252; }
  .bar span.full { background: #b45309; }
  .add { height: 52px; border-radius: 14px; border: 1.5px dashed var(--line-strong); background: transparent; font-size: 14px; font-weight: 500; color: var(--pine); display: flex; align-items: center; justify-content: center; gap: 8px; }
  .add:hover { background: var(--card); }

  .bottom { height: 80px; flex-shrink: 0; border-top: 1px solid var(--line); background: var(--card); display: flex; align-items: center; gap: 12px; padding: 0 32px; color: var(--ink-2); font-size: 13px; }
  .bottom .note { margin-right: auto; }

  .pair { margin-top: 36px; display: flex; gap: 20px; text-align: left; }
  .ringcard { width: 340px; height: 360px; display: flex; align-items: center; justify-content: center; position: relative; box-shadow: var(--shadow); border-radius: 20px; }
  .ringcard svg { position: absolute; }
  .spin { animation: spin 1.4s linear infinite; }
  @keyframes spin { to { transform: rotate(360deg); } }
  .ringtext { position: relative; text-align: center; }
  .huge { font-size: 40px; font-weight: 600; letter-spacing: -0.03em; }
  .huge.long { font-size: 32px; }
  .huge.longer { font-size: 26px; }
  .badge { margin-top: 10px; display: inline-block; padding: 4px 10px; border-radius: 999px; background: var(--sel); font-size: 12px; font-weight: 600; color: var(--pine); }
  .checks { width: 420px; min-height: 360px; padding: 28px; display: flex; flex-direction: column; gap: 22px; box-shadow: var(--shadow); border-radius: 20px; }
  .ck { display: flex; gap: 14px; align-items: flex-start; }
  .ck div { display: flex; flex-direction: column; gap: 3px; }
  .ck b { font-size: 15px; font-weight: 600; }
  .ck b.todo { color: var(--ink-3); }
  .ck span { font-size: 13px; color: var(--ink-3); }
  .mark { width: 24px; height: 24px; border-radius: 50%; flex-shrink: 0; display: flex; align-items: center; justify-content: center; }
  .mark.done { background: var(--pine); }
  .mark.now { border: 3px solid var(--line); border-top-color: var(--pine); animation: spin 1s linear infinite; }
  .mark.todo { border: 2px solid var(--line-strong); width: 22px; height: 22px; margin: 1px; }
  .now { margin-top: auto; padding: 10px 12px; border-radius: 10px; background: var(--soft); font-size: 12px; color: var(--ink-2); }
  .err { color: var(--danger); }

  .ok { width: 56px; height: 56px; border-radius: 50%; background: var(--sel); display: flex; align-items: center; justify-content: center; margin-bottom: 20px; }
  .ok :global(svg) { width: 26px; height: 26px; }
  .keys { margin-top: 36px; display: flex; gap: 14px; }
  kbd {
    width: 120px; height: 76px; border-radius: 16px; background: var(--card); border: 1px solid var(--line);
    box-shadow: 0 4px 0 var(--key-edge), 0 8px 20px -10px rgba(0, 0, 0, 0.25);
    display: flex; align-items: flex-end; padding: 0 0 14px 18px; font: inherit; font-size: 17px; font-weight: 600; color: var(--ink-2);
    animation: press 0.5s ease-out var(--d) 2 both;
  }
  kbd.wide { width: 240px; }
  @keyframes press {
    40%, 60% { transform: translateY(3px); background: var(--sel); border-color: var(--solid); color: var(--pine); box-shadow: 0 1px 0 var(--solid); }
  }
  .stats { margin-top: 44px; display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: 12px; width: 760px; text-align: left; }
  .stats .card { padding: 18px 20px; display: flex; flex-direction: column; gap: 4px; }
  .stats b { font-size: 26px; font-weight: 600; letter-spacing: -0.02em; }
  .stats span { font-size: 13px; color: var(--ink-3); }
  .center > .btn { margin-top: 36px; box-shadow: 0 6px 16px -6px rgba(0, 0, 0, 0.35); }
  .tray { margin: 14px 0 0; font-size: 13px; }
</style>
