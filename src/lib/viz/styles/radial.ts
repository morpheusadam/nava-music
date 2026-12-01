import { rgba, TAU, type Renderer } from '../types';
// Bars around a pulsing circle.
export default {
  id: 'radial', name: 'Radial', cat: 'Classic', per: 10, max: 120,
  draw({ g, w, h, st, acc, t }) {
    const n = st.bands.length, cx = w / 2, cy = h / 2, r0 = Math.min(w, h) * (0.18 + st.level * 0.05);
    const len = Math.min(w, h) * 0.32;
    g.save(); g.translate(cx, cy); g.rotate(t / 9000);
    g.lineCap = 'round'; g.lineWidth = Math.max(1.5, (TAU * r0) / n / 2);
    for (let i = 0; i < n; i++) {
      const a = (i / n) * TAU, v = st.bands[i];
      g.strokeStyle = `hsla(${(i / n) * 60 - 20 + 340},90%,${55 + v * 30}%,0.95)`;
      g.beginPath(); g.moveTo(Math.cos(a) * r0, Math.sin(a) * r0); g.lineTo(Math.cos(a) * (r0 + 2 + v * len), Math.sin(a) * (r0 + 2 + v * len)); g.stroke();
    }
    g.restore();
    g.fillStyle = rgba(acc, 0.25 + st.level * 0.4);
    g.beginPath(); g.arc(cx, cy, r0 * 0.8, 0, TAU); g.fill();
  },
} satisfies Renderer;
