<script>
  import { api, fmtCount, fmtSize, fmtDate, shortFolder } from "./lib/api.js";
  import FileIcon from "./FileIcon.svelte";
  import { openMenu, fileMenu } from "./lib/ui.svelte.js";
  import DeepClean from "./DeepClean.svelte";

  let { status, onchanged, notify } = $props();

  let groups = $state([]);
  let picked = $state(new Set());
  let open = $state(null);
  let items = $state([]);
  let drive = $state(null);
  let confirming = $state(false);
  let busy = $state(false);
  let loaded = $state(false);
  let tab = $state(localStorage.getItem("ferret.cleanTab") ?? "deep");
  $effect(() => localStorage.setItem("ferret.cleanTab", tab));

  async function load() {
    try {
      groups = await api.cleanup();
      // Big old videos are never picked for you.
      if (!loaded) picked = new Set(groups.filter((g) => g.count > 0 && g.id !== "videos").map((g) => g.id));
      loaded = true;
      const sp = await api.suggestPlaces();
      drive = sp.drives.find((d) => d.is_system) ?? sp.drives[0] ?? null;
    } catch (e) {
      notify(String(e));
    }
  }
  $effect(() => {
    void indexedFiles;
    load();
  });

  function toggle(id) {
    const n = new Set(picked);
    n.has(id) ? n.delete(id) : n.add(id);
    picked = n;
    confirming = false;
  }

  async function expand(id) {
    if (open === id) { open = null; return; }
    open = id;
    items = [];
    try {
      const got = await api.cleanupItems(id, 50);
      if (open === id) items = got; // another group opened meanwhile
    } catch (e) { if (open === id) notify(String(e)); }
  }

  const chosen = $derived(groups.filter((g) => picked.has(g.id) && g.count > 0));
  const chosenBytes = $derived(chosen.reduce((a, g) => a + g.bytes, 0));
  const chosenFiles = $derived(chosen.reduce((a, g) => a + g.count, 0));
  const used = $derived(drive ? drive.total_bytes - drive.free_bytes : 0);
  const pct = (n) => (drive?.total_bytes ? Math.min(100, (n / drive.total_bytes) * 100) : 0);

  async function run() {
    if (!confirming) { confirming = true; return; }
    busy = true;
    try {
      const r = await api.recycle(chosen.map((g) => g.id));
      notify(r.files ? `Moved ${fmtCount(r.files)} files (${fmtSize(r.bytes)}) to the Recycle Bin${r.skipped ? ` · ${fmtCount(r.skipped)} skipped` : ""}` : "Nothing was moved.");
      confirming = false;
      open = null;
      loaded = false;
      await load();
      onchanged?.();
    } catch (e) {
      notify(String(e));
    } finally {
      busy = false;
    }
  }
  // A plain number: effects re-run when a scan changes the index, not on every progress tick.
  const indexedFiles = $derived(`${status?.files}:${status?.last_scan?.finished_at ?? 0}`);
</script>

