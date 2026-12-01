import { mem, type Renderer } from '../types';
// Warp-speed starfield; the beat pushes the speed.
type S = { x: number; y: number; z: number };
export default {
  id: 'starfield', name: 'Starfield', cat: 'Psychedelic', trail: true,
  draw({ g, w, h, st, small }) {
    const N = small ? 60 : 260;
    const ss = mem(st, 'stars', () => [] as S[]);
    while (ss.length < N) ss.push({ x: Math.random() * 2 - 1, y: Math.random() * 2 - 1, z: Math.random() });
    g.fillStyle = 'rgba(0,0,8,0.5)'; g.fillRect(0, 0, w, h);
    const sp = 0.004 + st.level * 0.04, cx = w / 2, cy = h / 2, f = Math.max(w, h) * 0.5;
    for (const s of ss) {
      const pz = s.z; s.z -= sp;
      if (s.z <= 0.02) { s.x = Math.random() * 2 - 1; s.y = Math.random() * 2 - 1; s.z = 1; continue; }
      const x = cx + (s.x / s.z) * f, y = cy + (s.y / s.z) * f * 0.6, px = cx + (s.x / pz) * f, py = cy + (s.y / pz) * f * 0.6;
      if (x < 0 || x > w || y < 0 || y > h) { s.z = 1; continue; }
      g.strokeStyle = `rgba(220,230,255,${1 - s.z})`; g.lineWidth = (1 - s.z) * 2.2;
      g.beginPath(); g.moveTo(px, py); g.lineTo(x, y); g.stroke();
    }
  },
} satisfies Renderer;
