<script module>
  let cachedSpots = null;
</script>

<script>
  import { onMount } from "svelte";
  import { listen } from "@tauri-apps/api/event";
  import { api, fmtCount, fmtSize } from "./lib/api.js";
  import Sweeper from "./Sweeper.svelte";

  let { notify } = $props();

  let spots = $state([]);
  let picked = $state(new Set());
  let open = $state(new Set());
  let scanning = $state(false);
  let confirming = $state(false);
  let busy = $state(false);

  const GROUPS = [
    ["dev", "Developer leftovers"],
    ["apps", "Apps and games"],
    ["caches", "Caches"],
    ["system", "Windows"],
  ];
  const TAGS = {
    rebuilds: "Rebuilds itself",
    review: "Your call",
    uninstall: "Uninstall",
    windows: "Windows Disk Cleanup",
    shrink: "Shrink",
  };

  const keys = (s) => (s.subs.length ? s.subs.map((x) => x.id) : [s.id]);
  const defaults = (s) => (s.subs.length ? s.subs.filter((x) => x.pick).map((x) => x.id) : s.pick ? [s.id] : []);

  function add(s) {
    if (spots.some((x) => x.id === s.id)) return;
    spots = [...spots, s].sort((a, b) => b.counts - a.counts || b.bytes - a.bytes);
    picked = new Set([...picked, ...defaults(s)]);
  }

  async function scan() {
    scanning = true;
    confirming = false;
    spots = [];
    picked = new Set();
    const off = await listen("deep-spot", (e) => add(e.payload));
    try {
      const all = await api.deepScan();
      for (const s of all) add(s);
    } catch (e) {
      notify(String(e));
    } finally {
      off();
      scanning = false;
    }
  }
  // Switching tabs shouldn't re-measure every cache folder: reuse this session's result.
  onMount(() => {
    if (cachedSpots) { spots = cachedSpots.spots; picked = new Set(cachedSpots.picked); }
    else scan();
  });
  $effect(() => { if (!scanning && spots.length) cachedSpots = { spots, picked: [...picked] }; });

  function toggleSpot(s) {
    const ks = keys(s);
    const on = ks.every((k) => picked.has(k));
    const n = new Set(picked);
    for (const k of ks) on ? n.delete(k) : n.add(k);
    picked = n;
    confirming = false;
  }
  function toggle(k) {
    const n = new Set(picked);
    n.has(k) ? n.delete(k) : n.add(k);
    picked = n;
    confirming = false;
  }
  function flip(id) {
    const n = new Set(open);
    n.has(id) ? n.delete(id) : n.add(id);
    open = n;
  }

  const pickedBytes = (s) => (s.subs.length ? s.subs.filter((x) => picked.has(x.id)).reduce((a, x) => a + x.bytes, 0) : picked.has(s.id) ? s.bytes : 0);
  const found = $derived(spots.filter((s) => s.counts).reduce((a, s) => a + s.bytes, 0));
  const chosen = $derived(spots.filter((s) => s.counts).reduce((a, s) => a + pickedBytes(s), 0));
  const chosenIds = $derived([...picked]);
  const handsOff = $derived(spots.filter((s) => ["uninstall", "windows", "shrink"].includes(s.tag) && keys(s).some((k) => picked.has(k))));

  function ago(ms) {
    if (!ms) return "";
    const d = (Date.now() - ms) / 86400000;
    if (d < 1) return "today";
    if (d < 2) return "yesterday";
    if (d < 31) return `${Math.round(d)} days ago`;
    if (d < 365) return `${Math.round(d / 30)} months ago`;
    const y = d / 365;
    return y < 1.5 ? "a year ago" : `${Math.round(y)} years ago`;
  }
  const usedWord = (s) => (s.id === "steam" ? "Played" : s.id === "projects" ? "Worked on" : "Used");
  const stale = (ms) => ms && Date.now() - ms > 90 * 86400000;

  async function run() {
    if (!confirming) { confirming = true; return; }
    busy = true;
    try {
      document.querySelector(".clean")?.scrollTo({ top: 0, behavior: "smooth" });
      const [r] = await Promise.all([api.deepClean(chosenIds), new Promise((ok) => setTimeout(ok, 2600))]);
      notify(r.freed ? `Freed ${fmtSize(r.freed)}${r.notes.length ? ` · ${r.notes[0]}` : ""}` : r.notes[0] ?? "Nothing was cleared.");
      confirming = false;
      await scan();
    } catch (e) {
      notify(String(e));
    } finally {
      busy = false;
    }
  }
