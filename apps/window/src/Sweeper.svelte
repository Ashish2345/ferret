<script>
  // A field of tiny file tiles. While looking, a picker hops around and marks
  // tiles; while cleaning, marked tiles fly into the bin. The mouse pushes tiles
  // around, and clicking a marked tile flicks it into the bin.
  import { onMount } from "svelte";

  /** mode: "scan" | "clean" | "idle"; share: 0..1 of tiles to mark when found. */
  let { mode = "idle", share = 0.3, height = 132 } = $props();

  let canvas;
  let wrap;
  let wake = () => {}; // restart the frame loop after it went to sleep
  $effect(() => { void mode; wake(); });

  const S = 6; // tile size
  const G = 3; // gap
  const BIN_W = 86;

  onMount(() => {
    const ctx = canvas.getContext("2d");
    let w = 0, h = 0, dpr = 1;
    let tiles = [];
    let flying = [];
    let cols = 0, rows = 0;
    let picker = { x: 0, y: 0, tx: 0, ty: 0, pause: 0 };
    let mouse = { x: -999, y: -999, in: false };
    let lid = 0, lidV = 0, binPulse = 0, eaten = 0;
    let raf, last = performance.now();
    const css = getComputedStyle(document.documentElement);
    const ink = css.getPropertyValue("--ink").trim() || "#171717";
    const tints = ["#d4d4d4", "#e0e0e0", "#cacaca", "#dadada"];
    const hot = ["#171717", "#3f3f46", "#52525b"];

    function layout() {
      const r = wrap.getBoundingClientRect();
      dpr = window.devicePixelRatio || 1;
      w = r.width; h = height;
      canvas.width = w * dpr; canvas.height = h * dpr;
      canvas.style.width = w + "px"; canvas.style.height = h + "px";
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      cols = Math.max(1, Math.floor((w - BIN_W - 8) / (S + G)));
      rows = Math.max(1, Math.floor((h - 4) / (S + G)));
      const old = tiles;
      tiles = [];
      for (let r2 = 0; r2 < rows; r2++)
        for (let c = 0; c < cols; c++) {
          const prev = old[r2 * cols + c];
          tiles.push({
            bx: c * (S + G) + 2, by: r2 * (S + G) + 2, dx: 0, dy: 0, vx: 0, vy: 0,
            tint: tints[(Math.random() * tints.length) | 0],
            marked: prev?.marked ?? (mode === "idle" && Math.random() < share * 0.8),
            gone: prev?.gone ?? false, flash: 0,
          });
        }
      pickTarget();
      picker.x = picker.tx; picker.y = picker.ty;
    }

    function pickTarget() {
      const t = tiles[(Math.random() * tiles.length) | 0];
      if (!t) return;
      picker.tx = t.bx + S / 2; picker.ty = t.by + S / 2;
    }

    const bin = () => ({ x: w - BIN_W / 2 - 6, y: h - 34 });

    function launch(t, fast = 1) {
      t.marked = false; t.gone = true;
      const b = bin();
      const sx = t.bx + t.dx, sy = t.by + t.dy;
      flying.push({
        sx, sy, ex: b.x + (Math.random() - 0.5) * 18, ey: b.y - 6,
        cx: (sx + b.x) / 2 + (Math.random() - 0.5) * 60, cy: Math.min(sy, b.y) - 40 - Math.random() * 50,
        t: 0, dur: (520 + Math.random() * 380) / fast, rot: Math.random() * 6, spin: (Math.random() - 0.5) * 14,
        color: hot[(Math.random() * hot.length) | 0],
      });
    }

    function step(now) {
      const dt = Math.min(48, now - last); last = now;
      const live = tiles.filter((t) => !t.gone);

      // Scan: the picker hops and marks tiles around where it lands.
      if (mode === "scan") {
        picker.x += (picker.tx - picker.x) * Math.min(1, dt / 90);
        picker.y += (picker.ty - picker.y) * Math.min(1, dt / 90);
        if (Math.hypot(picker.tx - picker.x, picker.ty - picker.y) < 2) {
          picker.pause -= dt;
          if (picker.pause <= 0) {
            const marked = tiles.filter((t) => t.marked).length;
            const want = tiles.length * share;
            for (const t of tiles) {
              const d = Math.hypot(t.bx - picker.x, t.by - picker.y);
              if (d < 26) {
                t.flash = 1;
                if (!t.gone && marked < want && Math.random() < 0.45) t.marked = true;
              }
            }
            picker.pause = 140 + Math.random() * 160;
            pickTarget();
          }
        }
      }

      // Clean: marked tiles take off a few at a time; top up so it keeps going.
      if (mode === "clean") {
        let marked = live.filter((t) => t.marked);
        if (!marked.length) {
          for (const t of tiles) { if (Math.random() < 0.25) { t.gone = false; t.marked = true; } }
          marked = tiles.filter((t) => t.marked);
        }
        const n = Math.max(1, Math.round(dt / 16 * 2.2));
        for (let i = 0; i < n && marked.length; i++) launch(marked.splice((Math.random() * marked.length) | 0, 1)[0]);
      }

      // Springs and the mouse pushing tiles away.
      for (const t of tiles) {
        if (t.gone) continue;
        const x = t.bx + t.dx, y = t.by + t.dy;
        if (mouse.in) {
          const ddx = x - mouse.x, ddy = y - mouse.y, d = Math.hypot(ddx, ddy);
          if (d < 42 && d > 0.1) {
            const f = (42 - d) / 42 * 0.9;
            t.vx += (ddx / d) * f; t.vy += (ddy / d) * f;
          }
        }
        t.vx += -t.dx * 0.08; t.vy += -t.dy * 0.08;
        t.vx *= 0.82; t.vy *= 0.82;
        t.dx += t.vx; t.dy += t.vy;
        t.flash = Math.max(0, t.flash - dt / 380);
      }

      // Flight along a curve, landing in the bin.
      for (const f of flying) f.t += dt / f.dur;
      const landed = flying.filter((f) => f.t >= 1).length;
      if (landed) { eaten += landed; lidV -= 0.05 * Math.min(4, landed); binPulse = 1; }
      flying = flying.filter((f) => f.t < 1);
      const open = flying.length ? -0.55 : 0;
      lidV += (open - lid) * 0.18; lidV *= 0.72; lid += lidV;
      binPulse = Math.max(0, binPulse - dt / 260);

      draw();
      // Idle and still: stop drawing frames until the mouse or the mode wakes it.
      const still = mode === "idle" && !flying.length && !mouse.in && binPulse === 0 && Math.abs(lidV) < 0.001
        && tiles.every((t) => t.gone || (t.flash === 0 && Math.abs(t.vx) + Math.abs(t.vy) + Math.abs(t.dx) + Math.abs(t.dy) < 0.05));
      raf = still ? 0 : requestAnimationFrame(step);
    }

    function draw() {
      ctx.clearRect(0, 0, w, h);
      for (const t of tiles) {
        if (t.gone) continue;
        const x = t.bx + t.dx, y = t.by + t.dy;
        ctx.fillStyle = t.marked ? ink : t.flash > 0 ? `rgba(23,23,23,${0.18 + t.flash * 0.4})` : t.tint;
        ctx.beginPath();
        ctx.roundRect(x, y, S, S, 1.6);
        ctx.fill();
      }
      if (mode === "scan") {
        ctx.strokeStyle = ink; ctx.lineWidth = 1.6;
        ctx.beginPath(); ctx.arc(picker.x, picker.y, 13, 0, Math.PI * 2); ctx.stroke();
        ctx.beginPath(); ctx.moveTo(picker.x + 9.5, picker.y + 9.5); ctx.lineTo(picker.x + 17, picker.y + 17); ctx.stroke();
      }
      for (const f of flying) {
        const k = f.t, u = 1 - k, e = k * k * (3 - 2 * k);
        const x = u * u * f.sx + 2 * u * k * f.cx + k * k * f.ex;
        const y = u * u * f.sy + 2 * u * k * f.cy + k * k * f.ey;
        ctx.save(); ctx.translate(x, y); ctx.rotate(f.rot + f.spin * e);
        const s = S * (1 - 0.35 * e);
        ctx.fillStyle = f.color; ctx.fillRect(-s / 2, -s / 2, s, s);
        ctx.restore();
      }
      drawBin();
    }

    function drawBin() {
      const b = bin();
      const sc = 1 + binPulse * 0.06;
      ctx.save(); ctx.translate(b.x, b.y + 6); ctx.scale(sc, sc);
      ctx.strokeStyle = ink; ctx.fillStyle = "rgba(255,255,255,.6)"; ctx.lineWidth = 2; ctx.lineJoin = "round";
      // body
      ctx.beginPath(); ctx.moveTo(-17, -12); ctx.lineTo(-13, 26); ctx.lineTo(13, 26); ctx.lineTo(17, -12); ctx.closePath(); ctx.fill(); ctx.stroke();
      for (const lx of [-6, 0, 6]) { ctx.beginPath(); ctx.moveTo(lx, -5); ctx.lineTo(lx * 0.85, 20); ctx.stroke(); }
      // lid, hinged at the right
      ctx.save(); ctx.translate(19, -16); ctx.rotate(lid);
      ctx.beginPath(); ctx.moveTo(-40, 0); ctx.lineTo(2, 0); ctx.stroke();
      ctx.beginPath(); ctx.moveTo(-25, 0); ctx.lineTo(-25, -5); ctx.lineTo(-13, -5); ctx.lineTo(-13, 0); ctx.stroke();
      ctx.restore();
      ctx.restore();
      if (eaten && mode !== "scan") {
        ctx.fillStyle = "#666"; ctx.font = "500 11px Geist, Segoe UI, sans-serif"; ctx.textAlign = "center";
        ctx.fillText(eaten.toLocaleString(), b.x, 12);
      }
    }

    function onMove(e) {
      const r = canvas.getBoundingClientRect();
      mouse = { x: e.clientX - r.left, y: e.clientY - r.top, in: true };
    }
    function onLeave() { mouse.in = false; }
    function onClick(e) {
      const r = canvas.getBoundingClientRect();
      const mx = e.clientX - r.left, my = e.clientY - r.top;
      let n = 0;
      for (const t of tiles) {
        if (t.gone) continue;
        const d = Math.hypot(t.bx + t.dx - mx, t.by + t.dy - my);
        if (d < 30) {
          if (t.marked || d < 10) { launch(t, 1.4); n++; }
          else { t.vx += (t.bx - mx) / d * 6; t.vy += (t.by - my) / d * 6; }
        }
        if (n > 24) break;
      }
    }

    layout();
    const ro = new ResizeObserver(layout);
    ro.observe(wrap);
    canvas.addEventListener("pointermove", onMove);
    canvas.addEventListener("pointerleave", onLeave);
    canvas.addEventListener("click", onClick);
    wake = () => { if (!raf) { last = performance.now(); raf = requestAnimationFrame(step); } };
    canvas.addEventListener("pointerenter", wake);
    raf = requestAnimationFrame(step);
    return () => { cancelAnimationFrame(raf); raf = -1; wake = () => {}; ro.disconnect(); };
  });
</script>

<div class="sweep" bind:this={wrap} style="height:{height}px">
  <canvas bind:this={canvas} aria-hidden="true"></canvas>
</div>

<style>
  .sweep { position: relative; width: 100%; }
  canvas { display: block; cursor: crosshair; }
</style>
