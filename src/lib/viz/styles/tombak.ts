import { avg, mem, rgba, TAU, type Renderer } from '../types';
// Tombak (goblet drum) head: rings ripple out on each bass hit ("tom"), sparkles on highs ("bak").
type R = { r: number; a: number };
export default {
  id: 'tombak', name: 'Tombak', cat: 'Persian', trail: true, dyn: [0.9, 0.18],
  draw({ g, w, h, st, acc }) {
    const m = mem(st, 'tombak', () => ({ rings: [] as R[], prev: 0 }));
    g.fillStyle = 'rgba(20,10,4,0.35)'; g.fillRect(0, 0, w, h);
    const lo = avg(st, 0, 0.12), hi = avg(st, 0.6, 1), cx = w / 2, cy = h / 2, R0 = Math.min(w, h) * 0.42;
    if (lo - m.prev > 0.08 && lo > 0.35) m.rings.push({ r: R0 * 0.2, a: 1 });
    m.prev = lo;
    const skin = g.createRadialGradient(cx, cy, 0, cx, cy, R0);
    skin.addColorStop(0, '#f1dcb0'); skin.addColorStop(1, '#b98a52');
    g.fillStyle = skin; g.beginPath(); g.arc(cx, cy, R0 * (0.96 + lo * 0.06), 0, TAU); g.fill();
    g.strokeStyle = '#5b3416'; g.lineWidth = 4; g.stroke();
    for (let k = m.rings.length - 1; k >= 0; k--) {
      const q = m.rings[k]; q.r += R0 * 0.035; q.a -= 0.035;
      if (q.a <= 0 || q.r > R0) { m.rings.splice(k, 1); continue; }
      g.strokeStyle = rgba(acc, q.a); g.lineWidth = 2.5; g.beginPath(); g.arc(cx, cy, q.r, 0, TAU); g.stroke();
    }
    for (let k = 0; k < Math.floor(hi * 14); k++) {
      const a = Math.random() * TAU, d = R0 * (0.85 + Math.random() * 0.12);
      g.fillStyle = 'rgba(255,240,200,0.9)'; g.fillRect(cx + Math.cos(a) * d, cy + Math.sin(a) * d, 2, 2);
    }
  },
} satisfies Renderer;
