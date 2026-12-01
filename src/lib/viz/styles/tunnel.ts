import { TAU, type Renderer } from '../types';
// Ring tunnel flying towards the viewer; ring radius wobble from the bands.
export default {
  id: 'tunnel', name: 'Tunnel', cat: 'Psychedelic', trail: true, per: 14, max: 64,
  draw({ g, w, h, st, t }) {
    g.fillStyle = 'rgba(0,0,6,0.4)'; g.fillRect(0, 0, w, h);
    const cx = w / 2 + Math.sin(t / 2100) * w * 0.08, cy = h / 2 + Math.cos(t / 1700) * h * 0.08, n = st.bands.length;
    const R = Math.hypot(w, h) * 0.6, off = (t / 1200) % 1;
    g.lineWidth = 1.5;
    for (let k = 14; k >= 0; k--) {
      const z = (k + 1 - off) / 15, r = R * z * z;
      g.strokeStyle = `hsla(${(k * 25 + t / 15) % 360},90%,60%,${1 - z * 0.7})`;
      g.beginPath();
      for (let i = 0; i <= n; i++) { const a = (i / n) * TAU, rr = r * (1 + (st.bands[i % n] || 0) * 0.25); i ? g.lineTo(cx + Math.cos(a) * rr, cy + Math.sin(a) * rr * 0.6) : g.moveTo(cx + Math.cos(a) * rr, cy + Math.sin(a) * rr * 0.6); }
      g.stroke();
    }
  },
} satisfies Renderer;
