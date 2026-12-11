<script>
  import { onMount } from "svelte";
  import { listen } from "@tauri-apps/api/event";
  import { api, fmtCount, fmtDate, shortFolder } from "./lib/api.js";
  import FileIcon from "./FileIcon.svelte";
  import { applyLook } from "./lib/prefs.svelte.js";

  let query = $state("");
  let resp = $state(null);
  let sel = $state(0);
  let input = $state();
  let error = $state("");
  let shown = $state(true);
  let listEl = $state();
  let seq = 0;

  $effect(() => {
    const q = query;
    const my = ++seq;
    error = "";
    api.search(q, 8).then(
      (r) => {
        if (my === seq) {
          resp = r;
          sel = 0;
        }
      },
      (e) => { if (my === seq) { resp = null; error = String(e); } },
    );
  });

  onMount(() => {
    applyLook();
    input?.focus();
    const off = listen("quick-open", () => {
      query = "";
      error = "";
      shown = false;
      requestAnimationFrame(() => (shown = true));
      setTimeout(() => input?.focus(), 10);
    });
    return () => off.then((f) => f());
  });

  const current = $derived(resp?.results[sel] ?? null);

  async function act(reveal) {
    if (!current) return;
    try {
      if (reveal) await api.reveal(current.path);
      else await api.open(current.path);
      await api.hideQuick();
    } catch (e) {
      error = String(e);
    }
  }

  function onKey(e) {
    const n = resp?.results.length ?? 0;
    if (e.key === "Escape") api.hideQuick();
    else if (e.key === "ArrowDown" && n) sel = Math.min(n - 1, sel + 1);
    else if (e.key === "ArrowUp" && n) sel = Math.max(0, sel - 1);
    else if (e.key === "Enter" && e.ctrlKey) act(true);
    else if (e.key === "Enter") act(false);
    else if (e.key === "Tab") {
      api.showMain(query);
      api.hideQuick();
    } else return;
    e.preventDefault();
    listEl?.querySelector(`[data-i="${sel}"]`)?.scrollIntoView({ block: "nearest" });
  }
</script>

<svelte:window onkeydown={onKey} />

