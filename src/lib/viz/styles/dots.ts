import { drawDots } from '../../viz';
import type { Renderer } from '../types';
export default { id: 'dots', name: 'Dots', cat: 'Chill', per: 22, dyn: [0.35, 0.08], draw: (f) => drawDots(f.g, f.st, f.w, f.h, f.acc, f.t) } satisfies Renderer;
