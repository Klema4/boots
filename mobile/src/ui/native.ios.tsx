// SwiftUI and UIKit controls. From iOS 26 they are drawn with Liquid Glass, before that in the older system style.
import { Button as SwiftButton, HStack, Host as SwiftHost, Image, Picker, ProgressView, Slider, Text } from '@expo/ui/swift-ui';
import {
  buttonStyle, controlSize, disabled as disable, font, foregroundStyle, frame, pickerStyle, tag, tint,
} from '@expo/ui/swift-ui/modifiers';
import { GlassView, isLiquidGlassAvailable } from 'expo-glass-effect';
import { createContext, use, useEffect, type ComponentProps } from 'react';
import { ActionSheetIOS, ActivityIndicator, Alert, Pressable, Switch, View, type ViewProps } from 'react-native';
import { useSafeAreaInsets } from 'react-native-safe-area-context';
import { inkOn, useLook, useTheme } from '../lib/theme';
import { GLYPHS } from './glyphs';
import { Icon } from './icons';
import { T } from './text';
import type {
  ButtonProps, ChipProps, FabProps, IconButtonProps, NavToolbarProps, SegmentsProps, SheetProps, SizeSliderProps, SwitchProps,
} from './native.types';

const LIQUID = isLiquidGlassAvailable();

function Host(props: ComponentProps<typeof SwiftHost>) {
  return <SwiftHost colorScheme={useLook().scheme} {...props} />;
}

export const InBar = createContext(false);

export function Button({ label, onPress, color: own, kind = 'filled', busy, disabled, icon, wide = true }: ButtonProps) {
  const { theme, text, appearance } = useLook();
  const color = own ?? theme.accent;
  const { fontSize } = text('body');
  const filled = kind === 'filled';
  const ink = disabled ? theme.muted : filled ? inkOn(color) : kind === 'danger' ? theme.red : theme.text;
  const style = filled ? (LIQUID ? 'glassProminent' : 'borderedProminent') : LIQUID ? 'glass' : 'bordered';
  return (
    <Host matchContents={wide ? { vertical: true } : true} style={wide ? { width: '100%', maxWidth: 420, alignSelf: 'center' } : undefined}>
      <SwiftButton
        role={kind === 'danger' ? 'destructive' : 'default'}
        onPress={busy ? undefined : onPress}
        modifiers={[
          buttonStyle(style), controlSize('large'), disable(!!disabled),
          ...(filled ? [tint(color)] : []),
        ]}
      >
        <HStack spacing={8} modifiers={wide ? [frame({ maxWidth: Infinity })] : []}>
          {busy ? <ProgressView /> : icon ? <Image systemName={GLYPHS[icon].ios} size={fontSize} color={ink} /> : <></>}
          <Text modifiers={[foregroundStyle(ink), font({ size: fontSize, weight: 'semibold', design: appearance.font === 'app' ? 'rounded' : 'default' })]}>{label}</Text>
        </HStack>
      </SwiftButton>
    </Host>
  );
}

export function IconButton({ icon, label, onPress, color, size = 20, background, disabled }: IconButtonProps) {
  const theme = useTheme();
  const inBar = use(InBar);
  const Shape = inBar ? View : Glass;
  return (
    <Pressable
      accessibilityRole="button"
      accessibilityLabel={label}
      accessibilityState={{ disabled }}
      disabled={disabled}
      onPress={onPress}
      hitSlop={4}
    >
      <Shape
        {...(Shape === Glass ? { isInteractive: !disabled, tintColor: background } : {})}
        // The glass of the bar adds the rest of the width.
        style={{ width: inBar ? 36 : 44, height: inBar ? 36 : 44, borderRadius: 22, alignItems: 'center', justifyContent: 'center' }}
      >
        <Icon name={icon} size={size} color={disabled ? theme.muted : color} />
      </Shape>
    </Pressable>
  );
}