<div class="pop" class:shown role="dialog" aria-label="Ferret quick search">
  <div class="bar">
    <span class="search-ico"><svg width="20" height="20" viewBox="0 0 16 16" aria-hidden="true"><path d="M7 12A5 5 0 1 0 7 2a5 5 0 0 0 0 10zM10.6 10.6 14.5 14.5" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" /></svg></span>
    <input bind:this={input} bind:value={query} placeholder="Search your files" aria-label="Search your files" spellcheck="false" />
    <span class="kc">Esc</span>
  </div>
  {#if resp?.chips.length}
    <div class="chips">
      {#each resp.chips as c (c.k + c.v)}
        <span class="chip">{c.k}: <b>{c.v}</b></span>
      {/each}
      {#if resp.words}<span class="faint">name has “{resp.words}”</span>{/if}
    </div>
  {/if}
  <div class="list" bind:this={listEl}>
    {#if resp?.results.length}
      <div class="label">{query.trim() ? "Best matches" : "Recently changed"}</div>
    {/if}
    {#each resp?.results ?? [] as r, i (r.id)}
      <button class="row" class:selected={i === sel} data-i={i} onmouseenter={() => (sel = i)} onclick={() => act(false)}>
        <FileIcon path={r.path} ext={r.ext} size={28} px={64} />
        <span class="main">
          <span class="name">{r.name}</span>
          <span class="sub">{shortFolder(r.folder)}</span>
        </span>
        <span class="time num">{fmtDate(r.modified)}</span>
      </button>
    {:else}
      {#if resp && query.trim()}
        <div class="none">
          <b>No file names match “{query}”</b>
          <span>Try part of a word, or press <span class="kc">Tab</span> to search in Ferret.</span>
        </div>
      {/if}
    {/each}
  </div>
  {#if error}<div class="error">{error}</div>{/if}
  <div class="foot">
    {#if resp}<span class="count num"><svg width="12" height="12" viewBox="0 0 16 16" aria-hidden="true"><path d="M9 1.5 3 9h4.5L7 14.5 13 7H8.5z" fill="none" stroke="var(--ink-2)" stroke-width="1.6" stroke-linejoin="round" /></svg>{fmtCount(resp.total)} of {fmtCount(resp.indexed)} files · {resp.took_ms < 1 ? resp.took_ms.toFixed(2) : resp.took_ms.toFixed(1)} ms</span>{/if}
    <span class="acts">
      <span>Open in Ferret <span class="kc">Tab</span></span>
      <span class="divider"></span>
      <span>Show in folder <span class="kc">Ctrl</span><span class="kc">↵</span></span>
      <span class="divider"></span>
      <span class="primary">Open <span class="kc">↵</span></span>
    </span>
  </div>
</div>

<style>
  :global(html[data-window="quick"] body) { padding: 0; }
  .pop {
    height: 100vh; background: var(--quick-bg); backdrop-filter: blur(30px) saturate(1.2); display: flex; flex-direction: column; overflow: hidden;
    opacity: 0; transform: scale(0.985); transition: opacity 0.12s ease-out, transform 0.12s ease-out;
  }
  .pop.shown { opacity: 1; transform: none; }
  .bar { height: 64px; flex-shrink: 0; display: flex; align-items: center; gap: 14px; padding: 0 16px 0 20px; border-bottom: 1px solid var(--line-2); }
  .search-ico { color: var(--pine); display: flex; }
  input { flex: 1; min-width: 0; border: 0; outline: none; background: transparent; font-size: 20px; font-weight: 500; user-select: text; color: var(--ink); }
  input::placeholder { color: #8f8f8f; font-weight: 400; }
  .chips { display: flex; align-items: center; gap: 6px; padding: 10px 20px 0; font-size: 12px; }
  .chips .chip { height: 26px; font-size: 12px; padding: 0 10px; }
  .list { flex: 1; min-height: 0; padding: 8px; display: flex; flex-direction: column; gap: 1px; overflow-y: auto; }
  .label { font-size: 12px; font-weight: 500; color: var(--ink-3); padding: 6px 12px 8px; flex-shrink: 0; }
  .row { height: 46px; flex-shrink: 0; display: flex; align-items: center; gap: 14px; padding: 0 12px; border: 0; border-radius: 10px; background: transparent; text-align: left; cursor: default; }
  .row.selected { background: var(--sel); box-shadow: inset 0 0 0 1px var(--sel-line); }
  .main { flex: 1; min-width: 0; display: flex; align-items: baseline; gap: 10px; }
  .name { font-weight: 500; font-size: 14px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; flex-shrink: 1; }
  .selected .name { font-weight: 600; }
  .sub { font-size: 12px; color: var(--ink-3); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; flex-shrink: 2; }
  .time { font-size: 12px; color: var(--ink-3); flex-shrink: 0; }
  .none { margin: auto; display: flex; flex-direction: column; align-items: center; gap: 6px; color: var(--ink-3); font-size: 13px; text-align: center; padding-bottom: 20px; }
  .none b { color: var(--ink); font-weight: 600; font-size: 15px; }
  .none .kc { margin: 0 2px; }
  .error { margin: 0 20px 8px; font-size: 12px; color: var(--warn); }
  .foot {
    height: 48px; flex-shrink: 0; display: flex; align-items: center; gap: 12px; padding: 0 14px 0 20px;
    border-top: 1px solid var(--line-2); background: rgba(250, 250, 250, 0.7); font-size: 12px; color: var(--ink-2);
  }
  .count { display: inline-flex; align-items: center; gap: 6px; }
  .acts { margin-left: auto; display: flex; align-items: center; gap: 14px; color: var(--ink-2); }
  .acts > span { display: flex; align-items: center; gap: 4px; }
  .acts .kc { margin-left: 2px; }
  .acts .primary { color: var(--ink); font-weight: 600; }
  .divider { width: 1px; height: 14px; background: var(--line); }
</style>
