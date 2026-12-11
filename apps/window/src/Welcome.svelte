<script>
  import Logo from "./Logo.svelte";
  let { onstart, onskip } = $props();
</script>

<div class="welcome">
  <section class="copy" data-tauri-drag-region>
    <svg class="doodle" width="640" height="800" viewBox="0 0 640 800" aria-hidden="true">
      <g fill="none" stroke="#E6E6E6" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
        <circle cx="500" cy="128" r="46" /><circle cx="500" cy="128" r="30" /><path d="M533 161l30 30" />
        <path d="M486 112a18 18 0 0 1 22-6" />
        <path d="M430 560h66a8 8 0 0 1 8 8v52a8 8 0 0 1-8 8h-66a8 8 0 0 1-8-8v-52a8 8 0 0 1 8-8zM430 560l8-12h24l6 12" />
        <path d="M520 660l4 10 10 4-10 4-4 10-4-10-10-4 10-4z" />
        <path d="M390 700l3 7 7 3-7 3-3 7-3-7-7-3 7-3z" />
        <circle cx="560" cy="540" r="5" /><circle cx="470" cy="720" r="4" /><circle cx="580" cy="760" r="3" />
        <path d="M600 610h12M606 604v12M360 760h10M365 755v10" />
      </g>
    </svg>
    <div class="brand"><Logo size={26} /><span>ferret</span></div>
    <div class="body">
      <h1>Welcome to<br />Ferret</h1>
      <p>Ferret finds any file on this PC the moment you start typing. Search by name, kind or date, from any app.</p>
      <div class="rule"></div>
      <div class="go">
        <button class="cta" onclick={onstart}>Get started <span class="ar">→</span></button>
        <span class="hint">Takes about a minute</span>
      </div>
      <button class="lnk" onclick={onstart}>Or search everything on this PC <span class="ar">→</span></button>
      <button class="skip" onclick={onskip}>Skip this step</button>
    </div>
  </section>

  <section class="art" aria-hidden="true">
    <svg viewBox="0 0 640 800" preserveAspectRatio="xMidYMid slice">

      <g fill="#FFFFFF">
        <path class="tw" d="M96 120l4 10 10 4-10 4-4 10-4-10-10-4 10-4z" />
        <path class="tw d2" d="M548 96l3 7 7 3-7 3-3 7-3-7-7-3 7-3z" />
        <path class="tw d1" d="M566 410l5 12 12 5-12 5-5 12-5-12-12-5 12-5z" />
        <path class="tw d3" d="M70 470l3 8 8 3-8 3-3 8-3-8-8-3 8-3z" />
        <path class="tw d4" d="M420 700l4 10 10 4-10 4-4 10-4-10-10-4 10-4z" />
        <path class="tw d2" d="M150 690l3 7 7 3-7 3-3 7-3-7-7-3 7-3z" />
        <path class="tw d1" d="M300 70l3 7 7 3-7 3-3 7-3-7-7-3 7-3z" />
      </g>
      <g fill="#8F8F8F">
        <circle class="tw d1" cx="210" cy="160" r="2.5" /><circle class="tw d3" cx="470" cy="300" r="2.5" /><circle class="tw" cx="120" cy="330" r="2" />
        <circle class="tw d4" cx="520" cy="620" r="3" /><circle class="tw d2" cx="250" cy="740" r="2" /><circle class="tw d3" cx="600" cy="230" r="2" />
        <circle class="tw d1" cx="40" cy="600" r="2.5" /><circle class="tw d2" cx="380" cy="150" r="2" />
      </g>
      <g fill="none" stroke="#6B6B6B" stroke-width="1.6" stroke-linecap="round">
        <path d="M560 520h12M566 514v12M60 230h10M65 225v10M330 760h10M335 755v10M600 700h10M605 695v10" />
        <circle cx="190" cy="610" r="5" /><circle cx="470" cy="190" r="4" /><circle cx="610" cy="340" r="4" />
      </g>

      <g class="fl" fill="none" stroke="#FFFFFF" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round">
        <circle cx="478" cy="188" r="56" />
        <circle cx="478" cy="188" r="40" stroke="#8F8F8F" stroke-width="1.6" stroke-dasharray="3 7" />
        <path d="M518 228l40 40" stroke-width="6" />
        <path d="M454 170a28 28 0 0 1 34-10" />
      </g>

      <g class="fl d2" fill="none" stroke="#FFFFFF" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
        <path d="M102 196h52l18 18v66H102z" fill="#1C1C1C" /><path d="M154 196v18h18" />
        <path d="M116 236h40M116 250h40M116 264h26" stroke="#8F8F8F" />
      </g>

      <g class="fl d3" fill="none" stroke="#FFFFFF" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
        <rect x="446" y="520" width="104" height="80" rx="8" fill="#1C1C1C" />
        <path d="M456 586l24-24 18 16 12-10 30 18" /><circle cx="526" cy="544" r="7" />
      </g>

      <g class="fl" fill="none" stroke="#FFFFFF" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
        <circle cx="118" cy="566" r="34" fill="#1C1C1C" />
        <path d="M110 582v-30l18-5v28" /><circle cx="104" cy="583" r="6" /><circle cx="122" cy="577" r="6" />
      </g>

      <g transform="translate(170 300)">
        <path d="M0 40a16 16 0 0 1 16-16h86l20 22h164a16 16 0 0 1 16 16v196a16 16 0 0 1-16 16H16a16 16 0 0 1-16-16z" fill="#2A2A2A" stroke="#FFFFFF" stroke-width="2.4" stroke-linejoin="round" />
        <g class="peek">
          <path d="M70 92l90-14 10 70-90 14z" fill="#1C1C1C" stroke="#8F8F8F" stroke-width="2" stroke-linejoin="round" />
          <path d="M190 74l92 10-8 70-92-10z" fill="#1C1C1C" stroke="#8F8F8F" stroke-width="2" stroke-linejoin="round" />
          <g stroke="#FFFFFF" stroke-width="2.4" stroke-linejoin="round">
            <circle cx="112" cy="74" r="20" fill="#1C1C1C" /><circle cx="188" cy="74" r="20" fill="#1C1C1C" />
            <circle cx="112" cy="74" r="9" fill="#FFFFFF" stroke="none" /><circle cx="188" cy="74" r="9" fill="#FFFFFF" stroke="none" />
            <path d="M80 150c0-46 31-74 70-74s70 28 70 74" fill="#1C1C1C" />
          </g>
          <path d="M98 116c14-12 34-14 52-8 18-6 38-4 52 8-10 14-30 18-52 12-22 6-42 2-52-12z" fill="#FFFFFF" />
          <ellipse class="eye" cx="126" cy="116" rx="6" ry="7" fill="#1C1C1C" />
          <ellipse class="eye" cx="174" cy="116" rx="6" ry="7" fill="#1C1C1C" />
          <circle cx="128" cy="113" r="2" fill="#FFFFFF" /><circle cx="176" cy="113" r="2" fill="#FFFFFF" />
          <path d="M144 136h12l-6 7z" fill="#FFFFFF" />
        </g>
        <path d="M0 158a16 16 0 0 1 16-16h270a16 16 0 0 1 16 16v96a16 16 0 0 1-16 16H16a16 16 0 0 1-16-16z" fill="#262626" stroke="#FFFFFF" stroke-width="2.4" stroke-linejoin="round" />
        <path d="M34 186h84" stroke="#6B6B6B" stroke-width="2" stroke-linecap="round" />
      </g>

      <g class="fl d2">
        <path d="M442 330h108a14 14 0 0 1 14 14v34a14 14 0 0 1-14 14h-74l-16 14v-14h-18a14 14 0 0 1-14-14v-34a14 14 0 0 1 14-14z" fill="#FFFFFF" />
        <circle cx="456" cy="361" r="9" style="fill: var(--solid)" />
        <path d="M451.5 361l3 3 6-6" fill="none" stroke="#FFFFFF" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" />
        <text x="474" y="366" font-family="Geist, 'Segoe UI', sans-serif" font-size="14" font-weight="600" style="fill: var(--ink)">Found it</text>
      </g>
    
    </svg>
  </section>
