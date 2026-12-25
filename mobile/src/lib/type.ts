import { Platform } from 'react-native';

export type TextSize = 'emoji' | 'display' | 'headline' | 'title' | 'name' | 'body' | 'chat' | 'small' | 'tiny';

/**
 * Every text in the app has one of these sizes, as [size, line height]. On Android they are display
 * medium, headline large and small, title large and body large, medium and small of Material 3. On iOS they are
 * an extra large title, large title, title 1, title 3, body, subheadline and footnote.
 *
 * Messages are read for longer than anything else, so on Android they are a little larger, and the
 * name above them is close to their size.
 */
export const TYPE: Record<TextSize, [number, number]> = Platform.OS === 'android'
  ? { emoji: [45, 52], display: [32, 40], headline: [24, 32], title: [22, 28], name: [19, 26], body: [16, 24], chat: [17, 25], small: [14, 20], tiny: [12, 16] }
  : { emoji: [44, 52], display: [34, 41], headline: [28, 34], title: [20, 25], name: [20, 25], body: [17, 22], chat: [17, 22], small: [15, 20], tiny: [13, 18] };
