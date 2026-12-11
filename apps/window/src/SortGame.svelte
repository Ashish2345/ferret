<script>
  // "Sort it": a tiny game for the wait while Ferret reads your drives.
  // A file drops; send it to the right folder before it lands.
  // Keys: ← Photos, ↓ Docs, → Music (or 1 2 3, or click a folder).
  import { onDestroy } from "svelte";

  let { done = false } = $props();

  const BINS = [
    { id: "photo", label: "Photos", key: "←", icon: "M2 3h12v10H2zM2 10.5l3.5-3 3 2.5 2-1.5 3.5 3" },
    { id: "doc", label: "Docs", key: "↓", icon: "M3.5 1.5h6l3 3v10h-9zM9.5 1.5v3h3M5.5 8h5M5.5 10.5h5" },
    { id: "music", label: "Music", key: "→", icon: "M6 12V3l7-1.5V10.5M6 12a2 2 0 1 1-4 0 2 2 0 0 1 4 0zM13 10.5a2 2 0 1 1-4 0 2 2 0 0 1 4 0z" },
  ];
  const FILES = {
    photo: ["IMG_4471.jpg", "beach-day.heic", "Screenshot (212).png", "wedding_0981.jpg", "cat-loaf.webp", "passport-scan.png", "sunset_FINAL.jpg"],
    doc: ["invoice_final_FINAL.pdf", "resume_v7.docx", "tax-2025.xlsx", "lease-signed.pdf", "notes.txt", "budget (3).xlsx", "thesis-draft.docx"],
    music: ["voice-memo-12.m4a", "road-trip-mix.mp3", "podcast-ep12.wav", "lofi-beats.flac", "ringtone.mp3", "demo-take-3.wav"],
  };
  const BEST = "ferret.sortBest";

  let playing = $state(false);
  let over = $state(false);
  let score = $state(0);
  let streak = $state(0);
  let lives = $state(3);
  let best = $state(+localStorage.getItem(BEST) || 0);
  let file = $state(null); // { name, kind, y }
  let flash = $state(null); // { bin, ok }
  let fly = $state(null); // { bin, name, ok }
  let raf = 0, last = 0;

  const speed = () => Math.min(0.62, 0.22 + score * 0.018); // share of the drop per second

  function next() {
    const kinds = Object.keys(FILES);
    const kind = kinds[Math.floor(Math.random() * kinds.length)];
    const list = FILES[kind];
    file = { name: list[Math.floor(Math.random() * list.length)], kind, y: 0 };
  }
  function start() {
    score = 0; streak = 0; lives = 3; over = false; playing = true;
    next();
    last = performance.now();
    cancelAnimationFrame(raf);
    raf = requestAnimationFrame(tick);
  }
  function tick(t) {
    const dt = Math.min(0.05, (t - last) / 1000);
    last = t;
    if (file) {
      file.y += dt * speed();
      if (file.y >= 1) miss(null);
    }
    if (playing) raf = requestAnimationFrame(tick);
  }
  function miss(bin) {
    lives -= 1;
    streak = 0;
    flash = { bin, ok: false };
    setTimeout(() => (flash = null), 260);
    if (lives <= 0) end();
    else next();
  }
  function end() {
    playing = false;
    over = true;
    file = null;
    cancelAnimationFrame(raf);
    if (score > best) { best = score; localStorage.setItem(BEST, String(best)); }
  }
  function send(i) {
    if (!playing || !file) return;
    const bin = BINS[i].id;
    fly = { bin: i, name: file.name, ok: bin === file.kind };
    setTimeout(() => (fly = null), 240);
    if (bin === file.kind) {
      score += 1 + Math.floor(streak / 5);
      streak += 1;
      flash = { bin: i, ok: true };
      setTimeout(() => (flash = null), 200);
      next();
    } else miss(i);
  }
  function onKey(e) {
    if (e.target.closest?.("input, textarea")) return;
    const i = { ArrowLeft: 0, "1": 0, ArrowDown: 1, "2": 1, ArrowRight: 2, "3": 2 }[e.key];
    if (i !== undefined && playing) { e.preventDefault(); send(i); }
    else if ((e.key === " " || e.key === "Enter") && !playing && document.activeElement?.closest?.(".game")) { e.preventDefault(); start(); }
  }
  onDestroy(() => cancelAnimationFrame(raf));
</script>

<svelte:window onkeydown={onKey} />

