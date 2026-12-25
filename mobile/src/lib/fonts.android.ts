/** Google Sans Flex with round ends, the typeface of Material 3 Expressive. */
export const FONTS = {
  'Rounded-Regular': require('../../assets/fonts/GoogleSansFlexRounded-Regular.ttf'),
  'Rounded-SemiBold': require('../../assets/fonts/GoogleSansFlexRounded-SemiBold.ttf'),
  'Rounded-ExtraBold': require('../../assets/fonts/GoogleSansFlexRounded-ExtraBold.ttf'),
};
export const FONT_NAMES = { app: 'Google Sans', phone: 'Phone font' };

export type Weight = 'Regular' | 'SemiBold' | 'ExtraBold';
export type Font = { fontFamily?: string; fontWeight?: '400' | '600' | '800' };
const WEIGHTS = { Regular: '400', SemiBold: '600', ExtraBold: '800' } as const;

export const font = (weight: Weight, own: boolean): Font =>
  own ? { fontFamily: `Rounded-${weight}` } : { fontWeight: WEIGHTS[weight] };
