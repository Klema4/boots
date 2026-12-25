import type { ReactNode } from 'react';
import type { Tones } from '../lib/theme';

export type BotRowProps = {
  avatar: (size: number) => ReactNode;
  tones: Tones;
  name: string;
  shared: boolean;
  preview: string;
  /** When the bot wrote last. Older servers do not send it. */
  time?: string;
  onPress: () => void;
  onLongPress: () => void;
};