</div>

<style>
  .welcome { flex: 1; min-height: 0; display: flex; background: var(--card); }
  .copy { position: relative; width: 50%; flex: none; padding: 0 clamp(48px, 7.5vw, 96px); display: flex; flex-direction: column; justify-content: center; overflow: hidden; }
  .doodle { position: absolute; top: 0; left: 0; height: 100%; width: auto; pointer-events: none; }
  .brand { position: absolute; top: 32px; left: 40px; display: flex; align-items: center; gap: 9px; font-size: 17px; font-weight: 700; letter-spacing: -0.02em; }
  .body { position: relative; }
  h1 { margin: 0; font-size: 52px; line-height: 1.12; font-weight: 300; letter-spacing: -0.035em; }
  p { margin: 28px 0 0; max-width: 430px; font-size: 16px; line-height: 1.65; color: #404040; }
  .rule { width: 72px; height: 1px; background: var(--line-strong); margin: 36px 0; }
  .go { display: flex; align-items: center; gap: 20px; }
  .cta { display: inline-flex; align-items: center; gap: 10px; height: 48px; padding: 0 22px; border: 0; border-radius: 12px; background: var(--solid); color: var(--on-solid); font-size: 15px; font-weight: 600; box-shadow: 0 1px 2px rgba(0, 0, 0, 0.2), 0 8px 20px -8px rgba(0, 0, 0, 0.45); transition: background 0.15s, transform 0.15s; }
  .cta:hover { background: var(--solid-hover); transform: translateY(-1px); }
  .cta:focus-visible { outline: 2px solid var(--solid); outline-offset: 3px; }
  .ar { display: inline-block; transition: transform 0.15s; }
  .cta:hover .ar, .lnk:hover .ar { transform: translateX(3px); }
  .hint { font-size: 14px; color: #666; }
  .lnk { display: block; margin-top: 22px; padding: 0; border: 0; background: none; font-size: 15px; font-weight: 600; color: var(--solid); }
  .lnk:hover { text-decoration: underline; text-underline-offset: 3px; }
  .skip { display: block; margin-top: 40px; padding: 0; border: 0; background: none; font-size: 14px; color: #666; }
  .skip:hover { color: var(--solid); }
  .art { flex: 1; background: #1c1c1c; position: relative; overflow: hidden; }
  .art svg { position: absolute; inset: 0; width: 100%; height: 100%; }

  @keyframes tw { 0%, 100% { opacity: 0.25; } 50% { opacity: 1; } }
  .art :global(.tw) { animation: tw 3.2s ease-in-out infinite; }
  .art :global(.d1) { animation-delay: 0.6s; }
  .art :global(.d2) { animation-delay: 1.3s; }
  .art :global(.d3) { animation-delay: 2s; }
  .art :global(.d4) { animation-delay: 2.6s; }
  @keyframes fl { 0%, 100% { transform: translateY(0); } 50% { transform: translateY(-6px); } }
  .art :global(.fl) { animation: fl 5s ease-in-out infinite; }
  .art :global(.fl.d2) { animation-delay: 1.6s; }
  .art :global(.fl.d3) { animation-delay: 3s; }
  @keyframes peek { 0%, 8%, 100% { transform: translateY(0); } 14%, 46% { transform: translateY(-14px); } 52% { transform: translateY(0); } }
  .art :global(.peek) { animation: peek 6s cubic-bezier(0.3, 0.7, 0.3, 1) infinite; }
  @keyframes blink { 0%, 44%, 48%, 100% { transform: scaleY(1); } 46% { transform: scaleY(0.1); } }
  .art :global(.eye) { transform-box: fill-box; transform-origin: center; animation: blink 6s infinite; }
</style>
