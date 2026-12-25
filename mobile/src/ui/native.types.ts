import type { Tones } from '../lib/theme';
import type { IconName } from './glyphs';

export type ButtonProps = {
  label: string;
  onPress: () => void;
  color?: string;
  /** Android only: a plain button in the colors of a bot. */
  tones?: Tones;
  kind?: 'filled' | 'plain' | 'danger';
  /** One of the chosen answers. It is drawn with another shape. */
  selected?: boolean;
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

export type NavToolbarProps = { tabs: [string, string, IconName][]; selected: number; onSelect: (index: number) => void };

/** One of a few choices, side by side. */
export type SegmentsProps = { options: string[]; selected: number; onSelect: (index: number) => void; tones?: Tones };

/** A choice from `steps` sizes, counted from 0. */
export type SizeSliderProps = { steps: number; value: number; onChange: (value: number) => void };

export type ChipProps = { label: string; selected: boolean; onPress: () => void };

export type SwitchProps = {
  label: string;
  value: boolean;
  onChange: (value: boolean) => void;
  color?: string;
  disabled?: boolean;
};

export type SheetAction = {
  label: string;
  icon?: IconName;
  danger?: boolean;
  onPress: () => void;
  /** What it does, in a few words. The system menu of iOS has no room for it. */
  hint?: string;
  /** The one that is open now. */
  selected?: boolean;
  /** One of the large buttons at the top. */
  tile?: boolean;
};
export type Reaction = { emoji: string; selected: boolean; onPress: () => void };
export type Sheet = { title?: string; actions: SheetAction[]; reactions?: Reaction[]; confirm?: boolean };
export type SheetProps = { open: Sheet | null; onClose: () => void };
