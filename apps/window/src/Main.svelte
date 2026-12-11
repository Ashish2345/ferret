<script>
  import { untrack } from "svelte";
  import { onMount } from "svelte";
  import { listen } from "@tauri-apps/api/event";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { api, fmtAgo, fmtCount, fmtSize } from "./lib/api.js";
  import Logo from "./Logo.svelte";
  import { prefs, applyLook, toggleMini } from "./lib/prefs.svelte.js";
  import Welcome from "./Welcome.svelte";
  import Setup from "./Setup.svelte";
  import Home from "./Home.svelte";
  import Search from "./Search.svelte";
  import Places from "./Places.svelte";
  import Library from "./Library.svelte";
  import CleanUp from "./CleanUp.svelte";
  import Storage from "./Storage.svelte";
    import ContextMenu from "./ContextMenu.svelte";
  import { ui, toast as showToast, browseTo } from "./lib/ui.svelte.js";

  const win = getCurrentWindow();

  let status = $state(null);
  let lib = $state(null);
  let cleanBytes = $state(0);
  // welcome | setup | home | recent | image | video | audio | document | archive | installer | important | cleanup | places | search
  let view = $state("home");
  let back = "home";
  let query = $state("");
  let searchBox = $state();
  export function notify(msg) {
    showToast(msg);
  }
  // Folders live inside Storage (Overview | Files); "Show in Ferret" opens Files there.
  let folderStart = $state(null);
  let storageMode = $state("overview");
  $effect(() => {
    const b = ui.browse;
    if (!b) return;
    untrack(() => {
      folderStart = b;
      const l = b.path.slice(0, 2).toUpperCase();
      if (drives.some((d) => d.letter === l)) storageDrive = l;
      storageMode = "files";
      go("storage");
    });
  });

  async function refresh() {
    try {
      status = await api.status();
    } catch (e) {
      notify(String(e));
    }
  }

  let drives = $state([]);
  let storageDrive = $state(null);
  function openDrive(letter, e) {
    e?.stopPropagation();
    storageDrive = letter ?? drives[0]?.letter;
    storageMode = "overview";
    go("storage");
  }
  async function refreshLibrary() {
    api.suggestPlaces().then((sp) => (drives = sp.drives.slice().sort((a, b) => b.is_system - a.is_system || a.free_bytes / a.total_bytes - b.free_bytes / b.total_bytes)), () => {});
    try {
      lib = await api.library();
      const groups = await api.cleanup();
      cleanBytes = groups.reduce((a, g) => a + g.bytes, 0);
    } catch (e) {
      notify(String(e));
    }
  }

  // While scanning, ask again 350 ms after each answer (never two questions at once,
  // so an old "still scanning" can't arrive after "done").
  let polling = false;
  const scanning = $derived(!!status?.scanning);
  $effect(() => {
    if (!scanning || polling) return;
    polling = true;
    (async () => {
      while (status?.scanning) {
        await new Promise((r) => setTimeout(r, 350));
        await refresh();
      }
      polling = false;
    })();
  });

  // Counts follow the index.
  $effect(() => {
    void indexedFiles;
    if (libReady) refreshLibrary();
  });

  onMount(() => {
    applyLook();
    refresh().then(() => {
      if (status && status.roots.length === 0) view = "welcome";
      else api.startupFolder().then((p) => p && browseTo(p), () => {});
    });
    const offs = [
      listen("scan-finished", (e) => {
        refresh();
        const s = e.payload;
        if (s.error) notify(`Scan stopped: ${s.error}`);
        else if (view !== "setup") notify(`Index updated · ${fmtCount(s.files)} files in ${s.seconds.toFixed(1)} s`);
        // Autopilot: apply the "Always do this" rules to whatever is new.
        if (!s.error) api.autopilot().then((bs) => {
          const n = bs.reduce((a, b) => a + b.moves.length, 0);
          if (n) { notify(`Autopilot filed ${fmtCount(n)} files · ${bs.map((b) => b.dest).join(", ")}`); rescan(); }
        }, () => {});
      }),
      listen("set-query", (e) => {
        view = "search";
        query = e.payload;
        setTimeout(() => searchBox?.focus(), 20);
      }),
      listen("rescan", () => rescan()),
      listen("index-ready", () => { refresh(); refreshLibrary(); }),
      // "Open in Ferret" from File Explorer while Ferret is already running.
      listen("open-folder", (e) => browseTo(e.payload)),
    ];
    const onKey = (e) => {
      if (e.ctrlKey && e.key.toLowerCase() === "f" && !firstRun) {
        e.preventDefault();
        searchBox?.focus();
      }
      if (e.key === "Escape" && view === "search" && document.activeElement === searchBox) {
        query = "";
        view = back;
        searchBox.blur();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => {
      offs.forEach((p) => p.then((f) => f()));
      window.removeEventListener("keydown", onKey);
      clearInterval(poll);
    };
  });

  async function rescan() {
    try {
      await api.startScan([]);
      await refresh();
    } catch (e) {
      notify(String(e));
    }
  }

  async function addFolder() {
    const p = await api.pickFolder();
    if (!p) return;
    try {
      await api.startScan([p]);
      refresh();
      view = "places";
    } catch (e) {
      notify(String(e));
    }
  }

  function go(v) {
    view = v;
    if (v !== "search") {
      back = v;
      query = "";
    }
  }

  function typed() {
    if (query.trim()) view = "search";
    else view = back;
  }

  const lastScanAt = $derived(Math.max(0, ...(status?.roots ?? []).map((r) => r.last_scan_at ?? 0)));
  const firstRun = $derived(view === "welcome" || view === "setup");
  const shelf = (k) => lib?.shelves.find((s) => s.kind === k);
  const libraryNav = [
    ["image", "Images", "M2 3h12v10H2zM2 10.5l3.5-3 3 2.5 2-1.5 3.5 3M10.5 6.5h.01"],
    ["video", "Videos", "M1.5 4h9v8h-9zM10.5 7l4-2.5v7l-4-2.5"],
    ["audio", "Music", "M6 12V3l7-1.5V10.5M6 12a2 2 0 1 1-4 0 2 2 0 0 1 4 0zM13 10.5a2 2 0 1 1-4 0 2 2 0 0 1 4 0z"],
    ["document", "Documents", "M3.5 1.5h6l3 3v10h-9zM9.5 1.5v3h3M5.5 8h5M5.5 10.5h5"],
    ["archive", "Archives", "M1.5 3h13v3h-13zM2.5 6v7.5h11V6M6.5 9h3"],
    ["installer", "Installers", "M8 1.5v8M4.5 6 8 9.5 11.5 6M2 11v3h12v-3"],
  ];
  const titles = Object.fromEntries(libraryNav.map(([k, t]) => [k, t]));
  // A plain number: effects re-run when a scan changes the index, not on every progress tick.
  const indexedFiles = $derived(`${status?.files}:${status?.last_scan?.finished_at ?? 0}`);
  const libReady = $derived(!!status && !status.scanning && status.roots.length > 0);
</script>

{#snippet controls()}
  <div class="controls">
    <button aria-label="Minimize" onclick={() => win.minimize()}><svg width="10" height="10" aria-hidden="true"><path d="M0 5h10" stroke="currentColor" /></svg></button>
    <button aria-label="Maximize" onclick={() => win.toggleMaximize()}><svg width="10" height="10" aria-hidden="true"><rect x="0.5" y="0.5" width="9" height="9" rx="1" fill="none" stroke="currentColor" /></svg></button>
    <button aria-label="Close to tray" class="close" onclick={() => win.close()}><svg width="10" height="10" aria-hidden="true"><path d="M0 0l10 10M10 0L0 10" stroke="currentColor" /></svg></button>
  </div>
{/snippet}

{#snippet navItem(id, label, d, count)}
  <button class="nav" class:active={view === id || (view === "search" && back === id)} aria-current={view === id ? "page" : undefined} title={prefs.mini ? label : undefined} onclick={() => go(id)}>
    <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true"><path {d} fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" /></svg>
    <span class="label">{label}</span>
    {#if count && count !== "0"}<span class="count num">{count}</span>{/if}
  </button>
{/snippet}

{#if firstRun}
  <div class="first">
    <div class="first-controls" data-tauri-drag-region>{@render controls()}</div>
    {#if view === "welcome"}
      <Welcome onstart={() => (view = "setup")} onskip={() => go("home")} />
    {:else}
      <Setup {status} onrefresh={refresh} ondone={() => { go("home"); refresh(); }} onback={() => (view = "welcome")} {notify} />
    {/if}
  </div>
{:else}
  <div class="app" style="--side-w: {prefs.mini ? 64 : 240}px">
    <nav class="sidebar" class:mini={prefs.mini} aria-label="Main">
      <div class="brand" data-tauri-drag-region>
        <span class="mark"><Logo size={26} /></span>
        <span class="word">ferret</span>
        <button class="iconbtn side-toggle" onclick={toggleMini} aria-label={prefs.mini ? "Show sidebar" : "Hide sidebar"} title={prefs.mini ? "Show sidebar" : "Hide sidebar"}>
          <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true"><rect x="1.75" y="2.75" width="12.5" height="10.5" rx="2" fill="none" stroke="currentColor" stroke-width="1.4" /><path d="M6 3v10" stroke="currentColor" stroke-width="1.4" /></svg>
        </button>
      </div>
      <div class="navs">

      {@render navItem("home", "Home", "M2 7.5 8 2.5l6 5V14H10v-4H6v4H2z")}
      {@render navItem("recent", "Recent", "M8 14.5A6.5 6.5 0 1 0 8 1.5a6.5 6.5 0 0 0 0 13zM8 4.5V8l2.5 1.5")}

      <div class="group">Library</div>
      {#each libraryNav as [id, label, d]}
        {@render navItem(id, label, d, shelf(id) ? fmtCount(shelf(id).count) : "")}
      {/each}

      <div class="group">Yours</div>
      {@render navItem("important", "Important", "M8 1.8l1.9 3.9 4.3.6-3.1 3 .7 4.3L8 11.6l-3.8 2 .7-4.3-3.1-3 4.3-.6z", lib ? fmtCount(lib.important) : "")}
      <div class="nav disabled" title="Collections are coming soon">
        <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true"><path d="M8 3v10M3 8h10" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" /></svg>
        <span class="label">New collection</span>
        <span class="soon">Soon</span>
      </div>

      <div class="rule"></div>
      <button class="nav" class:active={view === "cleanup"} aria-current={view === "cleanup" ? "page" : undefined} onclick={() => go("cleanup")}>
        <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true"><path d="M3 4.5h10M6.5 4.5V3h3v1.5M4.5 4.5l.7 9h5.6l.7-9" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" /></svg>
        <span class="label">Clean up</span>
        {#if cleanBytes > 0}<span class="badge num">{fmtSize(cleanBytes)}</span>{/if}
      </button>

      </div>
      <div class="foot">
      <div class="idx" class:busy={status?.scanning}>
        <span class="sdot"></span>
        <span class="itext">
          {#if status?.loading}Loading your files…{:else if status?.scanning}Updating · <b class="num">{fmtCount(status.scan_files)}</b> files{:else}Updated <b>{fmtAgo(lastScanAt)}</b>{/if}
        </span>
        <button class="iconbtn small" onclick={rescan} disabled={status?.scanning} aria-label="Update index now" title="Update index now">
          <svg class:spin={status?.scanning} width="14" height="14" viewBox="0 0 16 16" aria-hidden="true"><path d="M13.5 8A5.5 5.5 0 1 1 11.8 4M13.5 2v3.5H10" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" /></svg>
        </button>
      </div>
      {@render navItem("places", status?.scanning ? "Updating index…" : "Settings", "M8 10a2 2 0 1 0 0-4 2 2 0 0 0 0 4zM13 8l1.5-1-1-2-1.8.4-1-.8L10.5 2.8h-2.2L8 4.6l-1 .6L5.2 4.6l-1.1 1.9L5.3 8 4.1 9.5l1.1 1.9 1.8-.6 1 .6.3 1.8h2.2l.3-1.8 1-.6 1.8.6 1-1.9z")}
      {#if prefs.mini}
        <button class="minidisk" onclick={() => openDrive()} title={drives.map((d) => `${d.letter} ${fmtSize(d.free_bytes)} free of ${fmtSize(d.total_bytes)}`).join("\n")}>
          {#each drives.slice(0, 3) as d (d.letter)}
            {@const pct = d.total_bytes ? ((d.total_bytes - d.free_bytes) / d.total_bytes) * 100 : 0}
            <span class="mrow"><span>{d.letter.replace(":", "")}</span><span class="dbar"><span class:hot={pct > 90} style="width:{pct}%"></span></span></span>
          {/each}
        </button>
      {:else}
      <button class="disk" class:active={view === "storage"} onclick={() => openDrive()} title="Open Storage">
        <span class="dh">
          <b>Storage</b>
          {#if drives.length > 2}<span class="dsum num">{fmtSize(drives.reduce((n, d) => n + d.free_bytes, 0))} free</span>{/if}
          <svg width="12" height="12" viewBox="0 0 16 16" aria-hidden="true"><path d="M6 3.5 10.5 8 6 12.5" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" /></svg>
        </span>
        {#if drives.length <= 2}
          {#each drives as d (d.letter)}
            {@const pct = d.total_bytes ? ((d.total_bytes - d.free_bytes) / d.total_bytes) * 100 : 0}
            <span class="drv" role="link" tabindex="-1" onclick={(e) => openDrive(d.letter, e)}>
              <span class="dl"><span>{d.label || "Local disk"} ({d.letter})</span><span class="num">{Math.round(pct)}%</span></span>
              <span class="dbar"><span class:hot={pct > 90} style="width:{pct}%"></span></span>
              <span class="ds num">{fmtSize(d.free_bytes)} free of {fmtSize(d.total_bytes)}</span>
            </span>
          {/each}
        {:else}
          <span class="compact">
            {#each drives.slice(0, 4) as d (d.letter)}
              {@const pct = d.total_bytes ? ((d.total_bytes - d.free_bytes) / d.total_bytes) * 100 : 0}
              <span class="crow" role="link" tabindex="-1" onclick={(e) => openDrive(d.letter, e)} title="{d.label || 'Local disk'} ({d.letter}) · {fmtSize(d.free_bytes)} free of {fmtSize(d.total_bytes)}">
                <span class="cl">{d.letter}</span>
                <span class="dbar"><span class:hot={pct > 90} style="width:{pct}%"></span></span>
                <span class="cf num" class:hot={pct > 90}>{fmtSize(d.free_bytes)}</span>
              </span>
            {/each}
            {#if drives.length > 4}<span class="more">+{drives.length - 4} more drives</span>{/if}
          </span>
        {/if}
      </button>
      {/if}
      </div>
    </nav>

    <div class="col">
      <header class="titlebar" data-tauri-drag-region>
        <label class="searchbox">
          <svg width="15" height="15" viewBox="0 0 16 16" aria-hidden="true"><path d="M7 12A5 5 0 1 0 7 2a5 5 0 0 0 0 10zM10.6 10.6 14.5 14.5" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" /></svg>
          <input
            bind:this={searchBox}
            bind:value={query}
            oninput={typed}
            placeholder="Search, or try “pdfs from last week”…"
            aria-label="Search your files"
            spellcheck="false"
          />
          {#if query}
            <button class="clear" aria-label="Clear search" onclick={() => { query = ""; view = back; searchBox.focus(); }}>
              <svg width="8" height="8" aria-hidden="true"><path d="M0 0l8 8M8 0L0 8" stroke="currentColor" stroke-width="1.4" /></svg>
            </button>
          {:else}
            <span class="kc">Ctrl</span><span class="kc">F</span>
          {/if}
        </label>
        <span class="hfill" data-tauri-drag-region></span>
        {@render controls()}
      </header>
      <main>
        {#if view === "search"}
          <Search bind:query {status} {notify} />
        {:else if view === "places"}
          <Places {status} onrefresh={refresh} onrescan={rescan} onadd={addFolder} {notify} />
        {:else if view === "storage"}
          <Storage {drives} bind:letter={storageDrive} bind:mode={storageMode} bind:start={folderStart} {status} {notify} onopen={go} onrescan={rescan} />
        {:else if view === "cleanup"}
          <CleanUp {status} onchanged={() => { refresh(); refreshLibrary(); }} {notify} />
        {:else if view === "recent"}
          {#key view}<Library source="recent" title="Recent" {status} {notify} onstar={refreshLibrary} />{/key}
        {:else if view === "important"}
          {#key view}<Library source="important" title="Important" {status} {notify} onstar={refreshLibrary} />{/key}
        {:else if titles[view]}
          {#key view}<Library source={view} title={titles[view]} {status} {notify} onstar={refreshLibrary} />{/key}
        {:else}
          <Home {status} {lib} {lastScanAt} {cleanBytes} onrescan={rescan} onopen={go} {notify} />
        {/if}
      </main>
    </div>
  </div>
{/if}

<ContextMenu />
{#if ui.toast}
  {#key ui.toast.id}
    <div class="toast" role="status">
      <span>{ui.toast.text}</span>
      {#if ui.toast.action}<button onclick={() => { const a = ui.toast.action; ui.toast = null; a.run(); }}>{ui.toast.action.label}</button>{/if}
    </div>
  {/key}
{/if}

<style>
  .first { height: 100%; display: flex; flex-direction: column; position: relative; }
  .first-controls { position: absolute; top: 0; right: 0; left: 0; height: 40px; display: flex; justify-content: flex-end; z-index: 2; }

  .controls { display: flex; align-self: flex-start; }
  .controls button { width: 46px; height: 36px; border: 0; background: transparent; color: var(--ink-3); display: flex; align-items: center; justify-content: center; }
  .controls button:hover { background: rgba(0, 0, 0, 0.05); color: var(--ink); }
  .controls .close:hover { background: #c42b1c; color: #fff; }

  .app { height: 100%; display: flex; }
  .sidebar { width: 240px; flex-shrink: 0; background: var(--side); border-right: 1px solid var(--line); display: flex; flex-direction: column; transition: width 0.18s ease; }
  .navs { flex: 1; min-height: 0; overflow-y: auto; padding: 10px 10px 8px; display: flex; flex-direction: column; }
  .navs::-webkit-scrollbar-thumb { background-color: transparent; }
  .navs:hover::-webkit-scrollbar-thumb { background-color: rgba(0, 0, 0, 0.16); }
  .foot { flex-shrink: 0; padding: 8px 10px 12px; border-top: 1px solid var(--line); display: flex; flex-direction: column; gap: 4px; }
  .brand { height: 60px; flex-shrink: 0; display: flex; align-items: center; gap: 10px; padding: 0 10px 0 18px; border-bottom: 1px solid var(--line); font-size: 17px; font-weight: 700; letter-spacing: -0.02em; }
  .word { flex: 1; }
  .side-toggle { color: var(--ink-4); }
  .sidebar.mini { width: 64px; }
  .mini .brand { flex-direction: column; justify-content: center; gap: 0; padding: 0; }
  .mark { display: flex; }
  .mini .brand { position: relative; }
  .mini .mark { transition: opacity 0.12s; }
  .mini .side-toggle { position: absolute; left: 50%; top: 50%; transform: translate(-50%, -50%); opacity: 0; color: var(--ink); }
  .mini .brand:hover .mark, .mini .brand:focus-within .mark { opacity: 0; }
  .mini .brand:hover .side-toggle, .mini .side-toggle:focus-visible { opacity: 1; }
  .mini .word, .mini .label, .mini .count, .mini .badge, .mini .soon, .mini .group { display: none; }
  .mini .navs { padding: 10px 8px; align-items: center; }
  .mini .nav { width: 40px; height: 38px; justify-content: center; padding: 0; position: relative; }
  .mini .rule { margin: 10px 6px; width: 32px; }
  .mini .foot { padding: 8px; align-items: center; }
  .minidisk { width: 46px; padding: 8px 6px; border: 1px solid var(--line); border-radius: 10px; background: var(--card); display: flex; flex-direction: column; gap: 7px; }
  .mrow { display: flex; flex-direction: column; gap: 3px; font-size: 10.5px; font-weight: 600; color: var(--ink-2); text-align: left; }
  .nav { height: 34px; flex-shrink: 0; display: flex; align-items: center; gap: 11px; padding: 0 10px; margin-bottom: 1px; border: 0; border-radius: 8px; background: transparent; color: var(--ink-2); font-size: 13.5px; font-weight: 500; text-align: left; }
  .nav svg { color: var(--ink-3); flex-shrink: 0; }
  .nav:hover { background: rgba(0, 0, 0, 0.045); color: var(--ink); }
  .nav.active { background: rgba(0, 0, 0, 0.075); color: var(--ink); font-weight: 600; }
  .nav.active svg { color: var(--ink); }
  .label { flex: 1; min-width: 0; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .count { font-size: 12px; color: var(--ink-4); font-weight: 500; }
  .nav.disabled { color: var(--ink-4); cursor: default; }
  .nav.disabled:hover { background: transparent; color: var(--ink-4); }
  .nav.disabled svg { color: var(--ink-4); }
  .soon { font-size: 11px; padding: 1px 7px; border-radius: 999px; border: 1px solid var(--line); color: var(--ink-3); }
  .group { margin: 14px 10px 6px; font-size: 11.5px; font-weight: 600; color: var(--ink-4); }
  .group svg.shut { transform: rotate(-90deg); }
  .rule { height: 1px; margin: 10px 10px; background: var(--line); flex-shrink: 0; }
  .badge { font-size: 11.5px; font-weight: 600; padding: 2px 8px; border-radius: 999px; background: var(--track); color: var(--ink); }
  .disk { margin-top: 6px; flex-shrink: 0; display: flex; flex-direction: column; gap: 12px; padding: 12px 12px 13px; border-radius: 12px; border: 1px solid var(--line); background: var(--card); text-align: left; transition: border-color 0.12s, box-shadow 0.12s; }
  .disk.active { border-color: var(--ink); }
  .disk:hover { border-color: var(--line-strong); box-shadow: 0 2px 8px -4px rgba(0, 0, 0, 0.15); }
  .dh { display: flex; align-items: center; justify-content: space-between; font-size: 12.5px; }
  .dh b { font-weight: 600; }
  .dh svg { color: var(--ink-4); transition: transform 0.12s, color 0.12s; }
  .disk:hover .dh svg { color: var(--ink); transform: translateX(2px); }
  .drv { display: flex; flex-direction: column; gap: 6px; }
  .dl { display: flex; justify-content: space-between; font-size: 12px; color: var(--ink-2); font-weight: 500; }
  .dl .num { color: var(--ink-3); font-weight: 500; }
  .dbar { height: 6px; border-radius: 999px; background: var(--track); overflow: hidden; display: block; }
  .dbar span { display: block; height: 100%; border-radius: 999px; background: var(--ink); }
  .dbar span.hot { background: var(--danger); }
  .ds { font-size: 11.5px; color: var(--ink-3); }
  .dh { gap: 8px; }
  .dh b { margin-right: auto; }
  .dsum { font-size: 11.5px; color: var(--ink-3); }
  .compact { display: flex; flex-direction: column; gap: 9px; }
  .crow { display: grid; grid-template-columns: 20px 1fr 52px; align-items: center; gap: 8px; }
  .cl { font-size: 12px; font-weight: 600; color: var(--ink-2); }
  .cf { font-size: 11.5px; color: var(--ink-3); text-align: right; white-space: nowrap; }
  .cf.hot { color: var(--danger); font-weight: 600; }
  .more { font-size: 11.5px; color: var(--ink-3); }

  .col { flex: 1; min-width: 0; display: flex; flex-direction: column; }
  .titlebar { height: 60px; flex-shrink: 0; display: flex; align-items: center; gap: 6px; padding-left: 32px; border-bottom: 1px solid var(--line); }
  .searchbox {
    width: min(420px, 100%); height: 38px; display: flex; align-items: center; gap: 8px; padding: 0 8px 0 12px;
    border-radius: 10px; background: var(--card); border: 1px solid var(--line); color: var(--ink-3);
    transition: border-color 0.12s, box-shadow 0.12s; cursor: text;
  }
  .searchbox:hover { border-color: var(--line-strong); }
  .searchbox:focus-within { border-color: var(--ink); box-shadow: 0 0 0 3px rgba(0, 0, 0, 0.06); color: var(--ink-2); }
  .searchbox input { flex: 1; min-width: 0; border: 0; outline: none; background: transparent; user-select: text; color: var(--ink); font-size: 13.5px; font-weight: 500; }
  .searchbox input::placeholder { color: var(--ink-4); font-weight: 400; }
  .clear { width: 22px; height: 22px; border: 0; border-radius: 6px; background: var(--soft); color: var(--ink-2); display: flex; align-items: center; justify-content: center; }
  .hfill { flex: 1; align-self: stretch; }
  .idx { display: flex; align-items: center; gap: 8px; height: 32px; padding: 0 4px 0 12px; font-size: 12px; color: var(--ink-3); }
  .itext { flex: 1; min-width: 0; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .itext b { color: var(--ink-2); font-weight: 600; }
  .idx .sdot { width: 6px; height: 6px; border-radius: 50%; background: var(--ok); flex-shrink: 0; animation: none; }
  .idx.busy .sdot { background: #d97706; animation: pulse 1.2s ease-in-out infinite; }
  .iconbtn.small { width: 26px; height: 26px; border-radius: 6px; }
  .mini .itext { display: none; }
  .mini .idx { flex-direction: column; height: auto; gap: 4px; padding: 4px 0; }
  @keyframes pulse { 50% { opacity: 0.35; } }
  .iconbtn { width: 32px; height: 32px; flex-shrink: 0; border: 1px solid transparent; border-radius: 8px; background: transparent; color: var(--ink-3); display: flex; align-items: center; justify-content: center; transition: background 0.12s, color 0.12s; }
  .iconbtn:hover:not(:disabled) { background: rgba(0, 0, 0, 0.05); color: var(--ink); }
  .iconbtn:disabled { cursor: default; }
  .iconbtn.on { background: var(--ink); color: var(--on-solid); }
  .iconbtn.on:hover { background: var(--solid-hover); color: var(--on-solid); }
  .spin { animation: spin 1s linear infinite; }
  @keyframes spin { to { transform: rotate(360deg); } }
  main { flex: 1; min-height: 0; display: flex; overflow: hidden; }

  .toast {
    position: fixed; left: 50%; bottom: 24px; transform: translateX(-50%); max-width: 70%;
    background: var(--ink); color: var(--on-solid); padding: 10px 16px; border-radius: 12px; font-size: 13px;
    box-shadow: var(--shadow); animation: rise 0.18s ease-out; display: flex; align-items: center; gap: 14px; z-index: 99;
  }
  .toast button { border: 0; background: rgba(128,128,128,.22); color: inherit; font: inherit; font-size: 12.5px; font-weight: 600; height: 26px; padding: 0 10px; border-radius: 7px; }
  .toast button:hover { background: rgba(255,255,255,.24); }
  @keyframes rise { from { opacity: 0; transform: translate(-50%, 6px); } }
</style>
