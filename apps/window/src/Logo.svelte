<script>
  /** The Ferret mark: a ferret head whose body forms an F. `light` for dark backgrounds. */
  let { size = 28, light = false } = $props();
  const fg = $derived(light ? "#ffffff" : "var(--ink)");
  const bg = $derived(light ? "#1c1c1c" : "var(--bg)");
</script>

<svg width={size} height={size} viewBox="4 2 60 62" aria-hidden="true" style="flex-shrink: 0">
  <path d="M8 46C8 25 19 9 35 9c7 0 12 3 17 6l9 3.5-4 3.5c-5 4-12 5.5-20 5.5H25c-7 0-12 5-14 12.5z" style="fill: {fg}" />
  <circle cx="24" cy="10.5" r="6" style="fill: {fg}" />
  <circle cx="24.5" cy="11" r="2.6" style="fill: {bg}" />
  <!-- The mask is always dark with a white eye, as in the original mark. -->
  <path d="M33 17.5c3.5-4.5 10-6 16-3.5l4 2.5c-4 4-11 5.5-20 1z" fill="#171717" style="stroke: {light ? 'none' : 'var(--bg)'}" stroke-width="2.2" stroke-linejoin="round" />
  <circle cx="46" cy="15.6" r="1.7" fill="#ffffff" />
  <path d="M11.5 50c1.5-9.5 7.5-16 17-16H52c-.5 6-5 10-12 10H27c-7 0-12 3-15.5 6z" style="fill: {fg}" />
  <path d="M10 62c0-9 5-14 13-14h10c-1 8-7 14-16 14z" style="fill: {fg}" />
</svg>
