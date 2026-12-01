import { rgba, type Renderer } from '../types';
// Electric bolts that strike on bass hits.
function bolt(g: CanvasRenderingContext2D, x0: number, y0: number, x1: number, y1: number, d: number) {
  if (d <= 0) { g.lineTo(x1, y1); return; }
  const mx = (x0 + x1) / 2 + (Math.random() - 0.5) * Math.abs(y1 - y0 + x1 - x0) * 0.35, my = (y0 + y1) / 2 + (Math.random() - 0.5) * 8;
  bolt(g, x0, y0, mx, my, d - 1); bolt(g, mx, my, x1, y1, d - 1);
}
export default {
  id: 'lightning', name: 'Lightning', cat: 'Metal', trail: true, per: 10, dyn: [0.95, 0.3],
  draw({ g, w, h, st, acc, small }) {
    g.fillStyle = `rgba(6,6,14,${0.55})`; g.fillRect(0, 0, w, h);
    const strikes = Math.floor(st.level * (small ? 2 : 4) + (st.level > 0.55 ? 1 : 0));
    g.lineCap = 'round';
    for (let s = 0; s < strikes; s++) {
      const x = Math.random() * w;
      g.strokeStyle = rgba([200, 220, 255], 0.9); g.lineWidth = 1.4; g.shadowColor = rgba(acc, 0.9); g.shadowBlur = small ? 0 : 14;
      g.beginPath(); g.moveTo(x, 0); bolt(g, x, 0, x + (Math.random() - 0.5) * w * 0.25, h, small ? 3 : 5); g.stroke();
    }
    g.shadowBlur = 0;
    const n = st.bands.length, bw = w / n;
    for (let i = 0; i < n; i++) { const v = st.bands[i]; g.fillStyle = rgba(acc, 0.25 + v * 0.6); g.fillRect(i * bw + 1, h - v * h * 0.35, bw - 2, v * h * 0.35); }
  },
} satisfies Renderer;