<section class="clean">
  <div class="top">
    <div>
      <h1>Clean up</h1>
      <p>{tab === "deep" ? "Space hiding outside your own files: caches, old builds, Docker, games and Windows leftovers." : "Pick what can go. Files go to the Recycle Bin, so you can always bring them back."}</p>
    </div>
    <div class="tabs" role="tablist">
      <button role="tab" aria-selected={tab === "deep"} class:on={tab === "deep"} onclick={() => (tab = "deep")}>Deep clean</button>
      <button role="tab" aria-selected={tab === "files"} class:on={tab === "files"} onclick={() => (tab = "files")}>Your files</button>
    </div>
  </div>

  {#if tab === "deep"}
    <DeepClean {notify} />
  {:else}

  {#if drive}
    <div class="disk">
      <div class="dl">
        <b>{drive.label || "Local disk"} ({drive.letter})</b>
        <span class="num">{fmtSize(drive.free_bytes)} free of {fmtSize(drive.total_bytes)}</span>
      </div>
      <div class="bar" role="img" aria-label="Disk use">
        <span class="used" style="width:{pct(used - chosenBytes)}%"></span>
        <span class="sel" style="width:{pct(chosenBytes)}%"></span>
      </div>
      <div class="legend">
        <span><i class="k1"></i>Used</span>
        <span><i class="k2"></i>Selected to free · <b class="num">{fmtSize(chosenBytes) || "0 B"}</b></span>
      </div>
    </div>
  {/if}

  <div class="groups">
    {#each groups.filter((g) => g.count > 0) as g (g.id)}
      <div class="g">
        <div class="gh">
          <input type="checkbox" checked={picked.has(g.id)} disabled={g.count === 0} onchange={() => toggle(g.id)} aria-label="Include {g.title}" />
          <div class="gt">
            <b>{g.title}</b>
            <small>{g.sub}</small>
          </div>
          <div class="gn num">
            <b>{g.count ? fmtSize(g.bytes) : "—"}</b>
            <small>{g.count ? `${fmtCount(g.count)} files` : "All clear"}</small>
          </div>
        </div>
        {#if g.count > 0}
          <div class="peek">
            {#each g.peek as p (p.id)}
              <span class="pk" title={p.path}><FileIcon path={p.path} ext={p.ext} size={18} px={32} /><span class="ellipsis">{p.name}</span></span>
            {/each}
            <button class="link" onclick={() => expand(g.id)}>{open === g.id ? "Hide" : "Review"}</button>
          </div>
        {/if}
        {#if open === g.id}
          <div class="files">
            {#each items as it (it.id)}
              <div class="fr" title={it.path} role="listitem" oncontextmenu={(e) => openMenu(e, fileMenu([it.path], { changed: onchanged }))}>
                <FileIcon path={it.path} ext={it.ext} size={20} px={32} />
                <span class="n ellipsis">{it.name}</span>
                <span class="w ellipsis">{shortFolder(it.folder)}</span>
                <span class="s num">{fmtSize(it.size)}</span>
                <span class="d num">{fmtDate(it.modified)}</span>
                <button class="rv" title="Show in folder" aria-label="Show in folder" onclick={() => api.reveal(it.path)}>
                  <svg width="13" height="13" viewBox="0 0 16 16" aria-hidden="true"><path d="M1.5 4.5v8.5h13V6h-6.5L6.5 3.5h-5z" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linejoin="round" /></svg>
                </button>
              </div>
            {:else}
              <div class="fr faint">Loading…</div>
            {/each}
            {#if g.count > items.length && items.length}<div class="fr faint num">and {fmtCount(g.count - items.length)} more</div>{/if}
          </div>
        {/if}
      </div>
    {/each}
  </div>
  {#if groups.some((g) => g.count === 0)}
    <div class="clear">
      <svg width="14" height="14" viewBox="0 0 16 16" aria-hidden="true"><path d="M3 8.5 6.5 12 13 4.5" fill="none" stroke="var(--ok)" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" /></svg>
      <span><b>All clear</b> · {groups.filter((g) => g.count === 0).map((g) => g.title).join(", ")}</span>
    </div>
  {/if}
  {#if loaded && groups.every((g) => g.count === 0)}
    <p class="none">Nothing to clean right now. Ferret checks again every time your index updates.</p>
  {/if}
  {/if}
</section>

{#if tab === "files"}
<footer class="foot">
  <span class="note">
    {#if status?.scanning}Wait for the index update to finish.
    {:else if confirming}Move {fmtCount(chosenFiles)} files to the Recycle Bin? Duplicates are checked byte by byte first.
    {:else}Duplicates keep their newest copy. Nothing is deleted for good.{/if}
  </span>
  {#if confirming}<button class="btn" onclick={() => (confirming = false)}>Cancel</button>{/if}
  <button class="btn primary" disabled={!chosenBytes || busy || status?.scanning} onclick={run}>
    {busy ? "Cleaning…" : confirming ? "Yes, move to Recycle Bin" : `Clean up ${fmtSize(chosenBytes) || ""}`}
  </button>
</footer>
{/if}

<style>
  .clean { flex: 1; min-width: 0; overflow-y: auto; padding: 28px 32px 96px; }
  .top { display: flex; align-items: flex-end; gap: 16px; }
  .top > div:first-child { flex: 1; }
  .tabs { display: flex; padding: 3px; border-radius: 10px; background: var(--soft); }
  .tabs button { height: 30px; padding: 0 14px; border: 0; border-radius: 8px; background: transparent; font: inherit; font-size: 13px; font-weight: 500; color: var(--ink-3); }
  .tabs button.on { background: var(--card); color: var(--ink); box-shadow: 0 1px 2px rgba(0,0,0,.08); }
  h1 { margin: 0; font-size: 26px; font-weight: 600; letter-spacing: -0.03em; }
  .top p { margin: 6px 0 0; font-size: 13.5px; color: var(--ink-3); }

  .disk { margin-top: 22px; padding: 18px 20px; border: 1px solid var(--line); border-radius: 14px; }
  .dl { display: flex; justify-content: space-between; align-items: baseline; font-size: 13px; }
  .dl b { font-weight: 600; }
  .dl span { color: var(--ink-3); }
  .bar { margin-top: 12px; height: 10px; border-radius: 999px; background: var(--soft); display: flex; overflow: hidden; }
  .used { background: var(--ink); transition: width 0.3s ease; }
  .sel { background: repeating-linear-gradient(135deg, #8f8f8f 0 4px, #c4c4c4 4px 8px); transition: width 0.3s ease; }
  .legend { margin-top: 10px; display: flex; gap: 18px; font-size: 12px; color: var(--ink-3); }
  .legend span { display: flex; align-items: center; gap: 6px; }
  .legend b { color: var(--ink); }
  .legend i { width: 10px; height: 10px; border-radius: 3px; display: inline-block; }
  .k1 { background: var(--ink); }
  .k2 { background: repeating-linear-gradient(135deg, #8f8f8f 0 3px, #c4c4c4 3px 6px); }

  .groups { margin-top: 18px; display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 12px; align-items: start; }
  .g { border: 1px solid var(--line); border-radius: 14px; padding: 16px; background: var(--card); }
  .clear { margin-top: 14px; display: flex; align-items: center; gap: 8px; padding: 12px 16px; border-radius: 12px; background: var(--soft2); font-size: 13px; color: var(--ink-3); }
  .clear b { color: var(--ink); font-weight: 600; }
  .none { margin: 14px 0 0; font-size: 13px; color: var(--ink-3); }
  .gh { display: flex; gap: 12px; align-items: flex-start; }
  .gt { flex: 1; min-width: 0; display: flex; flex-direction: column; }
  .gt b, .gn b { font-size: 14px; font-weight: 600; }
  .gt small, .gn small { margin-top: 2px; font-size: 12px; color: var(--ink-3); }
  .gn { display: flex; flex-direction: column; align-items: flex-end; white-space: nowrap; }
  .peek { margin: 12px 0 0 34px; display: flex; align-items: center; gap: 8px; min-width: 0; }
  .pk { display: flex; align-items: center; gap: 6px; min-width: 0; max-width: 34%; font-size: 12px; color: var(--ink-2); padding: 3px 8px 3px 4px; border-radius: 7px; background: var(--soft); }
  .link { margin-left: auto; flex-shrink: 0; border: 0; background: none; padding: 4px; font-size: 12.5px; font-weight: 500; color: var(--ink-2); }
  .link:hover { color: var(--ink); text-decoration: underline; text-underline-offset: 3px; }
  .files { margin-top: 12px; border-top: 1px solid var(--line-2); padding-top: 6px; max-height: 260px; overflow-y: auto; }
  .fr { height: 34px; display: flex; align-items: center; gap: 10px; font-size: 12.5px; padding: 0 4px; }
  .fr .n { flex: 1; min-width: 0; font-weight: 500; }
  .fr .w { width: 130px; color: var(--ink-3); }
  .fr .s, .fr .d { width: 64px; text-align: right; color: var(--ink-3); }
  .rv { width: 26px; height: 26px; border: 0; border-radius: 6px; background: transparent; color: var(--ink-3); display: flex; align-items: center; justify-content: center; }
  .rv:hover { background: var(--track); color: var(--ink); }

  .foot { position: absolute; left: var(--side-w, 240px); right: 0; bottom: 0; height: 68px; display: flex; align-items: center; gap: 10px; padding: 0 32px; background: var(--bar); backdrop-filter: blur(12px); border-top: 1px solid var(--line); }
  .note { flex: 1; font-size: 13px; color: var(--ink-3); }
</style>
