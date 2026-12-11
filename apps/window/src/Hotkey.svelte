<script>
  // Shows the quick-search keys and lets the user pick other ones, from a short list
  // or by pressing their own. Ferret checks Windows will give it the keys first.
  import { api } from "./lib/api.js";
  import { ui, toast } from "./lib/ui.svelte.js";

  let { size = "sm", editable = false } = $props();
  let open = $state(false);
  let recording = $state(false);
  let err = $state("");
  const PRESETS = ["Alt+Shift+Space", "Ctrl+Shift+Space", "Ctrl+Alt+F", "Alt+Shift+F", "Ctrl+Alt+Space"];
  const NOTE = { "Ctrl+Alt+Space": "Claude uses this one", "Ctrl+Shift+Space": "Some editors use it inside the app", "Alt+Shift+F": "VS Code uses it to format code" };

  async function pick(keys) {
    err = "";
    try {
      ui.hotkey = await api.setHotkey(keys);
      toast(`Quick search is now ${ui.hotkey.replaceAll("+", " + ")}`);
      open = false;
      recording = false;
    } catch (e) {
      err = String(e);
    }
  }
  function record(e) {
    e.preventDefault();
    e.stopPropagation();
    if (e.key === "Escape") return (recording = false);
    if (["Control", "Shift", "Alt", "Meta"].includes(e.key)) return;
    const mods = [e.ctrlKey && "Ctrl", e.altKey && "Alt", e.shiftKey && "Shift"].filter(Boolean);
    if (!mods.length) return (err = "Add Ctrl, Alt or Shift so it doesn’t get in the way of typing.");
    const k = e.code.replace(/^Key/, "").replace(/^Digit/, "");
    pick([...mods, k].join("+"));
  }
</script>

<span class="hk">
  <span class="keys {size}">
    {#each ui.hotkey.split("+") as k, i (i)}{#if i}<span class="plus">+</span>{/if}<span class="kc">{k}</span>{/each}
  </span>
  {#if editable}
    <button class="btn small" onclick={() => { open = !open; err = ""; recording = false; }}>{open ? "Done" : "Change"}</button>
  {/if}
</span>
{#if open}
  <div class="pick">
    {#each PRESETS as p (p)}
      <button class="opt" class:on={p === ui.hotkey} onclick={() => pick(p)}>
        <span class="keys sm">{#each p.split("+") as k, i (i)}{#if i}<span class="plus">+</span>{/if}<span class="kc">{k}</span>{/each}</span>
        {#if NOTE[p]}<small>{NOTE[p]}</small>{/if}
        {#if p === ui.hotkey}<b>In use</b>{/if}
      </button>
    {/each}
    <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
    <div class="rec" class:on={recording} tabindex="0" role="button" onclick={(e) => { recording = true; e.currentTarget.focus(); }} onkeydown={(e) => recording ? record(e) : e.key === "Enter" && (recording = true)} onblur={() => (recording = false)}>
      {recording ? "Press the keys you want…" : "Or press your own keys"}
    </div>
    {#if err}<p class="err">{err}</p>{/if}
  </div>
{/if}

<style>
  .hk { display: inline-flex; align-items: center; gap: 12px; }
  .keys { display: inline-flex; align-items: center; gap: 4px; }
  .keys.sm .kc { height: 26px; min-width: 30px; font-size: 12px; padding: 0 8px; }
  .keys.lg .kc { height: 44px; min-width: 52px; font-size: 16px; padding: 0 14px; }
  .plus { font-size: 12px; color: var(--ink-4); }
  .pick { margin-top: 12px; display: flex; flex-direction: column; gap: 6px; max-width: 440px; }
  .opt { display: flex; align-items: center; gap: 12px; padding: 8px 10px; border: 1px solid var(--line); border-radius: 10px; background: var(--card); text-align: left; }
  .opt:hover { border-color: var(--line-strong); }
  .opt.on { border-color: var(--ink); }
  .opt small { color: var(--ink-3); font-size: 12px; }
  .opt b { margin-left: auto; font-size: 12px; font-weight: 600; }
  .rec { padding: 10px; border: 1.5px dashed var(--line-strong); border-radius: 10px; text-align: center; font-size: 13px; color: var(--ink-2); cursor: pointer; outline: none; }
  .rec.on { border-color: var(--ink); color: var(--ink); background: var(--soft); }
  .err { margin: 2px 0 0; font-size: 12.5px; color: var(--danger); }
</style>
