<script>
  import { api, fmtCount, fmtSize, fmtDate } from "./lib/api.js";
  import Thumb from "./Thumb.svelte";
  import Folders from "./Folders.svelte";
  import { undoable } from "./lib/ui.svelte.js";

  let { drives = [], letter = $bindable(), mode = $bindable("overview"), start = $bindable(null), notify, onopen, onrescan, status } = $props();

  let view = $state(null);
  let tips = $state([]);
  let ai = $state({ on: false, error: null });
  let loading = $state(false);
  let lane = $state(2);
  let done = $state({}); // suggestion id -> batch id
  let busyId = $state(null);

  const drive = $derived(drives.find((d) => d.letter === letter) ?? drives[0]);
  // A plain string: refreshing the drive list (new objects, same drives) doesn't reload.
  const driveLetter = $derived(drive?.letter);
  let seq = 0;

  async function load() {
    if (!driveLetter) return;
    const my = ++seq;
    const l = driveLetter;
    loading = true;
    try {
      const [v, s] = await Promise.all([api.storage(l), api.suggestions()]);
      if (my !== seq) return; // the user picked another drive meanwhile
      view = v;
      tips = s.items;
      ai = { on: s.ai_on, error: s.ai_error };
      const big = v.lanes.reduce((m, l, i) => (l.bytes > v.lanes[m].bytes ? i : m), 0);
      lane = big;
    } catch (e) {
      if (my === seq) notify(String(e));
    } finally {
      if (my === seq) loading = false;
    }
  }
  $effect(() => {
    void driveLetter;
    void indexedFiles;
    if (mode === "files") return; // the Files view lists folders itself
    load();
  });
  function pickDrive(l) {
    letter = l;
    if (mode === "files") start = { path: l + "\\", at: Date.now() };
  }
  function showFiles() {
    mode = "files";
    if (!start && drive && !drive.is_system) start = { path: drive.letter + "\\", at: Date.now() };
  }

  const used = $derived(drive ? drive.total_bytes - drive.free_bytes : 0);
  const pct = $derived(drive?.total_bytes ? (used / drive.total_bytes) * 100 : 0);
  const state = $derived(pct > 90 ? ["Almost full", "hot"] : pct > 75 ? ["Getting full", "warm"] : ["Plenty of room", "ok"]);
  const SHADES = ["#171717", "#404040", "#5c5c5c", "#7a7a7a", "#9e9e9e", "#bdbdbd", "#d4d4d4", "#e2e2e2"];
  const parts = $derived.by(() => {
    if (!view) return [];
    let i = 0;
    return view.parts.map((p) => ({ ...p, color: p.id === "free" ? "#efefef" : p.id === "system" ? "repeating-linear-gradient(135deg,#cfcfcf 0 3px,#e4e4e4 3px 6px)" : SHADES[Math.min(i++, SHADES.length - 1)] }));
  });
  const total = $derived(parts.reduce((n, p) => n + p.bytes, 0) || 1);
  const mine = $derived(tips.filter((t) => t.drive === drive?.letter));
  const autoCount = $derived(tips.filter((t) => t.auto).length);
  const laneMax = $derived(view ? view.lanes.reduce((n, l) => n + l.bytes, 0) || 1 : 1);
  const insight = $derived.by(() => {
    if (!view || !view.files_count) return "";
    const [m, , old] = view.lanes;
    const share = old.bytes / laneMax;
    if (share > 0.5) return `Only ${fmtSize(m.bytes) || "0 B"} of your files on ${drive.letter} changed this month. ${fmtSize(old.bytes)} hasn’t been touched in over a year.`;
    if (m.bytes / laneMax > 0.4) return `${drive.letter} is busy: ${fmtSize(m.bytes)} of your files changed this month.`;
    return `${fmtSize(m.bytes) || "0 B"} changed this month, ${fmtSize(old.bytes)} hasn’t been touched in over a year.`;
  });

  async function move(t, always = false) {
    busyId = t.id;
    try {
      if (always) await api.setRule(t.id, true);
      const r = await api.applySuggestion(t.id);
      done = { ...done, [t.id]: r.batch };
      undoable(`Moved ${fmtCount(r.moved)} files to ${t.dest}${r.failed ? ` · ${r.failed} skipped` : ""}${always ? " · Ferret will keep doing this" : ""}`, r.batch, () => { const d = { ...done }; delete d[t.id]; done = d; onrescan?.(); });
      if (always) tips = tips.map((x) => (x.id === t.id ? { ...x, auto: true } : x));
      onrescan?.();
    } catch (e) {
      notify(String(e));
    } finally {
      busyId = null;
    }
  }
  async function undo(t) {
    busyId = t.id;
    try {
      const n = await api.undoBatch(done[t.id]);
      if (t.auto) { await api.setRule(t.id, false); tips = tips.map((x) => (x.id === t.id ? { ...x, auto: false } : x)); }
      const d = { ...done };
      delete d[t.id];
      done = d;
      notify(`Put ${fmtCount(n)} files back`);
      onrescan?.();
    } catch (e) {
      notify(String(e));
    } finally {
      busyId = null;
    }
  }
  async function addDrive() {
    try {
      await api.startScan([drive.path || `${drive.letter}\\`]);
      notify(`Ferret is reading ${drive.letter} now`);
    } catch (e) {
      notify(String(e));
    }
  }
  const dayLabel = (ms) => {
    const d = Math.floor((Date.now() - ms) / 86400000);
    return d < 1 ? "Today" : d < 2 ? "Yesterday" : new Date(ms).toLocaleDateString("en-US", { weekday: "short" });
  };
  // A plain number: effects re-run when a scan changes the index, not on every progress tick.
  const indexedFiles = $derived(`${status?.files}:${status?.last_scan?.finished_at ?? 0}`);
