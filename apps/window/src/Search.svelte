<script>
  import { api, fmtCount, fmtDate, fmtLong, fmtSize, shortFolder, crumbs, isPhoto, dropChip } from "./lib/api.js";
  import FileIcon from "./FileIcon.svelte";
  import { openMenu, fileMenu, browseTo, recentSearches, rememberSearch } from "./lib/ui.svelte.js";

  let recent = $state(recentSearches());
  let rememberTimer;
  $effect(() => {
    const q = query;
    clearTimeout(rememberTimer);
    // Remember a search once someone stops typing on it and it found something.
    rememberTimer = setTimeout(() => { if (resp?.total) { rememberSearch(q); recent = recentSearches(); } }, 1500);
  });

  let { query = $bindable(""), status, notify } = $props();

  let resp = $state(null);
  let sel = $state(0);
  let details = $state(null);
  let listEl = $state();
  let seq = 0;

  // Search on every keystroke: the index answers in about a millisecond.
  $effect(() => {
    const q = query;
    const indexed = indexedFiles; // search again after a scan changes the index
    void bump; // ...or after a delete, move or rename from the menu
    const my = ++seq;
    api.search(q, 300).then(
      (r) => {
        if (my !== seq) return;
        resp = r;
        sel = 0;
        listEl?.scrollTo({ top: 0 });
      },
      (e) => notify(String(e)),
    );
    void indexed;
  });

  const current = $derived(resp?.results[sel] ?? null);

  $effect(() => {
    const c = current;
    details = null;
    if (!c) return;
    const id = c.id;
    api.details(id).then(
      (d) => { if (current?.id === id) details = d; },
      () => {}, // the file vanished: the row still shows what search knew
    );
  });

  async function open(r = current) {
    if (!r) return;
    rememberSearch(query);
    try {
      await api.open(r.path);
    } catch (e) {
      notify(String(e));
    }
  }
  async function reveal(r = current) {
    if (!r) return;
    try {
      await api.reveal(r.path);
    } catch (e) {
      notify(String(e));
    }
  }
  async function copyPath() {
    if (!current) return;
    await navigator.clipboard.writeText(current.path);
    notify("Path copied");
  }

  function onKey(e) {
    if (!resp?.results.length) return;
    // Enter on a focused button (a chip, "Show in Ferret") presses that button.
    if (e.key === "Enter" && e.target.closest?.("button, a, select") && !e.target.closest?.(".row")) return;
    const n = resp.results.length;
    if (e.key === "ArrowDown") sel = Math.min(n - 1, sel + 1);
    else if (e.key === "ArrowUp") sel = Math.max(0, sel - 1);
    else if (e.key === "PageDown") sel = Math.min(n - 1, sel + 10);
    else if (e.key === "PageUp") sel = Math.max(0, sel - 10);
    else if (e.key === "Enter" && e.ctrlKey) reveal();
    else if (e.key === "Enter") open();
    else if (e.key === "Escape" && query) query = "";
    else return;
    e.preventDefault();
    listEl?.querySelector(`[data-i="${sel}"]`)?.scrollIntoView({ block: "nearest" });
  }

  const why = (r) =>
    ({
      exact: "Name matches exactly",
      start: "Name starts with your words",
      contains: "Name contains your words",
      close: "Close to what you typed",
    })[r.matched] ?? "";

  const cap = (t) => (t ? t[0].toUpperCase() + t.slice(1) : "");

  const heading = $derived.by(() => {
    if (!resp) return "";
    if (!query.trim()) return "Recently changed";
    if (resp.total === 0) return "No files found";
    if (resp.close) return `No exact match · ${fmtCount(resp.total)} close ${resp.total === 1 ? "one" : "ones"}`;
    return `${fmtCount(resp.total)} ${resp.total === 1 ? "file" : "files"}`;
  });
  const indexedFiles = $derived(`${status?.files}:${status?.last_scan?.finished_at ?? 0}`);
  let bump = $state(0);
</script>

<svelte:window onkeydown={onKey} />

