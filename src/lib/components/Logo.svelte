<script lang="ts">
  let { size = 36, badge = '#2F6B4F', label = 'Odi' }: { size?: number; badge?: string; label?: string } = $props();
</script>

<svg width={size} height={size} viewBox="0 0 64 64" role="img" aria-label={label}>
  <defs>
    <clipPath id="odi-badge"><circle cx="32" cy="32" r="32" /></clipPath>
  </defs>
  <g clip-path="url(#odi-badge)">
    <rect width="64" height="64" fill={badge} />
    <path d="M25 39 C30 47 29 57 27 66 L62 66 C58 55 53 45 50 37 Z" fill="#FFFFFF" />
    <ellipse cx="39" cy="31" rx="13" ry="12.5" fill="#FFFFFF" />
    <path d="M31 25 C24 26 15 29 11.5 33.5 C9.5 37 11.5 41 16.5 41.5 L31 42 C35 41.5 37 38 36 33 Z" fill="#FFFFFF" />
    <path d="M17 41.5 C20 45 28 46 33 42.5 Z" fill="#FFFFFF" />
    <path d="M35 19.5 C40 17 47 17.5 50.5 21.5 C53 25 52.5 30 50 33 C47 34.5 43.5 36.5 41.5 38.5 C40 33 38.5 27 35 23 Z" fill="#C8874A" />
    <path d="M40.5 20.5 L52.5 12.8 C55.8 11.2 58.6 14.4 56.6 17.6 L48.6 28.4 C47 24.6 44.2 21.6 40.5 20.5 Z" fill="#9A5F2E" />
    <ellipse cx="12.3" cy="34.6" rx="3.2" ry="2.7" fill="#1F2420" />
    <path d="M16.5 40.5 C20 41.5 24.5 41.6 28 40.6" fill="none" stroke="#1F2420" stroke-width="1.3" stroke-linecap="round" />
    <path d="M22.5 28.2 L47 25.8" stroke="#111411" stroke-width="2.6" stroke-linecap="round" />
    <path d="M23.5 28 L37.5 27.4 C37.6 32.8 35 36.4 30.6 36.4 C26.4 36.4 23.6 33 23.5 28 Z" fill="#111411" />
    <path d="M27.2 30.2 L31.6 30" stroke="#FFFFFF" stroke-opacity="0.75" stroke-width="1.3" stroke-linecap="round" />
  </g>
</svg>
