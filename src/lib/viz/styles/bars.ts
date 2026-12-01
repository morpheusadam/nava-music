import { drawBars } from '../../viz';
import type { Renderer } from '../types';
export default { id: 'bars', name: 'Classic bars', cat: 'Classic', per: 14, draw: (f) => drawBars(f.g, f.st, f.w, f.h, f.acc) } satisfies Renderer;
