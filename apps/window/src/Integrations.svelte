<script>
  // How Ferret fits into Windows: each row is a switch that takes effect right away.
  import { api } from "./lib/api.js";
  import { toast } from "./lib/ui.svelte.js";

  let { compact = false } = $props();

  let state = $state(null);
  let busy = $state(null);
  api.integrations().then((s) => (state = s), () => (state = {})); // switches show off rather than stuck

  const ROWS = [
    { id: "autostart", title: "Start with Windows", sub: "Waits quietly in the tray, so quick search works from the moment you sign in.", tip: true,
      icon: "M8 1.5v6M4.2 4a5.5 5.5 0 1 0 7.6 0" },
    { id: "explorer_menu", title: "“Open in Ferret” in File Explorer", sub: "Right-click any folder or drive in File Explorer to open it here.", tip: true,
      icon: "M2 3h12v10H2zM5 6.5h6M5 9h4" },
    { id: "desktop", title: "Desktop shortcut", sub: "A Ferret icon on your desktop.",
      icon: "M1.5 2.5h13v8.5h-13zM5.5 14h5M8 11v3" },
    { id: "start_menu", title: "Start menu", sub: "Find Ferret by pressing the Windows key and typing its name.",
      icon: "M2 2h5v5H2zM9 2h5v5H9zM2 9h5v5H2zM9 9h5v5H9z" },
  ];

  async function flip(id) {
    busy = id;
    const on = !state[id];
    try {
      state = await api.setIntegration(id, on);
      const r = ROWS.find((x) => x.id === id);
      toast(`${r.title}: ${on ? "on" : "off"}`);
    } catch (e) {
      toast(String(e));
    } finally {
      busy = null;
    }
  }
</script>

<div class="ig" class:compact>
  {#each ROWS as r (r.id)}
    <button class="it" role="switch" aria-checked={!!state?.[r.id]} disabled={!state || busy === r.id} onclick={() => flip(r.id)}>
      <span class="ic"><svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true"><path d={r.icon} fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" /></svg></span>
      <span class="tx">
        <b>{r.title}{#if r.tip && !state?.[r.id]}<span class="tag">Recommended</span>{/if}</b>
        <small>{r.sub}</small>
      </span>
      <span class="sw" class:on={state?.[r.id]}><i></i></span>
    </button>
  {/each}
</div>

<style>
  .ig { display: flex; flex-direction: column; border: 1px solid var(--line); border-radius: 14px; background: var(--card); overflow: hidden; }
  .it { display: flex; align-items: center; gap: 14px; padding: 14px 16px; border: 0; border-bottom: 1px solid var(--line-2); background: none; font: inherit; color: inherit; text-align: left; cursor: pointer; }
  .it:last-child { border-bottom: 0; }
  .it:hover:not(:disabled) { background: var(--hover); }
  .it:disabled { cursor: default; }
  .ic { width: 34px; height: 34px; flex-shrink: 0; border-radius: 9px; background: var(--soft); display: grid; place-items: center; color: var(--ink-2); }
  .tx { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 2px; }
  .tx b { font-size: 13.5px; font-weight: 600; display: flex; align-items: center; gap: 8px; }
  .tx small { font-size: 12.5px; color: var(--ink-3); line-height: 1.4; }
  .compact .tx small { font-size: 12px; }
  .tag { font-size: 11px; font-weight: 500; padding: 1px 7px; border-radius: 999px; background: var(--soft); color: var(--ink-2); }
  .sw { width: 36px; height: 20px; flex-shrink: 0; border-radius: 999px; background: var(--line-strong); position: relative; transition: background 0.15s; }
  .sw i { position: absolute; top: 2px; left: 2px; width: 16px; height: 16px; border-radius: 50%; background: #fff; box-shadow: 0 1px 2px rgba(0, 0, 0, 0.2); transition: transform 0.15s; }
  .sw.on { background: var(--solid); }
  .sw.on i { transform: translateX(16px); }
</style>