/** iOS keeps the main action in the header. */
export function Fab(_: FabProps) {
  return null;
}
export const HAS_FAB = false;
/** The system makes room for its own bar. */
export const useTabInset = () => 0;
/** iPhone Duo keeps the clock, the back button and the tabs in a column on one side. Screens have a margin of 16 already. */
export function useSideInsets() {
  const { left, right } = useSafeAreaInsets();
  return { left: Math.max(0, left - 16), right: Math.max(0, right - 16) };
}
export const NavToolbar = (_: NavToolbarProps) => null;

export function NativeSwitch({ label, value, onChange, color, disabled }: SwitchProps) {
  const theme = useTheme();
  return (
    <Switch
      accessibilityLabel={label}
      value={value}
      onValueChange={onChange}
      disabled={disabled}
      trackColor={{ true: color ?? theme.accent }}
      // React Native puts it at the top of a row.
      style={{ alignSelf: 'center' }}
    />
  );
}

export function Chip({ label, selected, onPress }: ChipProps) {
  const theme = useTheme();
  return (
    <Pressable accessibilityRole="button" accessibilityState={{ selected }} onPress={onPress} hitSlop={{ top: 4, bottom: 4 }}>
      <Glass
        // The glass keeps the tint it was created with.
        key={String(selected)}
        isInteractive
        tintColor={selected ? theme.accent : undefined}
        style={{ height: 36, borderRadius: 18, paddingHorizontal: 14, justifyContent: 'center' }}
      >
        <T size="small" bold color={selected ? theme.onAccent : theme.text}>{label}</T>
      </Glass>
    </Pressable>
  );
}

export function Segments({ options, selected, onSelect }: SegmentsProps) {
  return (
    <Host matchContents={{ vertical: true }} style={{ width: '100%' }}>
      <Picker selection={selected} onSelectionChange={onSelect} modifiers={[pickerStyle('segmented')]}>
        {options.map((option, i) => <Text key={option} modifiers={[tag(i)]}>{option}</Text>)}
      </Picker>
    </Host>
  );
}

export function SizeSlider({ steps, value, onChange }: SizeSliderProps) {
  return (
    <Host matchContents={{ vertical: true }} style={{ flex: 1 }}>
      <Slider
        value={value}
        min={0}
        max={steps - 1}
        step={1}
        onValueChange={(next) => Math.round(next) !== value && onChange(Math.round(next))}
      />
    </Host>
  );
}

export function Loader({ color }: { color?: string }) {
  const theme = useTheme();
  return <ActivityIndicator color={color ?? theme.muted} style={{ padding: 32 }} />;
}

export function Working({ color }: { color: string; size: number }) {
  return <ActivityIndicator color={color} />;
}

export function SheetHost({ open, onClose }: SheetProps) {
  const { scheme } = useLook();
  useEffect(() => {
    if (!open) return;
    onClose();
    if (open.confirm) {
      const [action] = open.actions;
      Alert.alert(action.label, open.title, [
        { text: 'Cancel', style: 'cancel' },
        { text: action.label, style: 'destructive', onPress: action.onPress },
      ], { userInterfaceStyle: scheme });
      return;
    }
    const actions = [
      ...(open.reactions ?? []).map((r) => ({ label: r.emoji, selected: r.selected, danger: false, onPress: r.onPress })),
      ...open.actions,
    ];
    ActionSheetIOS.showActionSheetWithOptions(
      {
        title: open.title,
        options: [...actions.map((a) => (a.selected ? `${a.label}  ✓` : a.label)), 'Cancel'],
        cancelButtonIndex: actions.length,
        destructiveButtonIndex: actions.flatMap((a, i) => (a.danger ? [i] : [])),
        userInterfaceStyle: scheme,
      },
      (index) => actions[index]?.onPress(),
    );
  }, [open, onClose, scheme]);
  return null;
}

export function Glass({ style, tintColor, isInteractive, ...props }: ViewProps & { tintColor?: string; isInteractive?: boolean }) {
  const { theme, scheme } = useLook();
  return LIQUID ? (
    <GlassView {...props} colorScheme={scheme} isInteractive={isInteractive} tintColor={tintColor} style={style} />
  ) : (
    <View {...props} style={[{ backgroundColor: tintColor ?? theme.raised }, style]} />
  );
}
/** Bars float over the content, so that the glass has something to refract. */
export const FLOATING_BARS = true;