</script>

<div class="deep">
  <div class="sum">
    <div class="row">
      <div class="big">
        <b class="num">{busy ? "Cleaning…" : fmtSize(found) || "0 B"}</b>
        <span>{busy ? `freeing ${fmtSize(chosen)}` : scanning ? "found so far · still looking…" : `found in ${spots.length} places outside your own files`}</span>
      </div>
      <button class="btn" disabled={scanning || busy} onclick={scan}>
        <svg class:spin={scanning} width="14" height="14" viewBox="0 0 16 16" aria-hidden="true"><path d="M13.5 8A5.5 5.5 0 1 1 11.8 4M13.5 2v3.5H10" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" /></svg>
        {scanning ? "Looking" : "Look again"}
      </button>
    </div>
    <Sweeper mode={busy ? "clean" : scanning ? "scan" : "idle"} share={found ? Math.min(0.6, Math.max(0.08, chosen / found)) : 0.3} />
  </div>

  {#each GROUPS as [gid, gname] (gid)}
    {@const list = spots.filter((s) => s.group === gid)}
    {#if list.length}
      <h2>{gname}</h2>
      <div class="list">
        {#each list as s (s.id)}
          {@const ks = keys(s)}
          {@const on = ks.filter((k) => picked.has(k)).length}
          <div class="spot">
            <div class="sh">
              <input type="checkbox" checked={on === ks.length} indeterminate={on > 0 && on < ks.length} onchange={() => toggleSpot(s)} aria-label="Include {s.title}" />
              <div class="st">
                <div class="tl">
                  <b>{s.title}</b>
                  <span class="tag t-{s.tag}">{TAGS[s.tag]}</span>
                  {#if s.admin}<span class="tag t-admin">Needs admin</span>{/if}
                </div>
                <p>{s.why}</p>
                <small>{s.how}</small>
                {#if s.note}<small class="warn">{s.note}</small>{/if}
              </div>
              <div class="sz num">
                <b>{fmtSize(s.bytes)}</b>
                <small>{s.counts ? (s.subs.length ? `${s.subs.length} items` : s.last_used ? `${usedWord(s)} ${ago(s.last_used)}` : "") : "size on disk"}</small>
              </div>
            </div>
            {#if s.subs.length}
              {@const shown = open.has(s.id) ? s.subs : s.subs.slice(0, 4)}
              <div class="subs">
                {#each shown as x (x.id)}
                  <label class="sub" title={x.detail}>
                    <input type="checkbox" checked={picked.has(x.id)} onchange={() => toggle(x.id)} />
                    <span class="sn ellipsis">{x.name}</span>
                    <span class="sd ellipsis">{x.detail}</span>
                    <span class="su" class:old={stale(x.last_used)}>{x.last_used ? `${usedWord(s)} ${ago(x.last_used)}` : ""}</span>
                    <span class="ss num">{fmtSize(x.bytes)}</span>
                  </label>
                {/each}
                {#if s.subs.length > 4}
                  <button class="more" onclick={() => flip(s.id)}>{open.has(s.id) ? "Show fewer" : `Show all ${s.subs.length}`}</button>
                {/if}
              </div>
            {/if}
          </div>
        {/each}
      </div>
    {/if}
  {/each}

  {#if scanning && !spots.length}
    <div class="looking">
      {#each ["Developer caches", "Old project folders", "Docker and Linux disks", "AI models", "Steam games", "Browser and app caches", "Windows leftovers"] as w, i (w)}
        <span style="animation-delay:{i * 0.15}s">{w}</span>
      {/each}
    </div>
  {/if}
  {#if !scanning && !spots.length}
    <p class="none">Nothing big found outside your own files.</p>
  {/if}
</div>

<footer class="foot">
  <span class="note">
    {#if confirming}
      Caches are deleted for good; they rebuild themselves.{#if handsOff.length} {handsOff.map((s) => s.title).join(", ")} will ask you to confirm.{/if}
    {:else}Older than 3 months is picked for you. Nothing you made yourself is in this list.{/if}
  </span>
  {#if confirming}<button class="btn" onclick={() => (confirming = false)}>Cancel</button>{/if}
  <button class="btn primary" disabled={!chosenIds.length || busy || scanning} onclick={run}>
    {busy ? "Cleaning…" : confirming ? "Yes, clean" : chosen ? `Free ${fmtSize(chosen)}` : "Clean"}
  </button>
</footer>

<style>
  .deep { padding-bottom: 8px; }
  .sum { margin-top: 20px; display: flex; flex-direction: column; gap: 14px; padding: 18px 20px 16px; border: 1px solid var(--line); border-radius: 14px; background: var(--card); }
  .row { display: flex; align-items: center; gap: 16px; }
  .big { flex: 1; display: flex; align-items: baseline; gap: 10px; }
  .sum b { font-size: 28px; font-weight: 600; letter-spacing: -0.03em; }
  .sum span { font-size: 13px; color: var(--ink-3); }
  .sum .btn { display: inline-flex; align-items: center; gap: 6px; }

  h2 { margin: 26px 0 10px; font-size: 13px; font-weight: 600; color: var(--ink-3); }
  .list { display: flex; flex-direction: column; gap: 10px; }
  .spot { border: 1px solid var(--line); border-radius: 14px; background: var(--card); padding: 16px; }
  .sh { display: flex; gap: 12px; align-items: flex-start; }
  .sh > input { margin-top: 3px; }
  .st { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 3px; }
  .tl { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
  .tl b { font-size: 14px; font-weight: 600; }
  .st p { margin: 2px 0 0; font-size: 12.5px; line-height: 1.5; color: var(--ink-2); max-width: 640px; }
  .st small { font-size: 12px; color: var(--ink-3); }
  .st .warn { color: #b45309; }
  .tag { font-size: 11px; font-weight: 500; padding: 2px 8px; border-radius: 999px; background: var(--soft); color: var(--ink-2); }
  .t-rebuilds { background: #ecfdf3; color: #067647; }
  .t-review, .t-uninstall { background: #fff7ed; color: #b45309; }
  .t-admin { background: var(--soft); color: #52525b; }
  .sz { display: flex; flex-direction: column; align-items: flex-end; white-space: nowrap; }
  .sz b { font-size: 16px; font-weight: 600; }
  .sz small { margin-top: 2px; font-size: 12px; color: var(--ink-3); }

  .subs { margin: 12px 0 0 28px; border-top: 1px solid var(--line-2); padding-top: 4px; }
  .sub { height: 34px; display: flex; align-items: center; gap: 10px; font-size: 12.5px; padding: 0 4px; border-radius: 6px; cursor: pointer; }
  .sub:hover { background: var(--soft); }
  .sn { flex: 0 1 260px; min-width: 0; font-weight: 500; }
  .sd { flex: 1; min-width: 0; color: var(--ink-3); }
  .su { width: 150px; text-align: right; color: var(--ink-3); white-space: nowrap; }
  .su.old { color: #b45309; }
  .ss { width: 70px; text-align: right; font-weight: 500; }
  .more { margin: 4px 0 0 4px; border: 0; background: none; padding: 4px 0; font-size: 12.5px; font-weight: 500; color: var(--ink-2); }
  .more:hover { color: var(--ink); text-decoration: underline; text-underline-offset: 3px; }

  .looking { margin-top: 22px; display: flex; flex-wrap: wrap; gap: 8px; }
  .looking span { font-size: 12.5px; color: var(--ink-3); padding: 6px 12px; border-radius: 999px; background: var(--soft); animation: pulse 1.6s ease-in-out infinite both; }
  .none { margin: 18px 0 0; font-size: 13px; color: var(--ink-3); }
  .spin { animation: spin 0.9s linear infinite; }
  @keyframes spin { to { transform: rotate(360deg); } }
  @keyframes pulse { 0%, 100% { opacity: 1; } 50% { opacity: 0.45; } }

  .foot { position: fixed; z-index: 5; left: var(--side-w, 240px); right: 0; bottom: 0; height: 68px; display: flex; align-items: center; gap: 10px; padding: 0 32px; background: var(--bar); backdrop-filter: blur(12px); border-top: 1px solid var(--line); }
  .note { flex: 1; font-size: 13px; color: var(--ink-3); }
</style>
