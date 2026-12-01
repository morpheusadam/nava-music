import { drawTerminal } from '../../viz';
import type { Renderer } from '../types';
export default { id: 'terminal', name: 'Terminal', cat: 'Terminal', per: 13, dyn: [0.7, 0.16], draw: (f) => drawTerminal(f.g, f.st, f.w, f.h, f.t) } satisfies Renderer;
