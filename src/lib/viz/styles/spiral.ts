import { TAU, type Renderer } from '../types';
// Spectrum wound into a rotating spiral (golden angle).
export default {
  id: 'spiral', name: 'Spiral', cat: 'Psychedelic', trail: true, per: 6, max: 160,
  draw({ g, w, h, st, t }) {
    g.fillStyle = 'rgba(4,0,10,0.35)'; g.fillRect(0, 0, w, h);
    const n = st.bands.length, cx = w / 2, cy = h / 2, R = Math.min(w, h * 1.8) * 0.5, ga = 2.39996;
    for (let i = 0; i < n; i++) {
      const v = st.bands[i], a = i * ga + t / 3000, d = Math.sqrt(i / n) * R;
      g.fillStyle = `hsla(${(i / n) * 300 + t / 30},90%,${50 + v * 30}%,${0.3 + v * 0.7})`;
      g.beginPath(); g.arc(cx + Math.cos(a) * d, cy + Math.sin(a) * d * 0.5, 1 + v * 6, 0, TAU); g.fill();
    }
  },
} satisfies Renderer;
