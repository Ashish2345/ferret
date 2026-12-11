<script>
  import { api, fmtCount, fmtSize, fmtDate, fmtAgo } from "./lib/api.js";
  import Thumb from "./Thumb.svelte";
  import { openMenu, fileMenu } from "./lib/ui.svelte.js";
  import { folded, toggleFold } from "./lib/fold.svelte.js";

  let { status, lib, lastScanAt, cleanBytes, onrescan, onopen, notify } = $props();

  let recent = $state([]);
  let groups = $state([]);

  let bump = $state(0); // after a move or delete from the right-click menu
  $effect(() => {
    void indexedFiles;
    void bump;
    api.search("", 6).then((r) => (recent = r.results), (e) => notify(String(e)));
    api.cleanup().then((g) => (groups = g.filter((x) => x.id !== "videos").sort((a, b) => b.bytes - a.bytes)), (e) => notify(String(e)));
  });

  const hour = new Date().getHours();
  const today = new Date().toLocaleDateString(undefined, { weekday: "long", day: "numeric", month: "long" });
  const greeting = hour < 5 ? "Good evening" : hour < 12 ? "Good morning" : hour < 18 ? "Good afternoon" : "Good evening";

  const names = { image: "Images", video: "Videos", audio: "Music", document: "Documents", archive: "Archives", installer: "Installers" };
  const icons = {
    image: "M2 3h12v10H2zM2 10.5l3.5-3 3 2.5 2-1.5 3.5 3M10.5 6.5h.01",
    video: "M1.5 4h9v8h-9zM10.5 7l4-2.5v7l-4-2.5",
    audio: "M6 12V3l7-1.5V10.5M6 12a2 2 0 1 1-4 0 2 2 0 0 1 4 0zM13 10.5a2 2 0 1 1-4 0 2 2 0 0 1 4 0z",
    document: "M3.5 1.5h6l3 3v10h-9zM9.5 1.5v3h3M5.5 8h5M5.5 10.5h5",
    archive: "M1.5 3h13v3h-13zM2.5 6v7.5h11V6M6.5 9h3",
    installer: "M8 1.5v8M4.5 6 8 9.5 11.5 6M2 11v3h12v-3",
  };
  const groupIcon = {
    duplicates: "M5 5h8v9H5zM3 11V2h8",
    installers: icons.installer,
    downloads: "M8 2v8M5 7l3 3 3-3M2.5 12.5h11",
    screenshots: "M2 4h12v9H2zM5.5 4l1-1.5h3l1 1.5M8 11a2.2 2.2 0 1 0 0-4.4A2.2 2.2 0 0 0 8 11z",
  };

  async function open(r) {
    try { await api.open(r.path); } catch (e) { notify(String(e)); }
  }
  // A plain number: effects re-run when a scan changes the index, not on every progress tick.
  const indexedFiles = $derived(`${status?.files}:${status?.last_scan?.finished_at ?? 0}`);
</script>

