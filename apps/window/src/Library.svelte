<script>
  import { untrack } from "svelte";
  import { api, fmtCount, fmtSize, fmtDate, shortFolder } from "./lib/api.js";
  import Thumb from "./Thumb.svelte";
  import FileIcon from "./FileIcon.svelte";
  import Select from "./Select.svelte";
  import { openMenu, fileMenu, toast, undoable } from "./lib/ui.svelte.js";

  // source: a kind ("image", "video"…), "recent" or "important".
  let { source, title, status, notify, onstar } = $props();

  const DATES = [[0, "Any"], [7, "Past week"], [30, "Past month"], [365, "Past year"]];
  const SIZES = [[0, "Any"], [10 << 20, "Over 10 MB"], [100 << 20, "Over 100 MB"], [1 << 30, "Over 1 GB"]];
  const SORTS = [["date", "Date modified"], ["name", "Name"], ["size", "Size"]];

  let d = $state(0), z = $state(0), s = $state("date");
  let group = $state("all");
  let grid = $state(source !== "document" && source !== "archive" && source !== "installer");
  let page = $state({ items: [], total: 0, bytes: 0 });
  let stars = $state(new Set());
  let loading = $state(true);
  let tick = $state(0); // bumped after a move or delete from the right-click menu
  let sel = $state(new Set()); // picked file ids
  let anchor = null; // id of the last plainly picked file
  let seq = 0; // newest load wins; a slow older one is dropped
  const picked = $derived(page.items.filter((x) => sel.has(x.id)));
  $effect(() => { void source; sel = new Set(); });
  function pick(e, i, it) {
    e.stopPropagation();
    const s = new Set(sel);
    const a = anchor == null ? -1 : page.items.findIndex((x) => x.id === anchor);
    if (e.shiftKey && a >= 0) {
      for (let j = Math.min(a, i); j <= Math.max(a, i); j++) s.add(page.items[j].id);
    } else {
      s.has(it.id) ? s.delete(it.id) : s.add(it.id);
      anchor = it.id;
    }
    sel = s;
  }
  // Explorer habits: Ctrl/Shift-click picks; once something is picked, a plain click picks too.
  function activate(e, i, it) {
    if (e.ctrlKey || e.shiftKey || sel.size) pick(e, i, it);
    else open(it);
  }
  const done = () => { sel = new Set(); tick++; };
  async function bulk(what) {
    const paths = picked.map((x) => x.path);
    try {
      if (what === "delete") {
        const n = await api.recyclePaths(paths);
        toast(n ? `${n} moved to the Recycle Bin. Restore from there if you need them.` : "Already gone from the disk, so it's off the list now.");
      } else {
        const d = await api.pickFolder();
        if (!d) return;
        const r = await api.transfer(paths, d, what === "copy");
        undoable(`${what === "copy" ? "Copied" : "Moved"} ${r.done} to ${d.split("\\").pop()}${r.error ? ` · ${r.error}` : ""}`, r.batch, () => tick++);
      }
      done();
    } catch (err) {
      notify(String(err));
    }
  }
  function onKey(e) {
    if (e.target.closest?.("input, textarea, select")) return;
    if (e.key === "Escape" && sel.size) sel = new Set();
    else if (e.key === "Delete" && sel.size) bulk("delete");
    else if (e.ctrlKey && e.key.toLowerCase() === "a" && page.items.length) { e.preventDefault(); sel = new Set(page.items.map((x) => x.id)); }
  }

  const filterable = $derived(source !== "recent" && source !== "important");

  $effect(() => {
    void indexedFiles;
    void tick;
    const opts = { sinceDays: d, minBytes: z, sort: s, group: group === "all" ? null : group, limit: 300 };
    loading = true;
    const my = ++seq;
    untrack(() => { if (sel.size) sel = new Set(); }); // a new list: nothing hidden stays picked
    let p;
    if (source === "important") p = api.important();
    else if (source === "recent") p = api.search("", 200).then((r) => ({ items: r.results, total: r.results.length, bytes: r.results.reduce((a, x) => a + x.size, 0) }));
    else p = api.browse(source, opts);
    p.then(
      (r) => { if (my === seq) { page = r; loading = false; } },
      (e) => { if (my === seq) { notify(String(e)); loading = false; } },
    );
  });

  $effect(() => {
    api.starredIds().then((ids) => (stars = new Set(ids)), () => {});
  });

  async function star(e, it, quiet = false) {
    e?.stopPropagation?.();
    try {
      const on = await api.toggleStar(it.id);
      const n = new Set(stars);
      on ? n.add(it.id) : n.delete(it.id);
      stars = n;
      if (source === "important" && !on) page = { ...page, items: page.items.filter((x) => x.id !== it.id), total: page.total - 1 };
      if (!quiet) onstar?.();
    } catch (err) {
      notify(String(err));
    }
  }

  async function open(it) {
    try { await api.open(it.path); } catch (e) { notify(String(e)); }
  }
  async function reveal(e, it) {
    e.stopPropagation();
    try { await api.reveal(it.path); } catch (err) { notify(String(err)); }
  }

  const menu = (e, it) =>
    openMenu(e, fileMenu(sel.has(it.id) ? picked.map((x) => x.path) : [it.path], {
      changed: done,
      extra: sel.has(it.id) && sel.size > 1
        ? [{ label: `Mark ${sel.size} as Important`, run: async () => { for (const x of picked) if (!stars.has(x.id)) await star(null, x, true); onstar?.(); } }]
        : [{ label: stars.has(it.id) ? "Remove from Important" : "Mark as Important", run: () => star(e, it) }],
    }));

  const dims = (it) => (it.width && it.height ? `${it.width} × ${it.height}` : "");
  // A plain number: effects re-run when a scan changes the index, not on every progress tick.
  const indexedFiles = $derived(`${status?.files}:${status?.last_scan?.finished_at ?? 0}`);
