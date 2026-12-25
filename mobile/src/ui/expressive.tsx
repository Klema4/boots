// The views of modules/expressive. They must be inside a Host from @expo/ui.
import { requireNativeView } from 'expo';
import type { ComponentType, ReactNode } from 'react';
import type { NativeSyntheticEvent } from 'react-native';

export const MorphButton: ComponentType<{
  container: string;
  content: string;
  outline?: string;
  height: number;
  wide: boolean;
  square: boolean;
  enabled: boolean;
  onButtonPressed?: () => void;
  children: ReactNode;
}> = requireNativeView('BootsExpressive', 'MorphButton');

export const MorphIconButton: ComponentType<{
  container?: string;
  content: string;
  width: number;
  height: number;
  square: boolean;
  enabled: boolean;
  label: string;
  onButtonPressed: () => void;
  children: ReactNode;
}> = requireNativeView('BootsExpressive', 'MorphIconButton');

export const ConnectedButtons: ComponentType<{
  selected: number;
  container: string;
  content: string;
  selectedContainer: string;
  selectedContent: string;
  onChoose: (event: NativeSyntheticEvent<{ index: number }>) => void;
  children: ReactNode;
}> = requireNativeView('BootsExpressive', 'ConnectedButtons');

/** The children are the icons of the tabs, then their names, then the icon of the action. */
export const NavToolbar: ComponentType<{
  labels: string[];
  selected: number;
  action?: string;
  container: string;
  content: string;
  selectedContainer: string;
  selectedContent: string;
  actionContainer: string;
  actionContent: string;
  onChoose: (event: NativeSyntheticEvent<{ index: number }>) => void;
  onAction: () => void;
  children: ReactNode;
}> = requireNativeView('BootsExpressive', 'NavToolbar');
