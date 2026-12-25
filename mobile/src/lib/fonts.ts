export const FONTS = {};
export const FONT_NAMES = { app: 'Rounded', phone: 'System' };

export type Weight = 'Regular' | 'SemiBold' | 'ExtraBold';
export type Font = { fontFamily?: string; fontWeight?: '400' | '600' | '800' };
const WEIGHTS = { Regular: '400', SemiBold: '600', ExtraBold: '800' } as const;

/** Both are system typefaces on iOS. */
export const font = (weight: Weight, own: boolean): Font => ({
  fontFamily: own ? 'ui-rounded' : undefined, fontWeight: WEIGHTS[weight],
});
