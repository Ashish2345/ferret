<script>
  // A file's real Windows icon, or a thumbnail for pictures and videos.
  // Loads only once the icon scrolls into view.
  import { thumb, isPhoto } from "./lib/api.js";

  let { path, ext = "", size = 28, px = 64, fill = false } = $props();

  let src = $state(null);
  let el = $state();
  const photo = $derived(isPhoto(ext));

  $effect(() => {
    const p = path;
    const want = px;
    src = null;
    if (!el || !p) return;
    let alive = true;
    const io = new IntersectionObserver((entries) => {
      if (!entries.some((e) => e.isIntersecting)) return;
      io.disconnect();
      thumb(p, want).then((u) => {
        if (alive) src = u;
      });
    });
    io.observe(el);
    return () => {
      alive = false;
      io.disconnect();
    };
  });
</script>

<span
  class="fi"
  class:photo
  class:fill
  bind:this={el}
  style={fill ? "" : `width:${size}px;height:${size}px`}
  aria-hidden="true"
>
  {#if src}
    <img {src} alt="" draggable="false" />
  {:else}
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.2" stroke-linejoin="round">
      <path d="M6.5 3h7.5l4.5 4.5V20a1 1 0 0 1-1 1h-11a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1z" />
      <path d="M13.5 3v5h5" />
    </svg>
  {/if}
</span>

<style>
  .fi { flex-shrink: 0; display: inline-flex; align-items: center; justify-content: center; color: var(--ink-3); position: relative; }
  .fi svg { width: 78%; height: 78%; opacity: 0.7; }
  .fi img { width: 100%; height: 100%; object-fit: contain; animation: appear 0.16s ease-out; }
  .fi.photo img { object-fit: cover; border-radius: 5px; box-shadow: 0 0 0 1px var(--line); }
  .fi.fill { width: 100%; height: 100%; }
  .fi.fill img { object-fit: contain; width: 112px; height: 112px; }
  .fi.fill.photo img { object-fit: contain; border-radius: 10px; box-shadow: 0 8px 24px rgba(0, 0, 0, 0.25), 0 0 0 1px var(--line); width: auto; height: auto; max-width: 100%; max-height: 100%; }
  .fi.fill svg { width: 30%; height: 30%; }
  @keyframes appear { from { opacity: 0; } }
</style>
