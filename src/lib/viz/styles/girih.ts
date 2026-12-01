import { rgba, TAU, type Renderer } from '../types';
// Persian girih: ten-point star tiles that breathe and glow with the bands.
function star(g: CanvasRenderingContext2D, cx: number, cy: number, r: number, rot: number) {
  g.beginPath();
  for (let k = 0; k < 20; k++) { const a = rot + (k / 20) * TAU, rr = k % 2 ? r * 0.55 : r; k ? g.lineTo(cx + Math.cos(a) * rr, cy + Math.sin(a) * rr) : g.moveTo(cx + Math.cos(a) * rr, cy + Math.sin(a) * rr); }
  g.closePath();
}
export default {
  id: 'girih', name: 'Girih tiles', cat: 'Persian', per: 20,
  draw({ g, w, h, st, t, acc }) {
    g.fillStyle = '#0b1f2a'; g.fillRect(0, 0, w, h);
    const s = Math.max(34, h * 0.42), n = st.bands.length;
    let i = 0;
    for (let y = s * 0.5; y < h + s; y += s * 0.9) for (let x = (Math.round(y / s) % 2) * s * 0.5; x < w + s; x += s, i++) {
      const v = st.bands[i % n] || 0, r = s * (0.38 + v * 0.14);
      star(g, x, y, r, t / 8000 + (i % 2) * 0.1);
      g.fillStyle = i % 3 === 0 ? rgba([20, 120, 140], 0.35 + v * 0.5) : rgba(acc, 0.12 + v * 0.55); g.fill();
      g.strokeStyle = 'rgba(232,201,120,0.85)'; g.lineWidth = 1.2; g.stroke();
    }
  },
} satisfies Renderer;
