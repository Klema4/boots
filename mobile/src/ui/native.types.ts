import type { Tones } from '../lib/theme';
import type { IconName } from './glyphs';

export type ButtonProps = {
  label: string;
  onPress: () => void;
  color?: string;
  /** Android only: a plain button in the colors of a bot. */
  tones?: Tones;
  kind?: 'filled' | 'plain' | 'danger';
  busy?: boolean;
  disabled?: boolean;
  icon?: IconName;
  /** Fills the width of its container, which is the default. */
  wide?: boolean;
};

export type IconButtonProps = {
  icon: IconName;
  label: string;
  onPress: () => void;
  color?: string;
  size?: number;
  background?: string;
  /** The most important button of a bar. */
  main?: boolean;
  disabled?: boolean;
};

export type FabProps = { icon: IconName; label: string; onPress: () => void };

/** One of a few choices, side by side. */
export type SegmentsProps = { options: string[]; selected: number; onSelect: (index: number) => void; tones: Tones };

export type ChipProps = { label: string; selected: boolean; onPress: () => void };

export type SwitchProps = {
  label: string;
  value: boolean;
  onChange: (value: boolean) => void;
  color?: string;
  disabled?: boolean;
};

export type SheetAction = { label: string; icon?: IconName; danger?: boolean; onPress: () => void };
export type Reaction = { emoji: string; selected: boolean; onPress: () => void };
export type Sheet = { title?: string; actions: SheetAction[]; reactions?: Reaction[]; confirm?: boolean };
export type SheetProps = { open: Sheet | null; onClose: () => void };