</script>

<section class="st" class:files={mode === "files"}>
  <div class="top">
    <h1>Storage</h1>
    <div class="tabs seg" role="tablist" aria-label="Storage view">
      <button role="tab" aria-selected={mode !== "files"} class:on={mode !== "files"} onclick={() => (mode = "overview")}>Overview</button>
      <button role="tab" aria-selected={mode === "files"} class:on={mode === "files"} onclick={showFiles}>Files</button>
    </div>
    <span class="sp"></span>
    {#if drives.length > 1}
      <div class="tabs" role="tablist">
        {#each drives as d (d.letter)}
          {@const p = d.total_bytes ? ((d.total_bytes - d.free_bytes) / d.total_bytes) * 100 : 0}
          <button role="tab" aria-selected={d.letter === drive?.letter} class:on={d.letter === drive?.letter} onclick={() => pickDrive(d.letter)} title="{d.label || 'Local disk'} ({d.letter})">
            {d.letter}<span class="mini"><span class:hot={p > 90} style="width:{p}%"></span></span>
          </button>
        {/each}
      </div>
    {/if}
  </div>

  {#if mode === "files"}
    <div class="fwrap"><Folders {drives} {start} /></div>
  {:else if drive}
    <div class="card sum">
      <div class="row">
        <div class="grow">
          <div class="name">{drive.label || "Local disk"} ({drive.letter}) · {drive.kind}{drive.is_system ? " · Windows" : ""}<span class="pill {state[1]}">{state[0]}</span></div>
          <div class="free"><b class="num">{fmtSize(drive.free_bytes)}</b><span class="num">free of {fmtSize(drive.total_bytes)}{view?.files_count ? ` · ${fmtCount(view.files_count)} of your files` : ""}</span></div>
        </div>
        <button class="link" onclick={() => onopen?.("cleanup")}>Free up space →</button>
      </div>
      <div class="bar" role="img" aria-label="What uses {drive.letter}">
        {#each parts as p (p.id)}
          <span title="{p.label} · {fmtSize(p.bytes)}" style="width:{(p.bytes / total) * 100}%;background:{p.color}"></span>
        {/each}
      </div>
      <div class="legend">
        {#each parts as p (p.id)}
          <span><i style="background:{p.color}"></i>{p.label} <b class="num">{fmtSize(p.bytes)}</b></span>
        {/each}
      </div>
      {#if view && !view.deep_at}<p class="hint">Programs, Docker and caches show up here after you run Deep clean once.</p>{/if}
    </div>

    {#if view && !view.files_count}
      <div class="card empty">
        <div>
          <b>Ferret isn’t looking at {drive.letter} yet</b>
          <p>Add it and Ferret will show what’s on it, spot files that belong somewhere else, and keep it tidy.</p>
        </div>
        <button class="btn primary" onclick={addDrive}>Add {drive.letter} to Ferret</button>
      </div>
    {:else if view}
      <div class="head">
        <h2>Ferret noticed</h2>
        <span class="sub">Files on {drive.letter} that belong somewhere else</span>
        <span class="auto"><i class:on={autoCount > 0}></i>{autoCount ? `Autopilot on for ${autoCount} rule${autoCount > 1 ? "s" : ""}` : "Autopilot off"}</span>
      </div>
      <div class="aibar">
        {#if ai.on}
          <span class="ai on">AI</span><span>Ferret looks at a few photos from each group to match them to your folders.</span>
          {#if ai.error}<span class="err">{ai.error}</span>{/if}
        {:else}
          <span class="ai">AI</span><span>Matching by names and dates. Turn on AI matching to sort photos by what's in them.</span>
          <button class="link" onclick={() => onopen?.("places")}>Set up →</button>
        {/if}
      </div>
      {#if mine.length}
        <div class="tips">
          {#each mine.slice(0, 6) as t (t.id)}
            {@const isDone = !!done[t.id]}
            <div class="card tip" class:done={isDone}>
              <div class="thumbs">
                {#each t.sample as p (p)}
                  <span class="tb"><Thumb path={p} ext={p.split(".").pop()} px={128} icon={22} /></span>
                {/each}
              </div>
              <b>{t.title}</b>
              <p>{t.why}</p>
              <span class="dest" title={t.dest}>
                <svg width="13" height="13" viewBox="0 0 16 16" aria-hidden="true"><path d="M1.5 4.5v8.5h13V6h-6.5L6.5 3.5h-5z" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linejoin="round" /></svg>
                <span class="ellipsis">{t.dest}</span><span class="num sz">{fmtSize(t.bytes)}</span>
              </span>
              <div class="acts">
                {#if isDone}
                  <button class="btn ok" disabled>✓ Moved</button>
                  <button class="btn" disabled={busyId === t.id} onclick={() => undo(t)}>Undo</button>
                {:else}
                  <button class="btn primary" disabled={busyId === t.id} onclick={() => move(t)}>{busyId === t.id ? "Moving…" : t.verb}</button>
                  <button class="btn" disabled={busyId === t.id} onclick={() => move(t, true)} title="Move these now and keep doing it for new files">{t.auto ? "✓ Always on" : "Always do this"}</button>
                {/if}
              </div>
            </div>
          {/each}
        </div>
      {:else}
        <div class="card calm">
          <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true"><path d="M3 8.5 6.5 12 13 4.5" fill="none" stroke="var(--ok)" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" /></svg>
          <span><b>Nothing out of place on {drive.letter}.</b> Ferret checks again after every index update.</span>
        </div>
      {/if}

      <div class="cols">
        <div>
          <h2>How you use {drive.letter}</h2>
          <div class="card lanes">
            <p class="insight">{insight}</p>
            {#each view.lanes as l, i (l.label)}
              <button class="lane" class:on={lane === i} onclick={() => (lane = i)}>
                <span class="lt"><b>{l.label}</b><small>{l.sub}</small><b class="num r">{fmtSize(l.bytes) || "0 B"}</b></span>
                <span class="lb"><span class="l{i}" style="width:{(l.bytes / laneMax) * 100}%"></span></span>
                {#if lane === i && l.items.length}
                  <span class="chips">
                    {#each l.items as [name, b] (name)}<span class="chip">{name} · <span class="num">{fmtSize(b)}</span></span>{/each}
                  </span>
                {/if}
              </button>
            {/each}
          </div>
        </div>
        <div>
          <h2>New on {drive.letter} this week</h2>
          <div class="card feed">
            {#each view.feed as f, i (i)}
              <div class="fi">
                <span class="day">{dayLabel(f.at)}</span>
                <span class="fth" class:ferret={f.kind === "ferret"}>
                  {#if f.kind === "ferret"}
                    <svg width="15" height="15" viewBox="0 0 16 16" aria-hidden="true"><path d="M2 8h9M8 4.5 11.5 8 8 11.5M13.5 3v10" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" /></svg>
                  {:else if f.sample}<Thumb path={f.sample} ext={f.sample.split(".").pop()} px={96} icon={18} />{/if}
                </span>
                <span class="fw"><b class="ellipsis">{f.what}</b><small class="ellipsis">{f.place}</small></span>
                <span class="num fb">{f.bytes ? fmtSize(f.bytes) : ""}</span>
              </div>
            {:else}
              <p class="none">Nothing new this week.</p>
            {/each}
          </div>
        </div>
      </div>
    {:else if loading}
      <p class="none">Reading {drive.letter}…</p>
    {/if}
  {/if}
</section>

<style>
  .st { flex: 1; min-width: 0; overflow-y: auto; padding: 28px 32px 40px; }
  .top { display: flex; align-items: center; gap: 16px; }
  .top .sp { flex: 1; }
  .st.files { display: flex; flex-direction: column; overflow: hidden; padding-bottom: 0; }
  .fwrap { flex: 1; min-height: 0; display: flex; margin: 18px -32px 0; border-top: 1px solid var(--line); }
  h1 { margin: 0; font-size: 26px; font-weight: 600; letter-spacing: -0.03em; }
  h2 { margin: 0 0 10px; font-size: 15px; font-weight: 600; }
  .card { border: 1px solid var(--line); border-radius: 14px; background: var(--card); }
  .tabs { display: flex; gap: 4px; padding: 3px; border-radius: 10px; background: var(--soft); }
  .tabs button { height: 32px; padding: 0 12px; border: 0; border-radius: 8px; background: transparent; font: inherit; font-size: 13px; font-weight: 500; color: var(--ink-3); display: flex; align-items: center; gap: 8px; }
  .tabs button.on { background: var(--card); color: var(--ink); box-shadow: 0 1px 2px rgba(0,0,0,.08); }
  .mini { width: 34px; height: 5px; border-radius: 999px; background: var(--track); overflow: hidden; }
  .mini span { display: block; height: 100%; background: var(--ink); }
  .mini span.hot { background: #dc2626; }

  .sum { margin-top: 18px; padding: 20px 22px 18px; }
  .row { display: flex; align-items: flex-end; gap: 20px; }
  .grow { flex: 1; min-width: 0; }
  .name { display: flex; align-items: center; gap: 10px; font-size: 13px; color: var(--ink-3); }
  .pill { font-size: 11.5px; font-weight: 600; padding: 2px 9px; border-radius: 999px; }
  .pill.hot { background: #fee2e2; color: #b91c1c; }
  .pill.warm { background: #fef3c7; color: #92400e; }
  .pill.ok { background: #ecfdf3; color: #067647; }
  .free { margin-top: 6px; display: flex; align-items: baseline; gap: 10px; }
  .free b { font-size: 34px; font-weight: 600; letter-spacing: -0.04em; }
  .free span { font-size: 14px; color: var(--ink-2); }
  .link { border: 0; background: none; padding: 4px 0; font: inherit; font-size: 13px; font-weight: 500; color: var(--ink-2); white-space: nowrap; }
  .link:hover { color: var(--ink); text-decoration: underline; text-underline-offset: 3px; }
  .bar { margin-top: 16px; height: 12px; display: flex; gap: 2px; border-radius: 999px; overflow: hidden; }
  .bar span { min-width: 2px; transition: width 0.4s ease; }
  .legend { margin-top: 10px; display: flex; flex-wrap: wrap; gap: 6px 16px; font-size: 12px; color: var(--ink-2); }
  .legend span { display: flex; align-items: center; gap: 6px; }
  .legend i { width: 9px; height: 9px; border-radius: 3px; display: inline-block; }
  .legend b { font-weight: 600; color: var(--ink); }
  .hint { margin: 10px 0 0; font-size: 12px; color: var(--ink-3); }

  .empty { margin-top: 22px; padding: 20px 22px; display: flex; align-items: center; gap: 20px; }
  .empty div { flex: 1; }
  .empty b { font-size: 15px; font-weight: 600; }
  .empty p { margin: 4px 0 0; font-size: 13px; color: var(--ink-3); }

  .head { margin: 26px 0 10px; display: flex; align-items: baseline; gap: 10px; }
  .head h2 { margin: 0; }
  .sub { font-size: 12.5px; color: var(--ink-4, #8f8f8f); }
  .auto { margin-left: auto; display: flex; align-items: center; gap: 6px; font-size: 12.5px; color: var(--ink-2); }
  .auto i { width: 7px; height: 7px; border-radius: 50%; background: #c4c4c4; }
  .auto i.on { background: #16a34a; }
  .aibar { display: flex; align-items: center; gap: 8px; margin: -2px 0 10px; font-size: 12.5px; color: var(--ink-3); }
  .aibar .link { font-size: 12.5px; padding: 0; }
  .ai { font-size: 10.5px; font-weight: 700; letter-spacing: 0.04em; padding: 2px 6px; border-radius: 5px; background: var(--soft); color: var(--ink-3); }
  .ai.on { background: var(--solid); color: var(--on-solid); }
  .err { color: var(--warn); }
  .tips { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 12px; }
  .tip { padding: 14px; display: flex; flex-direction: column; gap: 8px; }
  .tip.done { background: var(--soft2); }
  .thumbs { height: 56px; display: grid; grid-template-columns: repeat(6, 1fr); gap: 4px; margin-bottom: 2px; }
  .tb { position: relative; border-radius: 6px; overflow: hidden; background: var(--soft); }
  .tip b { font-size: 13.5px; font-weight: 600; }
  .tip p { margin: 0; font-size: 12.5px; line-height: 1.45; color: var(--ink-3); }
  .dest { display: flex; align-items: center; gap: 6px; font-size: 12px; color: var(--ink-2); min-width: 0; }
  .dest .sz { margin-left: auto; color: var(--ink-3); flex-shrink: 0; }
  .acts { margin-top: auto; padding-top: 4px; display: flex; gap: 8px; }
  .acts .btn { height: 32px; font-size: 12.5px; }
  .btn.ok { background: #ecfdf3; color: #067647; border-color: transparent; }
  .calm { padding: 14px 16px; display: flex; align-items: center; gap: 10px; font-size: 13px; color: var(--ink-3); }
  .calm b { color: var(--ink); font-weight: 600; }

  .cols { margin-top: 26px; display: grid; grid-template-columns: 1.1fr 1fr; gap: 20px; align-items: start; }
  .lanes { padding: 16px 12px 10px; }
  .insight { margin: 0 4px 12px; font-size: 13.5px; line-height: 1.5; color: var(--ink-2); }
  .lane { width: 100%; display: flex; flex-direction: column; gap: 7px; padding: 9px 8px; border: 0; border-radius: 10px; background: transparent; font: inherit; text-align: left; color: inherit; }
  .lane.on { background: var(--soft); }
  .lt { display: flex; align-items: baseline; gap: 8px; font-size: 13px; }
  .lt b { font-weight: 600; }
  .lt small { font-size: 12px; color: var(--ink-4, #8f8f8f); }
  .lt .r { margin-left: auto; }
  .lb { height: 8px; border-radius: 999px; background: var(--track); overflow: hidden; }
  .lb span { display: block; height: 100%; border-radius: 999px; transition: width 0.4s ease; }
  .l0 { background: var(--ink); }
  .l1 { background: #7a7a7a; }
  .l2 { background: #d97706; }
  .chips { display: flex; flex-wrap: wrap; gap: 6px; }
  .chip { font-size: 12px; padding: 3px 9px; border-radius: 999px; background: var(--card); border: 1px solid var(--line); color: var(--ink-2); }

  .feed { padding: 6px 14px; }
  .fi { display: flex; align-items: center; gap: 12px; padding: 9px 0; }
  .fi + .fi { border-top: 1px solid var(--line-2); }
  .day { width: 62px; font-size: 11.5px; color: var(--ink-3); flex-shrink: 0; }
  .fth { position: relative; width: 32px; height: 32px; border-radius: 8px; overflow: hidden; background: var(--soft); flex-shrink: 0; display: flex; align-items: center; justify-content: center; }
  .fth.ferret { background: #ecfdf3; color: #067647; }
  .fw { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 1px; }
  .fw b { font-size: 13px; font-weight: 500; }
  .fw small { font-size: 12px; color: var(--ink-3); }
  .fb { font-size: 12.5px; font-weight: 600; }
  .none { margin: 12px 0; font-size: 13px; color: var(--ink-3); }
</style>