</script>

<svelte:window onkeydown={onKey} />
<section class="lib" class:picking={sel.size > 0}>
  <div class="top">
    <div>
      <h1>{title}</h1>
      <p class="num">{loading ? "Loading…" : `${fmtCount(page.total)} files · ${fmtSize(page.bytes) || "0 B"}`}</p>
    </div>
    <div class="tools">
      {#if filterable}
        <Select label="Date" options={DATES} bind:value={d} />
        <Select label="Size" options={SIZES} bind:value={z} />
        <Select label="Sort" options={SORTS} bind:value={s} />
      {/if}
      <div class="seg" role="group" aria-label="View">
        <button class:on={grid} aria-pressed={grid} aria-label="Grid" onclick={() => (grid = true)}><svg width="14" height="14" viewBox="0 0 16 16" aria-hidden="true"><path d="M2 2h5v5H2zM9 2h5v5H9zM2 9h5v5H2zM9 9h5v5H9z" fill="none" stroke="currentColor" stroke-width="1.4" /></svg></button>
        <button class:on={!grid} aria-pressed={!grid} aria-label="List" onclick={() => (grid = false)}><svg width="14" height="14" viewBox="0 0 16 16" aria-hidden="true"><path d="M2 4h12M2 8h12M2 12h12" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" /></svg></button>
      </div>
    </div>
  </div>

  {#if source === "image"}
    <div class="chips">
      {#each [["all", "All"], ["photos", "Photos"], ["screenshots", "Screenshots"]] as [g, l]}
        <button class="chipbtn" class:on={group === g} onclick={() => (group = g)}>{l}</button>
      {/each}
    </div>
  {/if}

  {#if !loading && page.items.length === 0}
    <div class="empty">
      {#if source === "important"}
        <b>Nothing starred yet</b><span>Star a file anywhere in your library and it stays here.</span>
      {:else}
        <b>No files here</b><span>{filterable && (d || z) ? "Try a wider date or size." : "Add a place in Settings to fill this up."}</span>
      {/if}
    </div>
  {:else if grid}
    <div class="grid">
      {#each page.items as it, i (it.id)}
        <div class="card-f" class:sel={sel.has(it.id)} role="button" tabindex="0" oncontextmenu={(e) => menu(e, it)} onclick={(e) => activate(e, i, it)} onkeydown={(e) => e.key === "Enter" && e.target === e.currentTarget && open(it)} title={it.path}>
          <span class="pv">
            <span class="tchk"><button class="chk" class:on={sel.has(it.id)} role="checkbox" aria-checked={sel.has(it.id)} aria-label="Select {it.name}" onkeydown={(e) => e.stopPropagation()} onclick={(e) => pick(e, i, it)}><svg width="12" height="12" viewBox="0 0 16 16" aria-hidden="true"><path d="M3.5 8.5 6.5 11.5 12.5 4.5" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" /></svg></button></span>
            <Thumb path={it.path} ext={it.ext} px={300} icon={48} />
            {#if dims(it)}<span class="dim num">{dims(it)}</span>{/if}
            <button class="star" class:on={stars.has(it.id)} aria-label={stars.has(it.id) ? "Remove from Important" : "Mark as Important"} onclick={(e) => star(e, it)}>
              <svg width="14" height="14" viewBox="0 0 16 16" aria-hidden="true"><path d="M8 1.8l1.9 3.9 4.3.6-3.1 3 .7 4.3L8 11.6l-3.8 2 .7-4.3-3.1-3 4.3-.6z" stroke="currentColor" stroke-width="1.3" stroke-linejoin="round" /></svg>
            </button>
          </span>
          <b class="ellipsis">{it.name}</b>
          <small class="num">{fmtDate(it.modified)} · {fmtSize(it.size)}</small>
        </div>
      {/each}
    </div>
  {:else}
    <div class="list">
      {#each page.items as it, i (it.id)}
        <div class="row" class:sel={sel.has(it.id)} role="button" tabindex="0" oncontextmenu={(e) => menu(e, it)} onclick={(e) => activate(e, i, it)} onkeydown={(e) => e.key === "Enter" && e.target === e.currentTarget && open(it)} title={it.path}>
          <button class="chk" class:on={sel.has(it.id)} role="checkbox" aria-checked={sel.has(it.id)} aria-label="Select {it.name}" onkeydown={(e) => e.stopPropagation()} onclick={(e) => pick(e, i, it)}><svg width="12" height="12" viewBox="0 0 16 16" aria-hidden="true"><path d="M3.5 8.5 6.5 11.5 12.5 4.5" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" /></svg></button>
          <FileIcon path={it.path} ext={it.ext} size={24} px={48} />
          <span class="name ellipsis">{it.name}</span>
          <span class="where ellipsis">{shortFolder(it.folder)}</span>
          <span class="size num">{fmtSize(it.size)}</span>
          <span class="when num">{fmtDate(it.modified)}</span>
          <button class="star in" class:on={stars.has(it.id)} aria-label={stars.has(it.id) ? "Remove from Important" : "Mark as Important"} onclick={(e) => star(e, it)}>
            <svg width="14" height="14" viewBox="0 0 16 16" aria-hidden="true"><path d="M8 1.8l1.9 3.9 4.3.6-3.1 3 .7 4.3L8 11.6l-3.8 2 .7-4.3-3.1-3 4.3-.6z" stroke="currentColor" stroke-width="1.3" stroke-linejoin="round" /></svg>
          </button>
          <button class="reveal" aria-label="Show in folder" title="Show in folder" onclick={(e) => reveal(e, it)}>
            <svg width="14" height="14" viewBox="0 0 16 16" aria-hidden="true"><path d="M1.5 4.5v8.5h13V6h-6.5L6.5 3.5h-5z" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linejoin="round" /></svg>
          </button>
        </div>
      {/each}
    </div>
  {/if}
  {#if page.total > page.items.length}
    <p class="more num">Showing {fmtCount(page.items.length)} of {fmtCount(page.total)}. Search to narrow it down.</p>
  {/if}
  {#if sel.size}
    <div class="selbar stick" role="toolbar" aria-label="Selected files">
      <b class="num">{fmtCount(sel.size)} selected</b>
      {#if picked.length === 1}<button onclick={() => open(picked[0])}>Open</button>{/if}
      <button onclick={() => bulk("move")}>Move to…</button>
      <button onclick={() => bulk("copy")}>Copy to…</button>
      <button onclick={() => navigator.clipboard.writeText(picked.map((x) => x.path).join("\n")).then(() => toast("Paths copied"))}>Copy paths</button>
      <button class="danger" onclick={() => bulk("delete")}>Delete</button>
      <button onclick={(e) => picked[0] && menu(e, picked[0])}>More…</button>
      <button onclick={() => (sel = new Set(page.items.map((x) => x.id)))}>Select all</button>
      <button class="x" aria-label="Clear selection" title="Clear selection (Esc)" onclick={() => (sel = new Set())}>✕</button>
    </div>
  {/if}
</section>

<style>
  .tchk { position: absolute; top: 8px; left: 8px; z-index: 2; display: flex; }
  .card-f.sel .pv { box-shadow: 0 0 0 2px var(--solid); }
  .row.sel { background: var(--sel); }
  .lib { flex: 1; min-width: 0; overflow-y: auto; padding: 28px 32px 32px; }
  .top { display: flex; align-items: flex-end; justify-content: space-between; gap: 16px; }
  h1 { margin: 0; font-size: 26px; font-weight: 600; letter-spacing: -0.03em; }
  .top p { margin: 6px 0 0; font-size: 13.5px; color: var(--ink-3); }
  .tools { display: flex; align-items: center; gap: 8px; }
  .pill { height: 32px; padding: 0 12px; border-radius: 999px; border: 1px solid var(--line); background: var(--card); font-size: 12.5px; font-weight: 500; color: var(--ink-2); }
  .pill:hover { border-color: var(--line-strong); color: var(--ink); }
  .pill.on { background: var(--ink); border-color: var(--ink); color: var(--on-solid); }
  .seg { display: flex; padding: 2px; border-radius: 9px; border: 1px solid var(--line); background: var(--soft); margin-left: 4px; }
  .seg button { width: 30px; height: 28px; border: 0; border-radius: 7px; background: transparent; color: var(--ink-3); display: flex; align-items: center; justify-content: center; }
  .seg button.on { background: var(--card); color: var(--ink); box-shadow: 0 1px 2px rgba(0, 0, 0, 0.08); }

  .chips { margin-top: 18px; display: flex; gap: 6px; }
  .chipbtn { height: 30px; padding: 0 12px; border-radius: 8px; border: 0; background: transparent; font-size: 13px; font-weight: 500; color: var(--ink-3); }
  .chipbtn:hover { background: var(--hover); color: var(--ink); }
  .chipbtn.on { background: var(--track); color: var(--ink); font-weight: 600; }

  .grid { margin-top: 20px; display: grid; grid-template-columns: repeat(auto-fill, minmax(180px, 1fr)); gap: 18px 16px; }
  .card-f { display: flex; flex-direction: column; min-width: 0; cursor: pointer; outline: none; }
  .pv { position: relative; aspect-ratio: 4 / 3; border-radius: 10px; overflow: hidden; border: 1px solid var(--line); transition: box-shadow 0.12s; }
  .card-f:hover .pv, .card-f:focus-visible .pv { box-shadow: 0 8px 20px -10px rgba(0, 0, 0, 0.35); }
  .card-f:focus-visible .pv { outline: 2px solid var(--ink); outline-offset: 2px; }
  .dim { position: absolute; left: 8px; bottom: 8px; font-size: 10.5px; font-weight: 500; color: #fff; background: rgba(0, 0, 0, 0.55); border-radius: 5px; padding: 1px 6px; }
  .card-f b { margin-top: 8px; font-size: 13px; font-weight: 500; }
  .card-f small { margin-top: 1px; font-size: 12px; color: var(--ink-3); }

  .star { position: absolute; top: 8px; right: 8px; width: 28px; height: 28px; border: 0; border-radius: 8px; background: rgba(255, 255, 255, 0.92); color: var(--ink-2); display: flex; align-items: center; justify-content: center; opacity: 0; transition: opacity 0.12s; box-shadow: 0 1px 3px rgba(0, 0, 0, 0.15); }
  .star svg { fill: none; }
  .card-f:hover .star, .star.on, .star:focus-visible { opacity: 1; }
  .star.on { color: var(--ink); }
  .star.on svg { fill: currentColor; }

  .list { margin-top: 20px; display: flex; flex-direction: column; border-top: 1px solid var(--line-2); }
  .row { height: 48px; display: flex; align-items: center; gap: 14px; padding: 0 10px; border-bottom: 1px solid var(--line-2); cursor: pointer; outline: none; }
  .row:hover, .row:focus-visible { background: var(--hover); }
  .name { flex: 1; min-width: 0; font-size: 13.5px; font-weight: 500; }
  .where { width: 200px; font-size: 12.5px; color: var(--ink-3); }
  .size { width: 76px; text-align: right; font-size: 12.5px; color: var(--ink-3); }
  .when { width: 80px; text-align: right; font-size: 12.5px; color: var(--ink-3); }
  .star.in { position: static; background: transparent; box-shadow: none; opacity: 0; }
  .row:hover .star.in, .star.in.on { opacity: 1; }
  .reveal { width: 28px; height: 28px; border: 0; border-radius: 7px; background: transparent; color: var(--ink-3); display: flex; align-items: center; justify-content: center; opacity: 0; }
  .row:hover .reveal { opacity: 1; }
  .reveal:hover { background: var(--track); color: var(--ink); }

  .empty { margin-top: 40px; padding: 48px 24px; border: 1px dashed var(--line-strong); border-radius: 14px; display: flex; flex-direction: column; align-items: center; gap: 6px; text-align: center; }
  .empty b { font-size: 15px; font-weight: 600; }
  .empty span { font-size: 13px; color: var(--ink-3); }
  .more { margin: 20px 0 0; text-align: center; font-size: 12.5px; color: var(--ink-3); }
</style>
