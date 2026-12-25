import type { IconName } from './glyphs';

export type ButtonProps = {
  label: string;
  onPress: () => void;
  color?: string;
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
  disabled?: boolean;
};

export type FabProps = { icon: IconName; label: string; onPress: () => void };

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
