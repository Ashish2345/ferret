<script>
  // A small "Label: Value ⌄" dropdown, like Finder's filter pills.
  let { label, options, value = $bindable() } = $props(); // options: [[value, text], ...]
  let open = $state(false);
  let root = $state();
  const text = $derived(options.find((o) => o[0] === value)?.[1] ?? "");

  $effect(() => {
    if (!open) return;
    const away = (e) => { if (!root?.contains(e.target)) open = false; };
    const esc = (e) => { if (e.key === "Escape") open = false; };
    window.addEventListener("pointerdown", away);
    window.addEventListener("keydown", esc);
    return () => { window.removeEventListener("pointerdown", away); window.removeEventListener("keydown", esc); };
  });
</script>

<div class="sel" bind:this={root}>
  <button class="pill" class:set={value !== options[0][0]} aria-haspopup="listbox" aria-expanded={open} onclick={() => (open = !open)}>
    <span class="l">{label}:</span> <b>{text}</b>
    <svg width="10" height="10" viewBox="0 0 16 16" aria-hidden="true"><path d="M4 6l4 4 4-4" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" /></svg>
  </button>
  {#if open}
    <div class="menu" role="listbox" aria-label={label}>
      {#each options as [v, t]}
        <button role="option" aria-selected={v === value} class:cur={v === value} onclick={() => { value = v; open = false; }}>
          <span>{t}</span>
          {#if v === value}<svg width="12" height="12" viewBox="0 0 16 16" aria-hidden="true"><path d="M3 8.5 6.5 12 13 4.5" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" /></svg>{/if}
        </button>
      {/each}
    </div>
  {/if}
</div>

<style>
  .sel { position: relative; }
  .pill { height: 32px; display: flex; align-items: center; gap: 5px; padding: 0 10px 0 12px; border-radius: 8px; border: 1px solid var(--line); background: var(--card); font-size: 12.5px; color: var(--ink-3); white-space: nowrap; transition: border-color 0.12s; }
  .pill b { color: var(--ink); font-weight: 600; }
  .pill svg { margin-left: 2px; color: var(--ink-4); }
  .pill:hover, .pill[aria-expanded="true"] { border-color: #cfcfcf; }
  .pill.set { border-color: var(--ink); }
  .menu { position: absolute; top: calc(100% + 6px); right: 0; min-width: 170px; z-index: 20; padding: 5px; border-radius: 10px; background: var(--card); border: 1px solid var(--line); box-shadow: 0 12px 32px -12px rgba(0, 0, 0, 0.3); animation: drop 0.12s ease-out; }
  .menu button { width: 100%; height: 32px; display: flex; align-items: center; justify-content: space-between; gap: 12px; padding: 0 10px; border: 0; border-radius: 6px; background: transparent; font-size: 13px; color: var(--ink-2); text-align: left; }
  .menu button:hover { background: var(--soft); color: var(--ink); }
  .menu button.cur { color: var(--ink); font-weight: 600; }
  @keyframes drop { from { opacity: 0; transform: translateY(-4px); } }
</style>