<div class="search">
  {#if resp?.chips.length}
    <div class="chips">
      <span class="faint">Understood as</span>
      {#each resp.chips as c (c.k + c.v)}
        <span class="chip">
          {c.k}: <b>{c.v}</b>
          <button aria-label="Remove filter {c.k} {c.v}" onclick={() => (query = dropChip(query, c))}>
            <svg width="10" height="10" viewBox="0 0 10 10" aria-hidden="true"><path d="M2 2l6 6M8 2 2 8" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" /></svg>
          </button>
        </span>
      {/each}
      {#if resp.words}<span class="plain">Name has “{resp.words}”</span>{/if}
    </div>
  {/if}

  <div class="split">
    <section class="results">
      {#if !query.trim() && recent.length}
        <div class="recent">
          <span class="faint">Recent searches</span>
          {#each recent as q (q)}<button class="chip" onclick={() => (query = q)}>{q}</button>{/each}
          <button class="clr" onclick={() => { localStorage.removeItem("ferret.recentSearches"); recent = []; }}>Clear</button>
        </div>
      {/if}
      <div class="head">
        <h1>{heading}</h1>
        {#if resp && resp.indexed > 0}
          <span class="faint num">in {resp.took_ms < 1 ? resp.took_ms.toFixed(2) : resp.took_ms.toFixed(1)} ms{#if query.trim() && resp.total > resp.results.length} · best {resp.results.length} shown{/if}</span>
        {/if}
      </div>

      <div class="card table">
        {#if resp && resp.indexed === 0}
          <div class="empty">
            <b>Nothing indexed yet</b>
            <span class="muted">Add a folder in Places and Ferret learns its file names in seconds.</span>
          </div>
        {:else if resp && resp.results.length === 0}
          <div class="empty">
            <b>Nothing matches “{query}”</b>
            <span class="muted">Try fewer words, or part of a word: “inv” finds “Invoice_4471.pdf”. Ferret searches names for now; text inside files comes next.</span>
          </div>
        {:else if resp}
          <div class="thead"><span class="grow">Name</span><span class="where">Where</span><span class="size">Size</span><span class="date">Changed</span></div>
          <div class="rows" bind:this={listEl}>
            {#each resp.results as r, i (r.id)}
              <button class="row" class:selected={i === sel} data-i={i} onclick={() => (sel = i)} ondblclick={() => open(r)} oncontextmenu={(e) => { sel = i; openMenu(e, fileMenu([r.path], { changed: () => bump++ })); }} title={r.path}>
                <FileIcon path={r.path} ext={r.ext} size={24} px={48} />
                <span class="grow name ellipsis">{r.name}</span>
                <span class="where ellipsis">{shortFolder(r.folder)}</span>
                <span class="size num">{fmtSize(r.size)}</span>
                <span class="date num">{fmtDate(r.modified)}</span>
              </button>
            {/each}
          </div>
        {/if}
      </div>

      <div class="keys">
        <span><span class="kc">↑ ↓</span> move</span>
        <span><span class="kc">Enter</span> open</span>
        <span><span class="kc">Ctrl Enter</span> show in folder</span>
      </div>
    </section>

    <aside class="card details" aria-label="Details">
      {#if current}
        {#key current.id}
          <div class="preview" class:photo={isPhoto(current.ext)}>
            <FileIcon path={current.path} ext={current.ext} px={isPhoto(current.ext) ? 512 : 256} fill />
          </div>
          <div class="title">
            <b>{current.name}</b>
            <span class="faint">{cap(current.kind)} · {fmtSize(current.size)}</span>
          </div>
          {#if details && !details.exists}
            <div class="warn">This file isn't there any more. It moved or was deleted after the last scan.</div>
          {/if}
          <div class="actions">
            <button class="btn primary" onclick={() => open()}>{details?.cloud_only ? "Download and open" : "Open"}</button>
            <button class="btn" onclick={() => browseTo(current.folder)}>Show in Ferret</button>
            <button class="btn" onclick={() => reveal()}>Explorer</button>
          </div>
          <dl>
            <div><dt>Where</dt><dd class="crumbs">{#each crumbs(current.folder) as part, j}{#if j > 0}<span class="sep">›</span>{/if}<span>{part}</span>{/each}</dd></div>
            <div><dt>Changed</dt><dd class="num">{fmtLong(current.modified)}</dd></div>
            {#if details?.created}<div><dt>Created</dt><dd class="num">{fmtLong(details.created)}</dd></div>{/if}
            {#if why(current)}<div><dt>Found by</dt><dd>{why(current)}</dd></div>{/if}
            {#if details?.cloud_only}<div><dt>Storage</dt><dd>Only in the cloud</dd></div>{/if}
            {#if details?.screenshot}<div><dt>Looks like</dt><dd>A screenshot</dd></div>{/if}
          </dl>
          <button class="copy" onclick={copyPath}>
            <svg width="13" height="13" viewBox="0 0 16 16" aria-hidden="true"><path d="M5.5 5.5h8v8h-8zM10.5 5.5v-3h-8v8h3" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linejoin="round" /></svg>
            Copy path
          </button>
        {/key}
      {:else}
        <div class="nothing faint">Select a file to see where it lives.</div>
      {/if}
    </aside>
  </div>
</div>

<style>
  .search { flex: 1; min-width: 0; display: flex; flex-direction: column; padding: 0 24px 20px 32px; }
  .chips { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; min-height: 36px; font-size: 13px; }
  .chips .faint { margin-right: 4px; }
  .plain { display: inline-flex; align-items: center; height: 28px; padding: 0 12px; border-radius: 999px; border: 1px solid var(--line); background: var(--card); color: var(--ink-2); }
  .split { flex: 1; min-height: 0; margin-top: 10px; display: flex; gap: 16px; }
  .results { flex: 1; min-width: 0; display: flex; flex-direction: column; }
  .head { display: flex; align-items: baseline; gap: 10px; height: 34px; }
  h1 { margin: 0; font-size: 22px; letter-spacing: -0.02em; }
  .head .faint { font-size: 13px; }

  .table { flex: 1; min-height: 0; margin-top: 8px; padding: 0 6px 6px; display: flex; flex-direction: column; }
  .thead { height: 38px; flex-shrink: 0; display: flex; align-items: center; gap: 12px; padding: 0 12px 0 48px; font-size: 12px; font-weight: 500; color: var(--ink-3); border-bottom: 1px solid var(--line-2); margin-bottom: 4px; }
  .rows { flex: 1; min-height: 0; overflow-y: auto; display: flex; flex-direction: column; gap: 1px; }
  .row { height: 44px; flex-shrink: 0; display: flex; align-items: center; gap: 12px; padding: 0 12px; border: 0; border-radius: 10px; background: transparent; text-align: left; cursor: default; font-size: 14px; }
  .row:hover { background: var(--hover); }
  .row.selected { background: var(--sel); box-shadow: inset 0 0 0 1px var(--sel-line); }
  .row.selected .name { font-weight: 600; }
  .grow { flex: 1; min-width: 0; }
  .name { font-weight: 500; }
  .where { width: 190px; flex-shrink: 0; font-size: 13px; color: var(--ink-2); }
  .size { width: 70px; flex-shrink: 0; text-align: right; font-size: 13px; color: var(--ink-3); }
  .date { width: 76px; flex-shrink: 0; text-align: right; font-size: 13px; color: var(--ink-3); }
  .empty { flex: 1; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 8px; text-align: center; padding: 0 14%; line-height: 1.5; }
  .empty b { font-size: 15px; font-weight: 600; }

  .keys { height: 36px; flex-shrink: 0; display: flex; align-items: flex-end; gap: 16px; font-size: 12px; color: var(--ink-3); }
  .keys > span { display: flex; align-items: center; gap: 6px; }

  .details { width: 300px; flex-shrink: 0; padding: 16px; display: flex; flex-direction: column; gap: 14px; overflow-y: auto; user-select: text; }
  .preview { height: 196px; flex-shrink: 0; border-radius: 12px; background: var(--side); display: flex; align-items: center; justify-content: center; padding: 14px; }
  .preview.photo { padding: 8px; }
  .title { display: flex; flex-direction: column; gap: 4px; }
  .title b { font-size: 16px; font-weight: 600; letter-spacing: -0.01em; line-height: 1.3; word-break: break-word; }
  .title span { font-size: 13px; }
  .warn { font-size: 12px; color: var(--warn); background: #fdf6ec; border-radius: 10px; padding: 8px 10px; line-height: 1.4; }
  .actions { display: flex; gap: 8px; }
  .actions .btn { flex: 1; padding: 0 10px; }
  dl { margin: 0; font-size: 13px; }
  dl > div { display: grid; grid-template-columns: 72px minmax(0, 1fr); gap: 10px; padding: 9px 0; border-top: 1px solid var(--line-2); }
  dt { color: var(--ink-3); }
  dd { margin: 0; font-weight: 500; line-height: 1.45; text-align: right; }
  .crumbs { display: flex; flex-wrap: wrap; justify-content: flex-end; gap: 0 5px; }
  .sep { color: var(--ink-3); font-weight: 400; }
  .copy { align-self: flex-start; margin-top: auto; height: 32px; padding: 0 12px; border-radius: 8px; border: 0; background: var(--side); font-size: 12px; font-weight: 500; color: var(--ink-2); display: inline-flex; align-items: center; gap: 6px; }
  .copy:hover { background: var(--soft); color: var(--ink); }
  .nothing { margin: auto; text-align: center; font-size: 13px; }
  .recent { display: flex; flex-wrap: wrap; align-items: center; gap: 6px; margin-bottom: 12px; font-size: 12.5px; }
  .recent .chip { height: 28px; padding: 0 11px; border-radius: 999px; border: 1px solid var(--line); background: var(--card); font: inherit; font-size: 12.5px; color: var(--ink); }
  .recent .chip:hover { background: var(--hover); }
  .recent .clr { border: 0; background: none; font: inherit; font-size: 12px; color: var(--ink-3); }
</style>
