import { mem, type Renderer } from '../types';
// Doom-style fire, fed by the spectrum at the bottom row. Low internal resolution.
export default {
  id: 'fire', name: 'Fire', cat: 'Metal', per: 8, heavy: true, dyn: [0.9, 0.22],
  draw({ g, w, h, st }) {
    const W = 96, H = 40;
    const m = mem(st, 'fire', () => ({ buf: new Uint8Array(W * H), img: new ImageData(W, H), cv: document.createElement('canvas') }));
    const { buf, img } = m; m.cv.width = W; m.cv.height = H;
    const n = st.bands.length;
    for (let x = 0; x < W; x++) buf[(H - 1) * W + x] = Math.min(36, Math.floor((st.bands[Math.floor((x / W) * n)] || 0) * 44 + st.level * 8));
    for (let y = 0; y < H - 1; y++) for (let x = 0; x < W; x++) {
      const src = (y + 1) * W + x, r = (Math.random() * 3) | 0;
      const dst = y * W + Math.min(W - 1, Math.max(0, x - r + 1));
      buf[dst] = Math.max(0, buf[src] - (r & 1));
    }
    const p = img.data;
    for (let i = 0; i < W * H; i++) {
      const v = buf[i] / 36;
      p[i * 4] = Math.min(255, v * 400); p[i * 4 + 1] = Math.min(255, v * v * 300); p[i * 4 + 2] = Math.min(255, v * v * v * 260); p[i * 4 + 3] = v > 0.02 ? 255 : 0;
    }
    m.cv.getContext('2d')!.putImageData(img, 0, 0);
    g.fillStyle = '#0a0302'; g.fillRect(0, 0, w, h);
    g.imageSmoothingEnabled = true; g.drawImage(m.cv, 0, 0, w, h);
  },
} satisfies Renderer;
