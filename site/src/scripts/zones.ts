// The page's own local dimming: 48 x 24 zones, lit by whatever is bright above them.
const W = 48, H = 24, N = W * H;
const LEVELS = [
  { floor: 1, reach: 0 },      // Off: the whole backlight is on
  { floor: 0.42, reach: 4.2 },
  { floor: 0.14, reach: 2.9 },
  { floor: 0, reach: 1.7 },    // High: only next to the light
];
export function start(screen: HTMLElement) {
  const canvas = screen.querySelector('canvas')!, ctx = canvas.getContext('2d')!;
  const small = document.createElement('canvas'); small.width = W; small.height = H;
  const sctx = small.getContext('2d')!, img = sctx.createImageData(W, H);
  const content = new Float32Array(N), tmp = new Float32Array(N), goal = new Float32Array(N), now = new Float32Array(N).fill(1);
  const still = matchMedia('(prefers-reduced-motion: reduce)');
  let level = 3, zones = false, w = 0, h = 0, texts: number[][] = [], px = 0.74, py = 0.4, tx = px, ty = py, last = -1e9, visible = true, raf = 0;
  let size = 1, want = 1, restX = 0.8, restY = 0.4; // the light goes out over text, so that it stays readable

  const measure = () => {
    w = screen.offsetWidth; h = screen.offsetHeight;
    const dpr = Math.min(devicePixelRatio || 1, 1.5);
    canvas.width = w * dpr; canvas.height = h * dpr; ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    const s = screen.getBoundingClientRect(), k = s.width / w || 1;
    texts = [...screen.querySelectorAll<HTMLElement>('[data-lit]')].map((e) => {
      const r = e.getBoundingClientRect();
      return [(r.left - s.left) / k / w, (r.top - s.top) / k / h, (r.right - s.left) / k / w, (r.bottom - s.top) / k / h, Number(e.dataset.lit)];
    });
    const c = screen.querySelector<HTMLElement>('.cta')!.getBoundingClientRect();
    [restX, restY] = w > h ? [0.8, 0.4] : [0.78, (c.top + c.height / 2 - s.top) / k / h];
    wake();
  };
  const step = () => {
    const L = LEVELS[level], ax = w / W, ay = h / H;
    content.fill(0);
    for (const [x0, y0, x1, y1, v] of texts)
      for (let y = Math.max(0, Math.floor(y0 * H + 0.3)); y < Math.min(H, y1 * H - 0.3); y++)
        for (let x = Math.max(0, Math.floor(x0 * W)); x < Math.min(W, x1 * W); x++) content[y * W + x] = Math.max(content[y * W + x], v);
    const R = Math.min(w, h) * 0.05 * size;
    for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) {
      const d = Math.hypot((x + 0.5) * ax - px * w, (y + 0.5) * ay - py * h);
      if (size > 0.05 && d < R + ax) content[y * W + x] = Math.max(content[y * W + x], Math.min(1, 1.6 - d / (R + ax)));
    }
    if (!L.reach) goal.fill(1);
    else {
      // spread to the neighbours, first in rows and then in columns
      const r = Math.ceil(L.reach * 2), g: number[] = [];
      for (let i = -r; i <= r; i++) g.push(Math.exp(-(i * i) / (2 * L.reach * L.reach)));
      for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) {
        let m = 0; for (let i = -r; i <= r; i++) { const q = x + i; if (q >= 0 && q < W) m = Math.max(m, content[y * W + q] * g[i + r]); }
        tmp[y * W + x] = m;
      }
      for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) {
        let m = 0; for (let i = -r; i <= r; i++) { const q = y + i; if (q >= 0 && q < H) m = Math.max(m, tmp[q * W + x] * g[i + r]); }
        goal[y * W + x] = L.floor + (1 - L.floor) * m;
      }
    }
    let moving = 0; const f = still.matches ? 1 : 0.16;
    for (let i = 0; i < N; i++) { const d = goal[i] - now[i]; now[i] += d * f; moving = Math.max(moving, Math.abs(d)); }
    return moving;
  };
  const draw = () => {
    const p = img.data, k = zones ? 1.5 : 1;
    for (let i = 0; i < N; i++) { const b = now[i] * k; p[i * 4] = 6 + 44 * b; p[i * 4 + 1] = 8 + 50 * b; p[i * 4 + 2] = 11 + 60 * b; p[i * 4 + 3] = 255; }
    sctx.putImageData(img, 0, 0);
    ctx.imageSmoothingEnabled = !zones; ctx.imageSmoothingQuality = 'high';
    ctx.drawImage(small, 0, 0, w, h);
    if (zones) {
      ctx.strokeStyle = 'rgba(6,8,11,.9)'; ctx.lineWidth = 1.5; ctx.beginPath();
      for (let x = 1; x < W; x++) { ctx.moveTo((x * w) / W, 0); ctx.lineTo((x * w) / W, h); }
      for (let y = 1; y < H; y++) { ctx.moveTo(0, (y * h) / H); ctx.lineTo(w, (y * h) / H); }
      ctx.stroke();
    }
    if (size < 0.02) return;
    const R = Math.min(w, h) * 0.05 * size, g = ctx.createRadialGradient(px * w, py * h, 0, px * w, py * h, R * 2.4);
    g.addColorStop(0, '#fffaf0'); g.addColorStop(0.36, '#ffe9c4'); g.addColorStop(0.43, 'rgba(255,196,120,.5)'); g.addColorStop(1, 'rgba(255,150,80,0)');
    ctx.fillStyle = g; ctx.fillRect(px * w - R * 3, py * h - R * 3, R * 6, R * 6);
  };
  const loop = (t: number) => {
    raf = 0;
    if (!visible) return;
    const idle = t - last > 2500 && !still.matches;
    if (idle) { const p = w > h ? 1 : 0.35; tx = restX + 0.1 * p * Math.sin(t / 2600); ty = restY + 0.18 * (w > h ? 1 : 0.08) * Math.sin(t / 1700); want = 1; }
    const e = still.matches ? 1 : idle ? 0.03 : 0.2;
    px += (tx - px) * e; py += (ty - py) * e;
    size += (want - size) * (still.matches ? 1 : 0.14);
    const moving = step(); draw();
    if (!still.matches || moving > 0.01) wake();
  };
  const wake = () => { if (!raf && visible) raf = requestAnimationFrame(loop); };
  screen.addEventListener('pointermove', (e) => {
    const s = screen.getBoundingClientRect(); tx = (e.clientX - s.left) / s.width; ty = (e.clientY - s.top) / s.height; last = performance.now();
    want = (e.target as Element).closest('h1 span, .say > p, .cta, .osd, nav') ? 0 : 1; wake();
  });
  screen.querySelectorAll<HTMLInputElement>('input[name=level]').forEach((i) => i.addEventListener('change', () => { level = Number(i.value); wake(); }));
  screen.querySelector<HTMLInputElement>('input[name=zones]')!.addEventListener('change', (e) => { zones = (e.target as HTMLInputElement).checked; wake(); });
  level = Number(screen.querySelector<HTMLInputElement>('input[name=level]:checked')?.value ?? 3);
  new IntersectionObserver(([e]) => { visible = e.isIntersecting; wake(); }).observe(screen);
  new ResizeObserver(measure).observe(screen);
  document.fonts?.ready.then(measure);
  measure();
}
