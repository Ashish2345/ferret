<script>
  // Explorer, done better: a folder tree, folder sizes at a glance, Space to preview,
  // right-click for everything, drag to move (Ctrl+drag to copy), and Undo for every
  // move, copy and rename.
  import { onMount, untrack } from "svelte";
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import { api, fmtCount, fmtSize, fmtDate, isPhoto, thumb } from "./lib/api.js";
  import { openMenu, fileMenu, toast, undoable } from "./lib/ui.svelte.js";
  import FileIcon from "./FileIcon.svelte";
  import Thumb from "./Thumb.svelte";

  let { drives = [], start = null } = $props();

  let places = $state([]);
  let path = $state("");
  let listing = $state(null);
  let error = $state("");
  let backStack = $state([]);
  let fwdStack = $state([]);
  let sel = $state(new Set());
  let anchor = ""; // path of the last plainly picked item (an index goes stale when the list changes)
  const anchorAt = () => (anchor ? entries.findIndex((e) => e.path === anchor) : -1);
  let filter = $state("");
  let editingPath = $state(false);
  let pathText = $state("");
  let renaming = $state(null); // path being renamed inline
  let renameText = $state("");
  let bulk = $state(null); // { paths, mode, find, repl, base }
  let preview = $state(null); // { path, kind, src?, text? }
  let clip = $state(null); // { paths, cut }
  let lastBatch = $state(null);
  let dropHover = $state(false);
  let mainEl = $state();
  let view = $state(localStorage.getItem("ferret.folderView") || "list");
  let sort = $state(JSON.parse(localStorage.getItem("ferret.folderSort") || '{"by":"name","asc":true}'));
  let showHidden = $state(false);
  let tree = $state({}); // path -> { open, kids }

  $effect(() => localStorage.setItem("ferret.folderView", view));
  $effect(() => localStorage.setItem("ferret.folderSort", JSON.stringify(sort)));

  onMount(() => {
    api.places().then((p) => {
      places = p;
      if (!path) go(startPath() || p.find((x) => x.name === "Downloads")?.path || p[0]?.path || "C:\\", false);
    });
    let un;
    getCurrentWebview()
      .onDragDropEvent((e) => {
        const t = e.payload.type;
        if (t === "over" || t === "enter") dropHover = true;
        else if (t === "leave") dropHover = false;
        else if (t === "drop") {
          dropHover = false;
          dropIn(e.payload.paths);
        }
      })
      .then((f) => (un = f));
    const onFocus = () => path && load(true);
    window.addEventListener("focus", onFocus);
    return () => {
      un?.();
      window.removeEventListener("focus", onFocus);
    };
  });

  // start is a path or { path, at }; a new object means "go there", even if it is the same path.
  const startPath = () => (typeof start === "string" ? start : start?.path);
  $effect(() => {
    const p = startPath();
    untrack(() => {
      if (p && p !== path) go(p);
    });
  });

  let loadSeq = 0;
  async function load(keepSel = false) {
    const my = ++loadSeq;
    try {
      const l = await api.listDir(path, showHidden);
      if (my !== loadSeq) return; // an older, slower listing: the user has moved on
      listing = l;
      error = "";
      if (keepSel) sel = new Set([...sel].filter((p) => l.entries.some((e) => e.path === p)));
    } catch (e) {
      if (my !== loadSeq) return;
      error = String(e);
      listing = null;
    }
  }
  function go(p, push = true) {
    if (!p) return;
    if (push && path) {
      backStack = [...backStack, path];
      fwdStack = [];
    }
    path = p;
    sel = new Set();
    anchor = "";
    filter = "";
    load();
  }
  const goBack = () => backStack.length && (fwdStack = [path, ...fwdStack], (path = backStack.at(-1)), (backStack = backStack.slice(0, -1)), (sel = new Set()), load());
  const goFwd = () => fwdStack.length && (backStack = [...backStack, path], (path = fwdStack[0]), (fwdStack = fwdStack.slice(1)), (sel = new Set()), load());
  const goUp = () => listing?.parent && go(listing.parent);
  // Only the hidden-files switch reloads here; go/back/forward load themselves.
  $effect(() => {
    void showHidden;
    untrack(() => { if (path) load(true); });
  });

  const KIND = { image: ["jpg", "jpeg", "png", "gif", "webp", "heic", "bmp", "svg", "avif"], video: ["mp4", "mov", "mkv", "avi", "webm", "wmv"], doc: ["pdf", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "txt", "md", "csv"] };
  const typeOf = (e) => (e.dir ? "Folder" : e.ext ? e.ext.toUpperCase() + " file" : "File");
  // Sorted once per listing or sort change; typing in the filter only filters.
  const collator = new Intl.Collator(undefined, { numeric: true, sensitivity: "base" });
  const sorted = $derived.by(() => {
    if (!listing) return [];
    const l = listing.entries.slice();
    const k = sort.asc ? 1 : -1;
    const cmp = {
      name: (a, b) => collator.compare(a.name, b.name),
      size: (a, b) => (a.size ?? -1) - (b.size ?? -1),
      date: (a, b) => (a.modified ?? 0) - (b.modified ?? 0),
      type: (a, b) => collator.compare(a.ext, b.ext) || collator.compare(a.name, b.name),
    }[sort.by];
    l.sort((a, b) => (b.dir - a.dir) || k * cmp(a, b));
    return l;
  });
  const entries = $derived.by(() => {
    const f = filter.trim().toLowerCase();
    return f ? sorted.filter((e) => e.name.toLowerCase().includes(f)) : sorted;
  });
  const maxSize = $derived(entries.reduce((m, e) => Math.max(m, e.size ?? 0), 1));
  const cutSet = $derived(new Set(clip?.cut ? clip.paths : []));
  const selected = $derived(entries.filter((e) => sel.has(e.path)));
  const selBytes = $derived(selected.reduce((n, e) => n + (e.size ?? 0), 0));
  const crumbs = $derived.by(() => {
    const parts = path.replace(/\\+$/, "").split("\\");
    return parts.map((p, i) => ({ name: i === 0 ? p : p, path: i === 0 ? p + "\\" : parts.slice(0, i + 1).join("\\") }));
  });
  const setSort = (by) => (sort = sort.by === by ? { by, asc: !sort.asc } : { by, asc: by === "name" || by === "type" });

  // ---------- selection ----------
  function click(e, i, it) {
    if (e.shiftKey && anchorAt() >= 0) {
      const [a, b] = [Math.min(anchorAt(), i), Math.max(anchorAt(), i)];
      const s = e.ctrlKey ? new Set(sel) : new Set();
      for (let j = a; j <= b; j++) s.add(entries[j].path);
      sel = s;
    } else if (e.ctrlKey) {
      const s = new Set(sel);
      s.has(it.path) ? s.delete(it.path) : s.add(it.path);
      sel = s;
      anchor = entries[i]?.path ?? "";
    } else {
      sel = new Set([it.path]);
      anchor = entries[i]?.path ?? "";
    }
  }
  function activate(it) {
    if (it.dir) go(it.path);
    else api.open(it.path).catch((e) => toast(String(e)));
  }

  // ---------- actions ----------
  const changed = () => load(true);
  const done = (r, verb) => {
    lastBatch = r.batch || lastBatch;
    undoable(`${verb} ${fmtCount(r.done)} item${r.done === 1 ? "" : "s"}${r.failed ? ` · ${r.failed} skipped${r.error ? `: ${r.error}` : ""}` : ""}`, r.batch, changed);
    changed();
  };
  async function move(paths, dest, copy) {
    paths = paths.filter((p) => p !== dest);
    if (!paths.length) return;
    try {
      done(await api.transfer(paths, dest, copy), copy ? "Copied" : "Moved");
    } catch (e) {
      toast(String(e));
    }
  }
  function dropIn(paths) {
    if (!paths?.length || !path) return;
    const sameDrive = paths[0][0]?.toUpperCase() === path[0]?.toUpperCase();
    move(paths, path, !sameDrive);
  }
  async function newFolder() {
    try {
      const p = await api.newFolder(path);
      await load();
      sel = new Set([p]);
      startRename([p]);
    } catch (e) {
      toast(String(e));
    }
  }
  function startRename(paths) {
    if (paths.length > 1) {
      bulk = { paths, mode: "number", find: "", repl: "", base: commonBase(paths) };
      return;
    }
    const e = entries.find((x) => x.path === paths[0]);
    if (!e) return;
    renaming = e.path;
    renameText = e.name;
    setTimeout(() => {
      const inp = document.querySelector(".rn");
      if (!inp) return;
      inp.focus();
      const dot = e.dir ? -1 : e.name.lastIndexOf(".");
      inp.setSelectionRange(0, dot > 0 ? dot : e.name.length);
    }, 10);
  }
  async function commitRename() {
    const p = renaming;
    renaming = null;
    const e = entries.find((x) => x.path === p);
    if (!e || !renameText.trim() || renameText === e.name) return;
    try {
      const r = await api.renamePaths([p], [renameText.trim()]);
      if (r.error) toast(r.error);
      else done(r, "Renamed");
      sel = new Set([p.replace(/[^\\]+$/, renameText.trim())]);
    } catch (err) {
      toast(String(err));
    }
  }
  function commonBase(paths) {
    const names = paths.map((p) => p.split("\\").pop().replace(/\.[^.]+$/, ""));
    let b = names[0] || "";
    for (const n of names) while (b && !n.startsWith(b)) b = b.slice(0, -1);
    return b.replace(/[\s_\-(]+$/, "") || "Photo";
  }
  const bulkNames = $derived.by(() => {
    if (!bulk) return [];
    const width = String(bulk.paths.length).length;
    return bulk.paths.map((p, i) => {
      const name = p.split("\\").pop();
      const m = name.match(/^(.*?)(\.[^.]+)?$/);
      const ext = m[2] ?? "";
      if (bulk.mode === "number") return `${bulk.base.trim() || "File"} ${String(i + 1).padStart(width, "0")}${ext}`;
      return bulk.find ? name.split(bulk.find).join(bulk.repl) : name;
    });
  });
  async function commitBulk() {
    const b = bulk;
    bulk = null;
    try {
      done(await api.renamePaths(b.paths, bulkNames), "Renamed");
    } catch (e) {
      toast(String(e));
    }
  }
  async function recycle(paths) {
    if (!paths.length) return;
    try {
      const n = await api.recyclePaths(paths);
      toast(n ? `${n} moved to the Recycle Bin. Restore from there if you need them.` : "Already gone from the disk, so it's off the list now.");
      changed();
    } catch (e) {
      toast(String(e));
    }
  }
  async function undoLast() {
    if (!lastBatch) return;
    try {
      const n = await api.undoBatch(lastBatch);
      lastBatch = null;
      toast(`Put ${n} back`);
      changed();
    } catch (e) {
      toast(String(e));
    }
  }
  function paste() {
    if (!clip) return;
    move(clip.paths, path, !clip.cut);
    if (clip.cut) clip = null;
  }
  async function showPreview(e) {
    if (!e) return (preview = null);
    if (e.dir) return (preview = { path: e.path, e, kind: "dir" });
    const p = { path: e.path, e, kind: isPhoto(e.ext) && !KIND.video.includes(e.ext) ? "image" : "other" };
    preview = p;
    if (p.kind === "image") thumb(e.path, 1024).then((u) => preview?.path === e.path && (preview = { ...preview, src: u }));
    else if ((e.size ?? 0) < 4e6 && !KIND.video.includes(e.ext))
      api.peekText(e.path).then((t) => preview?.path === e.path && (preview = { ...preview, kind: "text", text: t }), () => thumb(e.path, 256).then((u) => preview?.path === e.path && (preview = { ...preview, src: u })));
    else thumb(e.path, 256).then((u) => preview?.path === e.path && (preview = { ...preview, src: u }));
  }

  function onKey(e) {
    const t = e.target;
    if (t.tagName === "INPUT" || t.tagName === "TEXTAREA" || bulk) return;
    if ((e.key === "Enter" || e.key === " ") && t.closest?.("button, a, select, [role=checkbox], [role=switch]")) return;
    const i = entries.findIndex((x) => x.path === [...sel].at(-1));
    const cols = view === "grid" ? Math.max(1, Math.floor((mainEl?.clientWidth ?? 800) / 148)) : 1;
    const moveSel = (d) => {
      const j = Math.max(0, Math.min(entries.length - 1, (i < 0 ? -d : i) + d));
      if (!entries[j]) return;
      if (e.shiftKey && anchorAt() >= 0) {
        const [a, b] = [Math.min(anchorAt(), j), Math.max(anchorAt(), j)];
        sel = new Set(entries.slice(a, b + 1).map((x) => x.path));
      } else {
        sel = new Set([entries[j].path]);
        anchor = entries[j]?.path ?? "";
      }
      mainEl?.querySelector(`[data-i="${j}"]`)?.scrollIntoView({ block: "nearest" });
      if (preview) showPreview(entries[j]);
    };
    const k = e.key;
    if (k === "Home" && entries.length) moveSel(-entries.length);
    else if (k === "End" && entries.length) moveSel(entries.length);
    else if (k === "Enter" && e.altKey && selected.length === 1) api.properties(selected[0].path).catch((x) => toast(String(x)));
    else if (e.ctrlKey && e.shiftKey && k.toLowerCase() === "i") { e.preventDefault(); sel = new Set(entries.filter((x) => !sel.has(x.path)).map((x) => x.path)); }
    else if (k === "ArrowDown") moveSel(cols);
    else if (k === "ArrowUp") moveSel(-cols);
    else if (k === "ArrowRight" && view === "grid" && !e.altKey) moveSel(1);
    else if (k === "ArrowLeft" && view === "grid" && !e.altKey) moveSel(-1);
    else if ((k === "ArrowLeft" && e.altKey) || k === "BrowserBack") goBack();
    else if ((k === "ArrowRight" && e.altKey) || k === "BrowserForward") goFwd();
    else if (k === "Backspace" || (k === "ArrowUp" && e.altKey)) goUp();
    else if (k === "Enter" && selected.length === 1) activate(selected[0]);
    else if (k === " ") showPreview(preview ? null : selected[0]);
    else if (k === "Escape") preview ? (preview = null) : (sel = new Set());
    else if (k === "F2" && selected.length) startRename(selected.map((x) => x.path));
    else if (k === "Delete" && selected.length) recycle(selected.map((x) => x.path));
    else if (k === "F5") load(true);
    else if (e.ctrlKey && k.toLowerCase() === "a") sel = new Set(entries.map((x) => x.path));
    else if (e.ctrlKey && e.shiftKey && k.toLowerCase() === "n") newFolder();
    else if (e.ctrlKey && e.shiftKey && k.toLowerCase() === "c" && selected.length) navigator.clipboard.writeText(selected.map((x) => x.path).join("\n")).then(() => toast("Path copied"));
    else if (e.ctrlKey && k.toLowerCase() === "c" && selected.length) (clip = { paths: selected.map((x) => x.path), cut: false }), toast(`${selected.length} copied · Ctrl+V in another folder`);
    else if (e.ctrlKey && k.toLowerCase() === "x" && selected.length) (clip = { paths: selected.map((x) => x.path), cut: true }), toast(`${selected.length} cut · Ctrl+V in another folder`);
    else if (e.ctrlKey && k.toLowerCase() === "v") paste();
    else if (e.ctrlKey && k.toLowerCase() === "z") undoLast();
    else return;
    e.preventDefault();
  }

  // ---------- drag to move ----------
  let drag = $state(null); // { paths, x, y, over, copy }
  let press = null;
  function down(e, it) {
    if (e.button !== 0 || renaming) return;
    press = { x: e.clientX, y: e.clientY, it };
  }
  function moveP(e) {
    if (!press && !drag) return;
    if (press && !drag) {
      if (Math.hypot(e.clientX - press.x, e.clientY - press.y) < 6) return;
      if (!sel.has(press.it.path)) sel = new Set([press.it.path]);
      drag = { paths: [...sel], x: e.clientX, y: e.clientY, over: null, copy: e.ctrlKey };
    }
    const t = document.elementFromPoint(e.clientX, e.clientY)?.closest("[data-drop]");
    const over = t?.dataset.drop ?? null;
    drag = { ...drag, x: e.clientX, y: e.clientY, over: over && !drag.paths.includes(over) ? over : null, copy: e.ctrlKey };
  }
  function up() {
    press = null;
    if (!drag) return;
    const d = drag;
    drag = null;
    if (d.over) move(d.paths, d.over, d.copy);
  }

  // ---------- tree ----------
  async function toggle(p) {
    const n = tree[p];
    if (n?.open) return (tree = { ...tree, [p]: { ...n, open: false } });
    tree = { ...tree, [p]: { open: true, kids: n?.kids ?? null } };
    if (!n?.kids) {
      try {
        const l = await api.listDir(p, false);
        tree = { ...tree, [p]: { open: true, kids: l.entries.filter((x) => x.dir).map((x) => ({ name: x.name, path: x.path })) } };
      } catch {
        tree = { ...tree, [p]: { open: true, kids: [] } };
      }
    }
  }
  const lower = (s) => s.toLowerCase().replace(/\\+$/, "");
  const isHere = (p) => lower(p) === lower(path);
  const bgMenu = (e) =>
    openMenu(e, [
      { label: "New folder", kbd: "Ctrl Shift N", run: newFolder },
      clip && { label: `Paste ${clip.paths.length} item${clip.paths.length > 1 ? "s" : ""}`, kbd: "Ctrl V", run: paste },
      lastBatch && { label: "Undo last change", kbd: "Ctrl Z", run: undoLast },
      "-",
      { label: "Select all", kbd: "Ctrl A", run: () => (sel = new Set(entries.map((x) => x.path))) },
      { label: showHidden ? "Hide hidden files" : "Show hidden files", run: () => (showHidden = !showHidden) },
      { label: "Refresh", kbd: "F5", run: () => load(true) },
      "-",
      { label: "Copy folder path", run: () => navigator.clipboard.writeText(path).then(() => toast("Path copied")) },
      { label: "Open in File Explorer", run: () => api.open(path) },
      { label: "Open in Terminal here", run: () => api.openTerminal(path).catch((e) => toast(String(e))) },
    ]);
  function pickOne(e, i, it) {
    e.stopPropagation();
    if (e.shiftKey && anchorAt() >= 0) return click({ shiftKey: true, ctrlKey: true }, i, it);
    const s = new Set(sel);
    s.has(it.path) ? s.delete(it.path) : s.add(it.path);
    sel = s;
    anchor = entries[i]?.path ?? "";
  }
  const allOn = $derived(entries.length > 0 && selected.length === entries.length);
  const toggleAll = (e) => { e.stopPropagation(); sel = allOn ? new Set() : new Set(entries.map((x) => x.path)); };
  function itemMenu(e, it, i) {
    if (!sel.has(it.path)) {
      sel = new Set([it.path]);
      anchor = entries[i]?.path ?? "";
    }
    const paths = selected.length ? selected.map((x) => x.path) : [it.path];
    openMenu(e, [
      ...fileMenu(paths, { inFolders: true, isDir: it.dir && paths.length === 1, enter: (p) => go(p), rename: startRename, changed }),
      "-",
      { label: paths.length > 1 ? "Cut" : "Cut", kbd: "Ctrl X", run: () => (clip = { paths, cut: true }) },
      { label: "Copy", kbd: "Ctrl C", run: () => (clip = { paths, cut: false }) },
      !it.dir && paths.length === 1 && { label: "Quick look", kbd: "Space", run: () => showPreview(it) },
    ]);
  }
  const placeIcon = {
    desktop: "M1.5 2.5h13v8.5h-13zM5.5 14h5M8 11v3",
    download: "M8 1.5v8M4.5 6 8 9.5 11.5 6M2 11v3h12v-3",
    doc: "M3.5 1.5h6l3 3v10h-9zM9.5 1.5v3h3",
    image: "M2 3h12v10H2zM2 10.5l3.5-3 3 2.5 2-1.5 3.5 3",
    video: "M1.5 4h9v8h-9zM10.5 7l4-2.5v7l-4-2.5",
    music: "M6 12V3l7-1.5V10.5M6 12a2 2 0 1 1-4 0 2 2 0 0 1 4 0zM13 10.5a2 2 0 1 1-4 0 2 2 0 0 1 4 0z",
  };
</script>

<svelte:window onkeydown={onKey} onpointermove={moveP} onpointerup={up} />

{#snippet node(n, depth)}
  <div class="tn" class:here={isHere(n.path)} class:target={drag?.over === n.path} data-drop={n.path} style="padding-left:{8 + depth * 14}px">
    <button class="tw" aria-label={tree[n.path]?.open ? "Collapse" : "Expand"} onclick={() => toggle(n.path)}>
      <svg width="10" height="10" viewBox="0 0 10 10" aria-hidden="true" style="transform:rotate({tree[n.path]?.open ? 90 : 0}deg)"><path d="M3.5 2 6.5 5 3.5 8" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" /></svg>
    </button>
    <button class="tl" onclick={() => go(n.path)} title={n.path}>{n.name}</button>
  </div>
  {#if tree[n.path]?.open}
    {#each tree[n.path].kids ?? [] as k (k.path)}{@render node(k, depth + 1)}{/each}
  {/if}
{/snippet}

<section class="fx" class:dragging={!!drag}>
  <aside class="tree">
    <div class="tg">Places</div>
    {#each places as p (p.path)}
      <div class="tn" class:here={isHere(p.path)} class:target={drag?.over === p.path} data-drop={p.path}>
        <button class="tl pl" onclick={() => go(p.path)}>
          <svg width="15" height="15" viewBox="0 0 16 16" aria-hidden="true"><path d={placeIcon[p.icon]} fill="none" stroke="currentColor" stroke-width="1.4" stroke-linejoin="round" stroke-linecap="round" /></svg>{p.name}
        </button>
      </div>
    {/each}
    <div class="tg">This PC</div>
    {#each drives as d (d.letter)}
      {@render node({ name: `${d.label || "Local disk"} (${d.letter})`, path: d.letter + "\\" }, 0)}
    {/each}
  </aside>

  <div class="pane">
    <div class="bar">
      <button class="iconbtn" disabled={!backStack.length} onclick={goBack} title="Back (Alt+Left)" aria-label="Back"><svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true"><path d="M10 3 5 8l5 5" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" /></svg></button>
      <button class="iconbtn" disabled={!fwdStack.length} onclick={goFwd} title="Forward (Alt+Right)" aria-label="Forward"><svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true"><path d="m6 3 5 5-5 5" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" /></svg></button>
      <button class="iconbtn" disabled={!listing?.parent} onclick={goUp} title="Up (Backspace)" aria-label="Up"><svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true"><path d="M8 13V3M3.5 7.5 8 3l4.5 4.5" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" /></svg></button>
      {#if editingPath}
        <!-- svelte-ignore a11y_autofocus -->
        <input class="crumbs edit" autofocus bind:value={pathText} onblur={() => (editingPath = false)} onkeydown={(e) => { if (e.key === "Enter") { editingPath = false; go(pathText.trim()); } if (e.key === "Escape") editingPath = false; }} />
      {:else}
        <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
        <div class="crumbs" onclick={(e) => { if (e.target === e.currentTarget) { pathText = path; editingPath = true; } }} title="Click to type a path">
          {#each crumbs as c, i (c.path)}
            {#if i}<span class="sl">›</span>{/if}
            <button class:target={drag?.over === c.path} data-drop={c.path} onclick={() => go(c.path)}>{c.name}</button>
          {/each}
        </div>
      {/if}
      <input class="filter" placeholder="Filter this folder" bind:value={filter} />
    </div>
    <div class="bar2">
      <button class="btn small" onclick={newFolder}>
        <svg width="14" height="14" viewBox="0 0 16 16" aria-hidden="true"><path d="M1.5 4.5v8.5h13V6h-6.5L6.5 3.5h-5zM8 8v4M6 10h4" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linejoin="round" stroke-linecap="round" /></svg>New folder
      </button>
      {#if clip}<button class="btn small" onclick={paste}>Paste {clip.paths.length}</button>{/if}
      {#if lastBatch}<button class="btn small" onclick={undoLast} title="Ctrl+Z">Undo</button>{/if}
      <span class="sp"></span>
      <span class="faint sm">Sort</span>
      {#each [["name", "Name"], ["date", "Date"], ["size", "Size"], ["type", "Type"]] as [k, l] (k)}
        <button class="seg" class:on={sort.by === k} onclick={() => setSort(k)}>{l}{#if sort.by === k}<span class="ar">{sort.asc ? "↑" : "↓"}</span>{/if}</button>
      {/each}
      <span class="div"></span>
      <button class="seg" class:on={view === "list"} onclick={() => (view = "list")} aria-label="List view" title="List"><svg width="14" height="14" viewBox="0 0 16 16" aria-hidden="true"><path d="M2 4h12M2 8h12M2 12h12" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" /></svg></button>
      <button class="seg" class:on={view === "grid"} onclick={() => (view = "grid")} aria-label="Grid view" title="Grid"><svg width="14" height="14" viewBox="0 0 16 16" aria-hidden="true"><path d="M2 2h5v5H2zM9 2h5v5H9zM2 9h5v5H2zM9 9h5v5H9z" fill="none" stroke="currentColor" stroke-width="1.4" /></svg></button>
    </div>

    <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
    <div class="main" class:picking={selected.length > 0} class:drop={dropHover} bind:this={mainEl} oncontextmenu={bgMenu} onclick={(e) => { if (e.target === e.currentTarget || e.target.classList.contains("grid") || e.target.classList.contains("rows")) sel = new Set(); }}>
      {#if error}
        <div class="msg"><b>{error}</b><button class="btn small" onclick={goUp}>Go up</button></div>
      {:else if listing && !entries.length}
        <div class="msg"><b>{filter ? `Nothing here matches “${filter}”` : "This folder is empty"}</b><span class="faint">Drop files here from File Explorer, or right-click for a new folder.</span></div>
      {:else if view === "list"}
        <div class="thead">
          <span class="c-name"><button class="chk" class:on={allOn} role="checkbox" aria-checked={allOn} aria-label="Select all" onpointerdown={(e) => e.stopPropagation()} ondblclick={(e) => e.stopPropagation()} onclick={toggleAll}><svg width="12" height="12" viewBox="0 0 16 16" aria-hidden="true"><path d="M3.5 8.5 6.5 11.5 12.5 4.5" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" /></svg></button><button onclick={() => setSort("name")}>Name</button></span>
          <button class="c-date" onclick={() => setSort("date")}>Changed</button>
          <button class="c-type" onclick={() => setSort("type")}>Type</button>
          <button class="c-size" onclick={() => setSort("size")}>Size</button>
        </div>
        <div class="rows">
          {#each entries as it, i (it.path)}
            <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
            <div class="row" data-i={i} data-drop={it.dir ? it.path : undefined} class:sel={sel.has(it.path)} class:target={drag?.over === it.path} class:cut={cutSet.has(it.path)} class:hid={it.hidden}
              onpointerdown={(e) => down(e, it)} onclick={(e) => click(e, i, it)} ondblclick={() => activate(it)} oncontextmenu={(e) => itemMenu(e, it, i)} title={it.path}>
              <span class="c-name">
                <button class="chk" class:on={sel.has(it.path)} role="checkbox" aria-checked={sel.has(it.path)} aria-label="Select {it.name}" onpointerdown={(e) => e.stopPropagation()} ondblclick={(e) => e.stopPropagation()} onclick={(e) => pickOne(e, i, it)}><svg width="12" height="12" viewBox="0 0 16 16" aria-hidden="true"><path d="M3.5 8.5 6.5 11.5 12.5 4.5" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" /></svg></button>
                {#if it.dir}
                  <svg class="fold" width="22" height="22" viewBox="0 0 24 24" aria-hidden="true"><path d="M2.5 6.5a2 2 0 0 1 2-2h4.6l2 2.2h8.4a2 2 0 0 1 2 2v9.8a2 2 0 0 1-2 2h-15a2 2 0 0 1-2-2z" /></svg>
                {:else}
                  <FileIcon path={it.path} ext={it.ext} size={22} px={48} />
                {/if}
                {#if renaming === it.path}
                  <!-- svelte-ignore a11y_autofocus -->
                  <input class="rn" bind:value={renameText} onclick={(e) => e.stopPropagation()} onblur={commitRename} onkeydown={(e) => { e.stopPropagation(); if (e.key === "Enter") e.currentTarget.blur(); if (e.key === "Escape") renaming = null; }} />
                {:else}
                  <span class="ellipsis">{it.name}</span>
                {/if}
              </span>
              <span class="c-date faint">{it.modified ? fmtDate(it.modified) : ""}</span>
              <span class="c-type faint ellipsis">{typeOf(it)}</span>
              <span class="c-size num">
                {#if it.size != null}
                  {#if it.dir}<span class="szbar"><span style="width:{Math.max(2, (it.size / maxSize) * 100)}%"></span></span>{/if}
                  {it.dir && it.size === 0 ? "" : fmtSize(it.size)}
                {/if}
              </span>
            </div>
          {/each}
        </div>
      {:else}
        <div class="grid">
          {#each entries as it, i (it.path)}
            <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
            <div class="tile" data-i={i} data-drop={it.dir ? it.path : undefined} class:sel={sel.has(it.path)} class:target={drag?.over === it.path} class:cut={cutSet.has(it.path)}
              onpointerdown={(e) => down(e, it)} onclick={(e) => click(e, i, it)} ondblclick={() => activate(it)} oncontextmenu={(e) => itemMenu(e, it, i)} title={it.path}>
              <span class="cover">
                <span class="tchk"><button class="chk" class:on={sel.has(it.path)} role="checkbox" aria-checked={sel.has(it.path)} aria-label="Select {it.name}" onpointerdown={(e) => e.stopPropagation()} ondblclick={(e) => e.stopPropagation()} onclick={(e) => pickOne(e, i, it)}><svg width="12" height="12" viewBox="0 0 16 16" aria-hidden="true"><path d="M3.5 8.5 6.5 11.5 12.5 4.5" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" /></svg></button></span>
                {#if it.dir}
                  <svg class="fold big" width="56" height="56" viewBox="0 0 24 24" aria-hidden="true"><path d="M2.5 6.5a2 2 0 0 1 2-2h4.6l2 2.2h8.4a2 2 0 0 1 2 2v9.8a2 2 0 0 1-2 2h-15a2 2 0 0 1-2-2z" /></svg>
                {:else}
                  <Thumb path={it.path} ext={it.ext} px={256} icon={40} />
                {/if}
              </span>
              {#if renaming === it.path}
                <!-- svelte-ignore a11y_autofocus -->
                <input class="rn" bind:value={renameText} onclick={(e) => e.stopPropagation()} onblur={commitRename} onkeydown={(e) => { e.stopPropagation(); if (e.key === "Enter") e.currentTarget.blur(); if (e.key === "Escape") renaming = null; }} />
              {:else}
                <span class="tname">{it.name}</span>
              {/if}
              <span class="tsub faint num">{it.dir ? (it.size ? fmtSize(it.size) : "") : fmtSize(it.size)}</span>
            </div>
          {/each}
        </div>
      {/if}
      {#if dropHover}<div class="dropnote">Drop to add them here</div>{/if}
    </div>
    {#if selected.length && !renaming}
      {@const paths = selected.map((x) => x.path)}
      <div class="selbar" role="toolbar" aria-label="Selected items">
        <b class="num">{fmtCount(selected.length)} selected</b>
        {#if selected.length === 1}<button onclick={() => activate(selected[0])}>Open</button>{/if}
        <button onclick={() => { clip = { paths, cut: true }; toast(`${paths.length} cut · Ctrl+V in another folder`); }}>Cut</button>
        <button onclick={() => { clip = { paths, cut: false }; toast(`${paths.length} copied · Ctrl+V in another folder`); }}>Copy</button>
        <button onclick={() => startRename(paths)}>Rename</button>
        <button class="danger" onclick={() => recycle(paths)}>Delete</button>
        <button onclick={(e) => itemMenu(e, selected[0], entries.indexOf(selected[0]))}>More…</button>
        <button class="x" aria-label="Clear selection" title="Clear selection (Esc)" onclick={() => (sel = new Set())}>✕</button>
      </div>
    {/if}

    <div class="foot faint">
      <span class="num">{fmtCount(entries.length)} item{entries.length === 1 ? "" : "s"}</span>
      {#if selected.length}<span class="num">· {fmtCount(selected.length)} selected{selBytes ? ` · ${fmtSize(selBytes)}` : ""}</span>{/if}
      {#if listing && !listing.indexed}<span class="sp"></span><span>Folder sizes show once Ferret indexes this place</span>{/if}
      <span class="sp"></span>
      <span class="keys">Ctrl/Shift+click to pick · Space preview · F2 rename · Drag to move, Ctrl+drag to copy</span>
    </div>
  </div>
</section>

{#if drag}
  <div class="ghost" style="left:{drag.x + 14}px;top:{drag.y + 10}px">
    {drag.copy ? "Copy" : "Move"} {drag.paths.length} item{drag.paths.length > 1 ? "s" : ""}{#if drag.over} to <b>{drag.over.replace(/\\+$/, "").split("\\").pop()}</b>{/if}
  </div>
{/if}

{#if preview}
  <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
  <div class="pv" onclick={() => (preview = null)}>
    <div class="pvc" onclick={(e) => e.stopPropagation()}>
      <div class="pvh"><b class="ellipsis">{preview.e.name}</b><span class="faint num">{preview.e.size != null ? fmtSize(preview.e.size) : ""}{preview.e.modified ? ` · ${fmtDate(preview.e.modified)}` : ""}</span>
        <button class="btn small" onclick={() => api.open(preview.path)}>Open</button></div>
      <div class="pvb">
        {#if preview.kind === "image" && preview.src}<img src={preview.src} alt="" />
        {:else if preview.kind === "text"}<pre>{preview.text}</pre>
        {:else if preview.src}<img class="ic" src={preview.src} alt="" />
        {:else}<span class="faint">Loading…</span>{/if}
      </div>
      <div class="pvf faint">↑ ↓ next file · Space or Esc to close</div>
    </div>
  </div>
{/if}

{#if bulk}
  <div class="pv">
    <div class="pvc bulk">
      <div class="pvh"><b>Rename {bulk.paths.length} items</b></div>
      <div class="bm">
        <button class="seg" class:on={bulk.mode === "number"} onclick={() => (bulk.mode = "number")}>Name and number</button>
        <button class="seg" class:on={bulk.mode === "replace"} onclick={() => (bulk.mode = "replace")}>Replace text</button>
      </div>
      {#if bulk.mode === "number"}
        <label class="fl">New name<input bind:value={bulk.base} /></label>
      {:else}
        <div class="two"><label class="fl">Find<input bind:value={bulk.find} placeholder="IMG_" /></label><label class="fl">Replace with<input bind:value={bulk.repl} placeholder="Goa " /></label></div>
      {/if}
      <div class="prev">
        {#each bulk.paths.slice(0, 50) as p, i (p)}
          <div><span class="faint ellipsis">{p.split("\\").pop()}</span><span>→</span><b class="ellipsis">{bulkNames[i]}</b></div>
        {/each}
      </div>
      <div class="acts"><button class="btn small" onclick={() => (bulk = null)}>Cancel</button><button class="btn small primary" onclick={commitBulk}>Rename {bulk.paths.length}</button></div>
    </div>
  </div>
{/if}

<style>
  .fx { flex: 1; min-width: 0; display: flex; min-height: 0; }
  .fx.dragging { cursor: grabbing; }
  .tree { width: 220px; flex-shrink: 0; overflow-y: auto; padding: 14px 8px; border-right: 1px solid var(--line); }
  .tg { padding: 10px 10px 4px; font-size: 11.5px; font-weight: 600; color: var(--ink-3); }
  .tn { display: flex; align-items: center; border-radius: 8px; min-height: 30px; }
  .tn:hover { background: var(--hover); }
  .tn.here { background: var(--sel); }
  .tn.target, .crumbs button.target { background: var(--solid); color: var(--on-solid); }
  .tw { width: 18px; height: 24px; border: 0; background: none; color: var(--ink-3); padding: 0; display: grid; place-items: center; }
  .tw svg { transition: transform 0.12s; }
  .tl { flex: 1; min-width: 0; height: 30px; border: 0; background: none; font: inherit; font-size: 13px; color: inherit; text-align: left; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; padding: 0 6px 0 2px; }
  .tl.pl { display: flex; align-items: center; gap: 9px; padding-left: 10px; }

  .pane { position: relative; flex: 1; min-width: 0; display: flex; flex-direction: column; }
  .thead .c-name { gap: 10px; }
  .tchk { position: absolute; top: 7px; left: 7px; z-index: 1; display: flex; }
  .bar { display: flex; align-items: center; gap: 4px; padding: 12px 16px 6px; }
  .crumbs { flex: 1; min-width: 0; height: 34px; display: flex; align-items: center; gap: 2px; padding: 0 6px; border: 1px solid var(--line); border-radius: 9px; background: var(--card); overflow: hidden; cursor: text; }
  .crumbs button { border: 0; background: none; font: inherit; font-size: 13px; padding: 4px 6px; border-radius: 6px; color: var(--ink-2); white-space: nowrap; }
  .crumbs button:last-of-type { color: var(--ink); font-weight: 600; }
  .crumbs button:hover { background: var(--hover); }
  .crumbs.edit { font: inherit; font-size: 13px; padding: 0 10px; outline: none; }
  .sl { color: var(--ink-4); }
  .filter { width: 190px; height: 34px; border: 1px solid var(--line); border-radius: 9px; padding: 0 10px; font: inherit; font-size: 13px; background: var(--card); }
  .bar2 { display: flex; align-items: center; gap: 6px; padding: 4px 16px 10px; }
  .bar2 .btn { gap: 6px; display: inline-flex; align-items: center; }
  .sp { flex: 1; }
  .sm { font-size: 12px; margin-right: 2px; }
  .seg { height: 28px; padding: 0 9px; border: 0; border-radius: 7px; background: none; font: inherit; font-size: 12.5px; color: var(--ink-2); display: inline-flex; align-items: center; gap: 3px; }
  .seg:hover { background: var(--hover); }
  .seg.on { background: var(--sel); color: var(--ink); font-weight: 500; }
  .ar { font-size: 11px; }
  .div { width: 1px; height: 18px; background: var(--line); margin: 0 4px; }

  .main { flex: 1; min-height: 0; overflow-y: auto; padding: 0 12px 12px; position: relative; }
  .main.drop { outline: 2px dashed var(--ink); outline-offset: -8px; border-radius: 14px; }
  .dropnote { position: sticky; bottom: 10px; margin: 0 auto; width: max-content; background: var(--ink); color: var(--on-solid); padding: 8px 14px; border-radius: 10px; font-size: 13px; }
  .thead { position: sticky; top: 0; z-index: 1; display: grid; grid-template-columns: minmax(0, 1fr) 140px 110px 130px; padding: 0 10px; background: var(--bg); border-bottom: 1px solid var(--line-2); }
  .thead button { height: 30px; border: 0; background: none; font: inherit; font-size: 12px; color: var(--ink-3); text-align: left; padding: 0; }
  .thead .c-size { text-align: right; }
  .row { display: grid; grid-template-columns: minmax(0, 1fr) 140px 110px 130px; align-items: center; height: 38px; padding: 0 10px; border-radius: 8px; font-size: 13px; cursor: default; }
  .row:hover { background: var(--hover); }
  .row.sel, .tile.sel { background: var(--sel); box-shadow: inset 0 0 0 1px var(--sel-line); }
  .row.target, .tile.target { background: var(--solid); color: var(--on-solid); }
  .row.target .faint, .tile.target .faint { color: #ddd; }
  .row.cut, .tile.cut { opacity: 0.5; }
  .row.hid { opacity: 0.6; }
  .c-name { display: flex; align-items: center; gap: 10px; min-width: 0; }
  .c-date, .c-type { font-size: 12.5px; }
  .c-size { text-align: right; display: flex; align-items: center; justify-content: flex-end; gap: 8px; font-size: 12.5px; }
  .szbar { width: 48px; height: 4px; border-radius: 9px; background: var(--line-2); overflow: hidden; }
  .szbar span { display: block; height: 100%; background: #a3a3a3; }
  .fold { flex-shrink: 0; fill: #e4c46b; stroke: #c9a443; stroke-width: 0.8; }
  .rn { flex: 1; min-width: 0; height: 26px; border: 1px solid var(--ink); border-radius: 6px; padding: 0 6px; font: inherit; font-size: 13px; outline: none; }
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(136px, 1fr)); gap: 8px; padding-top: 4px; }
  .tile { display: flex; flex-direction: column; gap: 4px; padding: 8px; border-radius: 12px; cursor: default; min-width: 0; }
  .tile:hover { background: var(--hover); }
  .cover { position: relative; height: 96px; border-radius: 9px; overflow: hidden; background: var(--soft); display: grid; place-items: center; }
  .tname { font-size: 12.5px; line-height: 1.3; overflow: hidden; display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; word-break: break-word; }
  .tsub { font-size: 11.5px; }
  .tile .rn { flex: none; }
  .msg { display: flex; flex-direction: column; align-items: flex-start; gap: 8px; padding: 40px 12px; font-size: 13px; }
  .foot { display: flex; align-items: center; gap: 8px; padding: 8px 18px; border-top: 1px solid var(--line-2); font-size: 12px; }
  .keys { color: var(--ink-4); }
  .ghost { position: fixed; z-index: 95; pointer-events: none; background: var(--ink); color: var(--on-solid); padding: 7px 12px; border-radius: 9px; font-size: 12.5px; box-shadow: var(--shadow-pop); }

  .pv { position: fixed; inset: 0; z-index: 80; background: rgba(0, 0, 0, 0.35); display: grid; place-items: center; animation: fade 0.12s; }
  @keyframes fade { from { opacity: 0; } }
  .pvc { width: min(880px, 86vw); max-height: 86vh; display: flex; flex-direction: column; background: var(--card); border-radius: 16px; box-shadow: var(--shadow-pop); overflow: hidden; }
  .pvh { display: flex; align-items: center; gap: 12px; padding: 12px 16px; border-bottom: 1px solid var(--line-2); font-size: 13px; }
  .pvh b { flex: 1; min-width: 0; font-weight: 600; }
  .pvb { flex: 1; min-height: 240px; display: grid; place-items: center; overflow: auto; background: var(--soft2); }
  .pvb img { max-width: 100%; max-height: 70vh; object-fit: contain; }
  .pvb img.ic { width: 128px; height: 128px; }
  .pvb pre { align-self: start; justify-self: stretch; margin: 0; padding: 16px; font: 12.5px/1.5 ui-monospace, Consolas, monospace; white-space: pre-wrap; word-break: break-word; user-select: text; }
  .pvf { padding: 8px 16px; font-size: 12px; border-top: 1px solid var(--line-2); }
  .bulk { width: min(620px, 90vw); padding-bottom: 14px; }
  .bm { display: flex; gap: 4px; padding: 12px 16px 4px; }
  .fl { display: flex; flex-direction: column; gap: 4px; padding: 8px 16px 0; font-size: 12px; color: var(--ink-3); flex: 1; }
  .fl input { height: 34px; border: 1px solid var(--line); border-radius: 8px; padding: 0 10px; font: inherit; font-size: 13px; color: var(--ink); }
  .two { display: flex; }
  .prev { margin: 12px 16px 0; max-height: 260px; overflow-y: auto; border: 1px solid var(--line-2); border-radius: 10px; padding: 6px 10px; font-size: 12.5px; }
  .prev div { display: grid; grid-template-columns: 1fr 20px 1fr; gap: 6px; padding: 4px 0; }
  .prev b { font-weight: 500; }
  .acts { display: flex; justify-content: flex-end; gap: 8px; padding: 14px 16px 0; }
</style>