<div class="game card">
  <div class="hd">
    <b>Sort it</b>
    <span class="sub">{done ? "Your files are ready. One more round?" : "While Ferret reads your drives: send each file to its folder."}</span>
    <span class="sp"></span>
    {#if playing || over}
      <span class="stat num">Score <b>{score}</b></span>
      <span class="lives" aria-label="{lives} lives left">{#each [0, 1, 2] as i}<i class:gone={i >= lives}></i>{/each}</span>
    {/if}
    <span class="stat num faint">Best {best}</span>
  </div>

  <div class="field">
    {#if playing && file}
      <div class="drop" style="top: calc({file.y} * (100% - 52px))">
        <span class="ext">{file.name.split(".").pop()}</span><span class="nm">{file.name}</span>
      </div>
      {#if streak >= 3}<span class="streak num">{streak} in a row{streak >= 5 ? " · bonus" : ""}</span>{/if}
    {:else}
      <div class="intro">
        {#if over}
          <b class="num">{score} {score === 1 ? "file" : "files"} sorted{score >= best && score > 0 ? " · new best!" : ""}</b>
          <span>Ferret does this for real once it knows your folders.</span>
        {:else}
          <b>Files are dropping. Catch them.</b>
          <span>Use ← ↓ → (or 1 2 3) to send each one to Photos, Docs or Music. It gets faster.</span>
        {/if}
        <button class="btn primary" onclick={start}>{over ? "Play again" : "Play"}</button>
      </div>
    {/if}
    {#if fly}<span class="fly b{fly.bin}" class:bad={!fly.ok}>{fly.name}</span>{/if}
  </div>

  <div class="bins">
    {#each BINS as b, i (b.id)}
      <button class="bin" class:ok={flash?.bin === i && flash.ok} class:bad={flash?.bin === i && !flash.ok} onclick={() => send(i)} disabled={!playing}>
        <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true"><path d={b.icon} fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round" stroke-linecap="round" /></svg>
        {b.label}<span class="kc">{b.key}</span>
      </button>
    {/each}
  </div>
</div>

<style>
  .game { width: 100%; margin-top: 20px; padding: 16px 18px 14px; text-align: left; display: flex; flex-direction: column; gap: 10px; }
  .hd { display: flex; align-items: center; gap: 10px; font-size: 13px; }
  .hd b { font-size: 14px; }
  .sub { color: var(--ink-3); }
  .sp { flex: 1; }
  .stat b { font-weight: 700; }
  .faint { color: var(--ink-3); }
  .lives { display: flex; gap: 4px; }
  .lives i { width: 8px; height: 8px; border-radius: 50%; background: var(--solid); transition: opacity 0.2s, transform 0.2s; }
  .lives i.gone { opacity: 0.15; transform: scale(0.7); }
  .field { position: relative; height: 170px; border-radius: 12px; background: var(--soft); overflow: hidden; }
  .drop { position: absolute; left: 50%; transform: translateX(-50%); display: flex; align-items: center; gap: 8px; padding: 8px 12px 8px 8px; border-radius: 10px; background: var(--card); box-shadow: var(--shadow); font-size: 13px; white-space: nowrap; }
  .ext { font-size: 10px; font-weight: 700; text-transform: uppercase; letter-spacing: 0.04em; padding: 3px 6px; border-radius: 5px; background: var(--solid); color: var(--on-solid); }
  .streak { position: absolute; right: 12px; top: 10px; font-size: 12px; font-weight: 600; color: var(--ink-2); }
  .intro { height: 100%; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 6px; text-align: center; font-size: 13px; color: var(--ink-2); }
  .intro b { font-size: 15px; color: var(--ink); }
  .intro .btn { margin-top: 8px; }
  .bins { display: grid; grid-template-columns: repeat(3, 1fr); gap: 8px; }
  .bin { height: 42px; display: flex; align-items: center; justify-content: center; gap: 8px; border: 1px solid var(--line); border-radius: 10px; background: var(--card); font-size: 13px; font-weight: 500; transition: transform 0.1s, background 0.15s, border-color 0.15s; }
  .bin:not(:disabled):hover { border-color: var(--line-strong); }
  .bin:not(:disabled):active { transform: translateY(1px); }
  .bin .kc { height: 20px; min-width: 22px; font-size: 11px; padding: 0 5px; }
  .bin.ok { background: var(--solid); color: var(--on-solid); border-color: var(--solid); }
  .bin.bad { animation: shake 0.26s; border-color: var(--danger); }
  .fly { position: absolute; bottom: 4px; font-size: 12px; font-weight: 600; pointer-events: none; animation: fly 0.24s ease-in forwards; }
  .fly.b0 { left: 14%; } .fly.b1 { left: 45%; } .fly.b2 { left: 76%; }
  .fly.bad { color: var(--danger); }
  @keyframes fly { from { opacity: 1; transform: translateY(0); } to { opacity: 0; transform: translateY(24px) scale(0.8); } }
  @keyframes shake { 25% { transform: translateX(-4px); } 75% { transform: translateX(4px); } }
  @media (prefers-reduced-motion: reduce) { .bin.bad, .fly { animation: none; } }
</style>
