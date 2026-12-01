import { mem, TAU, type Renderer } from '../types';
// Particle nebula: particles orbit the centre and are flung outwards by the beat.
type P = { a: number; d: number; s: number; hue: number };
export default {
  id: 'nebula', name: 'Nebula', cat: 'Chill', trail: true, dyn: [0.5, 0.1],
  draw({ g, w, h, st, small }) {
    const N = small ? 80 : 360, ps = mem(st, 'neb', () => [] as P[]);
    while (ps.length < N) ps.push({ a: Math.random() * TAU, d: Math.random(), s: 0.002 + Math.random() * 0.01, hue: 200 + Math.random() * 120 });
    g.fillStyle = 'rgba(3,2,10,0.25)'; g.fillRect(0, 0, w, h);
    const cx = w / 2, cy = h / 2, R = Math.min(w, h * 2) * 0.48;
    g.globalCompositeOperation = 'lighter';
    for (const p of ps) {
      p.a += p.s * (1 + st.level * 3); p.d += (st.level - 0.25) * 0.004; if (p.d > 1) p.d = 0.05; if (p.d < 0.03) p.d = 0.03;
      g.fillStyle = `hsla(${p.hue},90%,65%,0.6)`;
      g.fillRect(cx + Math.cos(p.a) * p.d * R, cy + Math.sin(p.a) * p.d * R * 0.45, 1.6, 1.6);
    }
    g.globalCompositeOperation = 'source-over';
  },
} satisfies Renderer;
