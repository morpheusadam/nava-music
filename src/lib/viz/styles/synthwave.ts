import { avg, type Renderer } from '../types';
// Outrun sunset with a moving perspective grid and a spectrum skyline.
export default {
  id: 'synthwave', name: 'Synthwave', cat: 'Retro', per: 12,
  draw({ g, w, h, st, t }) {
    const hz = h * 0.55, sky = g.createLinearGradient(0, 0, 0, hz);
    sky.addColorStop(0, '#12002a'); sky.addColorStop(1, '#5a0f5e'); g.fillStyle = sky; g.fillRect(0, 0, w, hz);
    const lo = avg(st, 0, 0.15), r = hz * (0.55 + lo * 0.2), sun = g.createLinearGradient(0, hz - r, 0, hz);
    sun.addColorStop(0, '#ffd34d'); sun.addColorStop(1, '#ff2d95');
    g.save(); g.beginPath(); g.arc(w / 2, hz, r, Math.PI, 0); g.clip(); g.fillStyle = sun; g.fillRect(0, 0, w, hz);
    g.fillStyle = '#5a0f5e'; for (let k = 1; k < 6; k++) { const y = hz - (k / 6) * r * 0.6; g.fillRect(0, y, w, k * 1.2); }
    g.restore();
    const n = st.bands.length, bw = w / n;
    g.fillStyle = '#1a0636';
    for (let i = 0; i < n; i++) { const v = st.bands[i]; g.fillRect(i * bw, hz - v * hz * 0.5, bw - 1, v * hz * 0.5); }
    g.fillStyle = '#0d0018'; g.fillRect(0, hz, w, h - hz);
    g.strokeStyle = '#ff2df0'; g.lineWidth = 1;
    const off = (t / 900) % 1;
    for (let k = 0; k < 12; k++) { const p = (k + off) / 12, y = hz + (h - hz) * p * p; g.globalAlpha = p; g.beginPath(); g.moveTo(0, y); g.lineTo(w, y); g.stroke(); }
    g.globalAlpha = 0.8;
    for (let k = -12; k <= 12; k++) { g.beginPath(); g.moveTo(w / 2 + k * 8, hz); g.lineTo(w / 2 + k * w * 0.12, h); g.stroke(); }
    g.globalAlpha = 1;
  },
} satisfies Renderer;
