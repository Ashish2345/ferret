<script>
  import { ui, closeMenu } from "./lib/ui.svelte.js";
  let el = $state();
  let pos = $state({ x: 0, y: 0 });
  let active = $state(-1);
  const items = $derived(ui.menu?.items ?? []);
  const acts = $derived(items.map((it, i) => (it === "-" || it.disabled ? -1 : i)).filter((i) => i >= 0));

  $effect(() => {
    const m = ui.menu;
    active = -1;
    if (!m || !el) return;
    const r = el.getBoundingClientRect();
    pos = { x: Math.min(m.x, innerWidth - r.width - 8), y: m.y + r.height > innerHeight - 8 ? Math.max(8, m.y - r.height) : m.y };
  });
  function key(e) {
    if (!ui.menu) return;
    if (e.key === "Escape") closeMenu();
    else if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      const k = acts.indexOf(active);
      active = acts[(k + (e.key === "ArrowDown" ? 1 : acts.length - 1) + (k < 0 && e.key === "ArrowUp" ? 1 : 0)) % acts.length];
    } else if (e.key === "Enter" && active >= 0) pick(items[active]);
    else if (e.key === "Tab") closeMenu();
    else if (e.key.length > 1 && !["Shift", "Control", "Alt"].includes(e.key)) {} // Delete, Home...: swallowed
    else if (e.ctrlKey) {} // Ctrl+A, Ctrl+C...: swallowed
    else return;
    e.preventDefault();
    e.stopPropagation();
  }
  function pick(it) {
    closeMenu();
    it.run?.();
  }
</script>

<svelte:window onkeydowncapture={key} onblur={closeMenu} />

{#if ui.menu}
  <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
  <div class="scrim" onclick={closeMenu} oncontextmenu={(e) => { e.preventDefault(); closeMenu(); }}></div>
  <div class="menu" role="menu" bind:this={el} style="left:{pos.x}px;top:{pos.y}px">
    {#each items as it, i (i)}
      {#if it === "-"}
        {#if i > 0 && i < items.length - 1 && items[i - 1] !== "-"}<div class="sep"></div>{/if}
      {:else}
        <button role="menuitem" class:danger={it.danger} class:on={active === i} disabled={it.disabled} onmouseenter={() => (active = i)} onclick={() => pick(it)}>
          <span>{it.label}</span>{#if it.kbd}<kbd>{it.kbd}</kbd>{/if}
        </button>
      {/if}
    {/each}
  </div>
{/if}

<style>
  .scrim { position: fixed; inset: 0; z-index: 90; }
  .menu { position: fixed; z-index: 91; min-width: 220px; padding: 5px; border-radius: 12px; background: var(--card); box-shadow: var(--shadow-pop); animation: pop 0.1s ease-out; transform-origin: top left; }
  @keyframes pop { from { opacity: 0; transform: scale(0.97); } }
  button { width: 100%; height: 32px; padding: 0 10px; display: flex; align-items: center; gap: 16px; border: 0; border-radius: 7px; background: transparent; font: inherit; font-size: 13px; color: var(--ink); text-align: left; }
  button span { flex: 1; }
  button.on { background: var(--hover); }
  button.danger { color: var(--danger); }
  button:disabled { opacity: 0.4; }
  kbd { font: inherit; font-size: 11.5px; color: var(--ink-4); }
  .sep { height: 1px; margin: 5px 6px; background: var(--line-2); }
</style>
