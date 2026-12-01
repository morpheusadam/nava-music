import { rgba, type Renderer } from '../types';
// Smooth filled spectrum curve with a glowing edge.
export default {
  id: 'area', name: 'Spectrum area', cat: 'Classic', per: 8,
  draw({ g, w, h, st, acc }) {
    const n = st.bands.length, bw = w / (n - 1);
    const y = (i: number) => h - 2 - st.bands[i] * h * 0.9;
    g.beginPath(); g.moveTo(0, h); g.lineTo(0, y(0));
    for (let i = 1; i < n; i++) { const xm = (i - 0.5) * bw; g.quadraticCurveTo((i - 1) * bw, y(i - 1), xm, (y(i - 1) + y(i)) / 2); }
    g.lineTo(w, y(n - 1)); g.lineTo(w, h); g.closePath();
    const gr = g.createLinearGradient(0, 0, 0, h);
    gr.addColorStop(0, rgba(acc, 0.75)); gr.addColorStop(1, rgba(acc, 0.05));
    g.fillStyle = gr; g.fill();
    g.strokeStyle = 'rgba(255,255,255,0.85)'; g.lineWidth = 1.6; g.stroke();
  },
} satisfies Renderer;
