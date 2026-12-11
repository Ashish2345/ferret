<script>
  // A cover-style preview for cards: photo thumbnails fill the box, other files show their icon centred.
  import { thumb, isPhoto } from "./lib/api.js";
  let { path, ext = "", px = 256, icon = 44 } = $props();
  let src = $state(null);
  let el = $state();
  const photo = $derived(isPhoto(ext));
  $effect(() => {
    const p = path;
    src = null;
    if (!el || !p) return;
    let alive = true;
    const io = new IntersectionObserver((es) => {
      if (!es.some((e) => e.isIntersecting)) return;
      io.disconnect();
      thumb(p, photo ? px : 96).then((u) => alive && (src = u));
    });
    io.observe(el);
    return () => { alive = false; io.disconnect(); };
  });
</script>

<span class="th" class:photo bind:this={el} aria-hidden="true">
  {#if src}<img {src} alt="" draggable="false" style={photo ? "" : `width:${icon}px;height:${icon}px`} />{/if}
  {#if !photo && ext}<span class="ext">{ext.slice(0, 4).toUpperCase()}</span>{/if}
</span>

<style>
  .th { position: absolute; inset: 0; display: flex; align-items: center; justify-content: center; background: var(--soft); overflow: hidden; }
  .th img { animation: appear 0.16s ease-out; }
  .th.photo img { width: 100%; height: 100%; object-fit: cover; }
  .th:not(.photo) img { object-fit: contain; }
  .ext { position: absolute; left: 8px; bottom: 8px; font-size: 10px; font-weight: 600; letter-spacing: 0.04em; color: var(--ink-3); background: var(--card); border: 1px solid var(--line); border-radius: 5px; padding: 1px 5px; }
  @keyframes appear { from { opacity: 0; } }
</style>
