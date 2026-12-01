import { rgba, type Renderer } from '../types';
// Persian tar: six strings vibrating with their frequency range, over a wooden neck with frets.
export default {
  id: 'tar', name: 'Tar strings', cat: 'Persian', per: 16,
  draw({ g, w, h, st, t, acc }) {
    const wood = g.createLinearGradient(0, 0, 0, h); wood.addColorStop(0, '#2a160a'); wood.addColorStop(0.5, '#4a2812'); wood.addColorStop(1, '#2a160a');
    g.fillStyle = wood; g.fillRect(0, 0, w, h);
    g.strokeStyle = 'rgba(230,200,140,0.35)'; g.lineWidth = 2;
    for (let k = 1; k < 14; k++) { const x = w * (1 - Math.pow(0.86, k)); g.beginPath(); g.moveTo(x, h * 0.08); g.lineTo(x, h * 0.92); g.stroke(); }
    const n = st.bands.length;
    for (let s = 0; s < 6; s++) {
      const a = s / 6, b = (s + 1) / 6; let v = 0;
      for (let i = Math.floor(a * n); i < Math.floor(b * n); i++) v = Math.max(v, st.bands[i]);
      const y0 = h * (0.18 + s * 0.13), amp = v * h * 0.06;
      g.strokeStyle = s < 2 ? '#e8d6a8' : rgba(acc, 0.6 + v * 0.4); g.lineWidth = s < 2 ? 1.2 : 1.6;
      g.beginPath();
      for (let x = 0; x <= w; x += 4) g.lineTo(x, y0 + Math.sin((x / w) * Math.PI) * Math.sin(x / (10 + s * 3) + t / (40 + s * 8)) * amp);
      g.stroke();
    }
  },
} satisfies Renderer;
