/** Google Sans Flex with round ends, the typeface of Material 3 Expressive. */
export const FONTS = {
  'Rounded-Regular': require('../../assets/fonts/GoogleSansFlexRounded-Regular.ttf'),
  'Rounded-SemiBold': require('../../assets/fonts/GoogleSansFlexRounded-SemiBold.ttf'),
  'Rounded-ExtraBold': require('../../assets/fonts/GoogleSansFlexRounded-ExtraBold.ttf'),
};

export type Weight = 'Regular' | 'SemiBold' | 'ExtraBold';
export const font = (weight: Weight) => ({ fontFamily: `Rounded-${weight}` });
