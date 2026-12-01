import { drawMetal } from '../../viz';
import type { Renderer } from '../types';
export default { id: 'metal', name: 'Metal', cat: 'Metal', per: 9, dyn: [0.95, 0.32], draw: (f) => drawMetal(f.g, f.st, f.w, f.h, f.t) } satisfies Renderer;