{#snippet fold(key, label)}
  <button class="fold" aria-expanded={!folded[key]} onclick={() => toggleFold(key)}>
    <h2>{label}</h2>
    <svg class:shut={folded[key]} width="12" height="12" viewBox="0 0 16 16" aria-hidden="true"><path d="M4 6l4 4 4-4" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" /></svg>
  </button>
{/snippet}

<section class="home">
  <div class="hello">
    <h1>{greeting}</h1>
    <p>{today}{#if status?.scanning} · updating your library{/if}</p>
  </div>

  <div class="head">{@render fold("home-library", "Library")}</div>
  {#if !folded["home-library"]}
  <div class="shelves">
    {#each lib?.shelves ?? [] as s (s.kind)}
      <button class="shelf" onclick={() => onopen(s.kind)}>
        <span class="folder">
          <span class="back"></span>
          {#each s.peek as p, i (p.id)}
            <span class="paper p{i}" class:doc={s.kind !== "image" && s.kind !== "video"}><Thumb path={p.path} ext={p.ext} px={160} icon={26} /></span>
          {/each}
          <span class="front">
            <svg width="20" height="20" viewBox="0 0 16 16" aria-hidden="true"><path d={icons[s.kind]} fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" /></svg>
          </span>
        </span>
        <b>{names[s.kind]}</b>
        <small class="num">{fmtCount(s.count)} · {fmtSize(s.bytes) || "0 B"}</small>
      </button>
    {/each}
  </div>

  {/if}

  <div class="head">
    {@render fold("home-cleanup", "Clean up")}
    {#if cleanBytes > 0}<span class="free num">Free up to {fmtSize(cleanBytes)}</span>{/if}
    <button class="link" onclick={() => onopen("cleanup")}>Review all</button>
  </div>
  {#if !folded["home-cleanup"]}
  <div class="groups">
    {#each groups as g (g.id)}
      <button class="group" class:clear={!g.count} onclick={() => onopen("cleanup")}>
        <span class="gi"><svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true"><path d={groupIcon[g.id]} fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" /></svg></span>
        <b>{g.title}</b>
        <small>{g.sub}</small>
        <span class="gs num">{g.count ? `${fmtCount(g.count)} files · ${fmtSize(g.bytes)}` : "Nothing to clean"}</span>
      </button>
    {/each}
  </div>

  {/if}

  <div class="head">
    {@render fold("home-recent", "Recent")}
    <button class="link" onclick={() => onopen("recent")}>See all</button>
  </div>
  {#if !folded["home-recent"]}
  <div class="recent">
    {#each recent as r (r.id)}
      <button class="rc" oncontextmenu={(e) => openMenu(e, fileMenu([r.path], { changed: () => bump++ }))} onclick={() => open(r)} title={r.path}>
        <span class="pv"><Thumb path={r.path} ext={r.ext} px={200} icon={36} /></span>
        <b class="ellipsis">{r.name}</b>
        <small class="num">{fmtDate(r.modified)}</small>
      </button>
    {:else}
      <div class="empty">{status?.loading ? "Loading your files…" : "No files yet. Add a place in Settings."}</div>
    {/each}
  </div>
  {/if}
</section>

<style>
  .home { flex: 1; min-width: 0; overflow-y: auto; padding: 28px 32px 32px; }
  .hello { display: flex; flex-direction: column; }
  h1 { margin: 0; font-size: 26px; font-weight: 600; letter-spacing: -0.03em; }
  .hello p { margin: 6px 0 0; font-size: 13.5px; color: var(--ink-3); }

  .head { margin: 26px 0 12px; display: flex; align-items: center; gap: 10px; }
  .fold { display: flex; align-items: center; gap: 6px; margin-left: -6px; padding: 2px 6px; border: 0; border-radius: 6px; background: transparent; color: var(--ink-3); }
  .fold:hover { background: var(--soft); color: var(--ink); }
  .fold svg { transition: transform 0.15s; }
  .fold svg.shut { transform: rotate(-90deg); }
  h2 { color: var(--ink); margin: 0; font-size: 15px; font-weight: 600; letter-spacing: -0.01em; }
  .link { margin-left: auto; border: 0; background: none; padding: 4px; font-size: 13px; font-weight: 500; color: var(--ink-2); }
  .link:hover { color: var(--ink); text-decoration: underline; text-underline-offset: 3px; }
  .free { font-size: 12px; font-weight: 600; padding: 3px 10px; border-radius: 999px; background: var(--ink); color: var(--on-solid); }

  .shelves { display: grid; grid-template-columns: repeat(6, minmax(0, 1fr)); gap: 14px; }
  .shelf { border: 0; background: none; padding: 0; text-align: left; display: flex; flex-direction: column; }
  .folder { position: relative; height: 112px; border-radius: 12px; }
  .back { position: absolute; inset: 0 0 0 0; border-radius: 12px; background: var(--line-strong); }
  .back::before { content: ""; position: absolute; left: 0; top: -7px; width: 42%; height: 16px; border-radius: 8px 8px 0 0; background: var(--line-strong); }
  .paper { position: absolute; width: 54%; height: 70%; top: 10px; border-radius: 6px; overflow: hidden; box-shadow: 0 1px 3px rgba(0, 0, 0, 0.15); background: var(--card); transition: transform 0.2s ease; }
  .paper.p0 { left: 14%; transform: rotate(-6deg); }
  .paper.p1 { right: 12%; transform: rotate(5deg); }
  .shelf:hover .p0 { transform: translateY(-10px) rotate(-8deg); }
  .shelf:hover .p1 { transform: translateY(-8px) rotate(7deg); }
  .front { position: absolute; left: 0; right: 0; bottom: 0; height: 64%; border-radius: 10px 10px 12px 12px; background: var(--track); box-shadow: 0 -1px 0 rgba(255, 255, 255, 0.8) inset, 0 -2px 6px rgba(0, 0, 0, 0.06); display: flex; align-items: flex-end; padding: 10px 12px; color: #525252; }
  .shelf b { margin-top: 10px; font-size: 13.5px; font-weight: 600; }
  .shelf small { margin-top: 2px; font-size: 12px; color: var(--ink-3); }

  .groups { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: 12px; }
  .group { display: flex; flex-direction: column; align-items: flex-start; padding: 16px; border-radius: 12px; border: 1px solid var(--line); background: var(--card); text-align: left; transition: border-color 0.12s, box-shadow 0.12s; }
  .group:hover { border-color: var(--line-strong); box-shadow: 0 4px 14px -8px rgba(0, 0, 0, 0.2); }
  .gi { width: 32px; height: 32px; border-radius: 8px; background: var(--soft); display: flex; align-items: center; justify-content: center; color: var(--ink-2); }
  .group b { margin-top: 12px; font-size: 13.5px; font-weight: 600; }
  .group small { margin-top: 3px; font-size: 12px; color: var(--ink-3); line-height: 1.4; }
  .gs { margin-top: auto; padding-top: 12px; font-size: 12.5px; font-weight: 600; }
  .group.clear { background: var(--soft2); border-style: dashed; }
  .group.clear b, .group.clear .gs { color: var(--ink-3); font-weight: 500; }
  .group.clear .gi { background: var(--soft); color: var(--ink-4); }
  .paper.doc :global(.th) { align-items: flex-start; padding-top: 10px; background: var(--card); }
  .paper.doc :global(.ext) { display: none; }

  .recent { display: grid; grid-template-columns: repeat(6, minmax(0, 1fr)); gap: 14px; }
  .rc { border: 0; background: none; padding: 0; text-align: left; display: flex; flex-direction: column; min-width: 0; }
  .pv { position: relative; aspect-ratio: 4 / 3; border-radius: 10px; overflow: hidden; border: 1px solid var(--line); transition: box-shadow 0.12s; }
  .rc:hover .pv { box-shadow: 0 6px 16px -8px rgba(0, 0, 0, 0.3); }
  .rc b { margin-top: 8px; font-size: 13px; font-weight: 500; }
  .rc small { margin-top: 1px; font-size: 12px; color: var(--ink-3); }
  .empty { grid-column: 1 / -1; padding: 24px; text-align: center; font-size: 13px; color: var(--ink-3); border: 1px dashed var(--line); border-radius: 12px; }
</style>
