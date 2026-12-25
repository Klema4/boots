import type { ReactNode } from 'react';
import type { Tones } from '../lib/theme';

export type ChatHeaderProps = {
  tones: Tones;
  /** Draws the bot in the given size. */
  avatar: (size: number) => ReactNode;
  name: string;
  /** What the bot is doing right now. */
  activity: string | null;
  onOpen?: () => void;
  right: ReactNode;
};
