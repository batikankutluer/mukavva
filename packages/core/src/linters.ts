import { apaLinter } from './apa.ts';
import type { Linter } from './linter.ts';

/** All linters are off until the user switches them on. */
export const linters: readonly Linter[] = [apaLinter];
