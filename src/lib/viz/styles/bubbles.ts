import { mem, rgba, TAU, type Renderer } from '../types';
// Bubbles rising from the bands; louder bands blow bigger bubbles.
type B = { x: number; y: number; r: number; v: number };
export default {
  id: 'bubbles', name: 'Bubbles', cat: 'Chill', trail: true, per: 18, dyn: [0.45, 0.08],
  draw({ g, w, h, st, acc, small }) {
    const bs = mem(st, 'bub', () => [] as B[]);
    g.fillStyle = 'rgba(4,10,20,0.35)'; g.fillRect(0, 0, w, h);
    const n = st.bands.length;
    for (let i = 0; i < n; i++) if (Math.random() < st.bands[i] * 0.18 && bs.length < (small ? 40 : 160))
      bs.push({ x: ((i + 0.5) / n) * w, y: h + 4, r: 2 + st.bands[i] * (small ? 5 : 12), v: 0.4 + st.bands[i] * 1.8 });
    g.lineWidth = 1.2;
    for (let k = bs.length - 1; k >= 0; k--) {
      const b = bs[k]; b.y -= b.v; b.x += Math.sin(b.y / 14) * 0.4;
      if (b.y < -b.r) { bs.splice(k, 1); continue; }
      g.strokeStyle = rgba(acc, 0.75); g.beginPath(); g.arc(b.x, b.y, b.r, 0, TAU); g.stroke();
      g.fillStyle = 'rgba(255,255,255,0.5)'; g.beginPath(); g.arc(b.x - b.r * 0.35, b.y - b.r * 0.35, b.r * 0.22, 0, TAU); g.fill();
    }
  },
} satisfies Renderer;
