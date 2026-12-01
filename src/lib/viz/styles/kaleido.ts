import { TAU, type Renderer } from '../types';
// Kaleidoscope: one spectrum wedge mirrored around the centre.
export default {
  id: 'kaleido', name: 'Kaleidoscope', cat: 'Psychedelic', trail: true, per: 16, max: 48,
  draw({ g, w, h, st, t, small }) {
    g.fillStyle = 'rgba(5,0,12,0.3)'; g.fillRect(0, 0, w, h);
    const seg = small ? 6 : 10, R = Math.hypot(w, h) / 2, n = st.bands.length;
    g.save(); g.translate(w / 2, h / 2); g.rotate(t / 6000);
    for (let s = 0; s < seg; s++) {
      g.save(); g.rotate((s / seg) * TAU); if (s % 2) g.scale(1, -1);
      for (let i = 0; i < n; i += 2) {
        const v = st.bands[i], d = (i / n) * R * 0.9;
        g.fillStyle = `hsla(${(i * 9 + t / 20) % 360},95%,60%,${0.25 + v * 0.7})`;
        g.beginPath(); g.arc(d, Math.sin(t / 700 + i) * 6, 1.5 + v * R * 0.08, 0, TAU); g.fill();
      }
      g.restore();
    }
    g.restore();
  },
} satisfies Renderer;
