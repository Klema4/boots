/** iOS uses the system typeface. */
export const FONTS = {};

export type Weight = 'Regular' | 'SemiBold' | 'ExtraBold';
const WEIGHTS = { Regular: '400', SemiBold: '600', ExtraBold: '800' } as const;
export const font = (weight: Weight): { fontFamily?: string; fontWeight?: '400' | '600' | '800' } => ({ fontWeight: WEIGHTS[weight] });
