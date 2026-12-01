import { avg, mem, type Renderer } from '../types';
// Classic sine plasma at a tiny internal resolution, colour speed from the music.
export default {
  id: 'plasma', name: 'Plasma', cat: 'Psychedelic', heavy: true,
  draw({ g, w, h, st, t }) {
    const W = 80, H = 30;
    const m = mem(st, 'plasma', () => ({ img: new ImageData(W, H), cv: document.createElement('canvas'), ph: 0 }));
    m.cv.width = W; m.cv.height = H;
    m.ph += 0.02 + st.level * 0.12;
    const lo = avg(st, 0, 0.2), p = m.img.data, ph = m.ph;
    for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) {
      const v = Math.sin(x / (6 + lo * 4) + ph) + Math.sin(y / 4 + ph * 1.3) + Math.sin((x + y) / 9 + ph * 0.7) + Math.sin(Math.hypot(x - W / 2, y - H / 2) / 4 - ph);
      const i = (y * W + x) * 4;
      p[i] = 128 + 127 * Math.sin(v * Math.PI); p[i + 1] = 128 + 127 * Math.sin(v * Math.PI + 2.1 + t / 4000); p[i + 2] = 128 + 127 * Math.sin(v * Math.PI + 4.2); p[i + 3] = 255;
    }
    m.cv.getContext('2d')!.putImageData(m.img, 0, 0);
    g.imageSmoothingEnabled = true; g.drawImage(m.cv, 0, 0, w, h);
    g.fillStyle = `rgba(0,0,0,${0.45 - st.level * 0.35})`; g.fillRect(0, 0, w, h);
  },
} satisfies Renderer;
