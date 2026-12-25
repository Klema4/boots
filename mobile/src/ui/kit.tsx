import {
  createContext, useCallback, useContext, useMemo, useRef, useState, type ReactNode,
} from 'react';
import {
  Platform, Pressable, ScrollView, StyleSheet, TextInput, View,
  type StyleProp, type TextInputProps, type ViewStyle,
} from 'react-native';
import { KeyboardAvoidingView } from 'react-native-keyboard-controller';
import Animated, { FadeInDown, FadeOutDown } from 'react-native-reanimated';
import { useSafeAreaInsets } from 'react-native-safe-area-context';
import { theme } from '../lib/theme';
import { message } from '../lib/session';
import { Header, type HeaderProps } from './Header';
import { Icon } from './icons';
import { T } from './text';
import { NativeSwitch, SheetHost } from './native';
import type { Reaction, Sheet, SheetAction } from './native.types';

export { Header, useHeaderInset } from './Header';
export { T } from './text';
export { Button, Fab, HAS_FAB, IconButton, Loader as Loading } from './native';

const ANDROID = Platform.OS === 'android';

/** A screen with a header and content that scrolls above the keyboard. */
export function Screen({
  children, footer, refresh, ...header
}: HeaderProps & {
  children: ReactNode;
  footer?: ReactNode;
  refresh?: React.ComponentProps<typeof ScrollView>['refreshControl'];
}) {
  const insets = useSafeAreaInsets();
  return (
    <View style={{ flex: 1, backgroundColor: theme.bg }}>
      <Header {...header} />
      <KeyboardAvoidingView behavior="padding" style={{ flex: 1 }}>
        <ScrollView
          keyboardShouldPersistTaps="handled"
          contentInsetAdjustmentBehavior="automatic"
          refreshControl={refresh}
          contentContainerStyle={{ padding: 16, paddingBottom: 24 + (footer ? 0 : insets.bottom), gap: 12 }}
        >
          {children}
        </ScrollView>
        {footer && (
          <View style={{ padding: 16, paddingBottom: Math.max(insets.bottom, 16) }}>{footer}</View>
        )}
      </KeyboardAvoidingView>
    </View>
  );
}

export function Field({
  label, hint, style, ...props
}: TextInputProps & { label?: string; hint?: string }) {
  return (
    <View style={{ gap: 6 }}>
      {!!label && <T size="small" color={theme.secondary}>{label}</T>}
      <TextInput
        accessibilityLabel={label}
        placeholderTextColor={theme.muted}
        selectionColor={theme.accent}
        keyboardAppearance="dark"
        {...props}
        style={[styles.field, props.multiline && { minHeight: 110, textAlignVertical: 'top' }, style]}
      />
      {!!hint && <T size="tiny" color={theme.muted}>{hint}</T>}
    </View>
  );
}

/** Free content inside a card. */
export function CardBody({ children }: { children: ReactNode }) {
  return <View style={[styles.segment, { padding: 16, gap: 12 }]}>{children}</View>;
}

export function Card({ children, style }: { children: ReactNode; style?: StyleProp<ViewStyle> }) {
  return <View style={[styles.card, style]}>{children}</View>;
}

export function Row({
  title, subtitle, left, right, onPress, onLongPress, lines = 1,
}: {
  title: string;
  subtitle?: string | null;
  left?: ReactNode;
  right?: ReactNode;
  onPress?: () => void;
  onLongPress?: () => void;
  lines?: number;
}) {
  return (
    <Pressable
      accessibilityRole={onPress ? 'button' : undefined}
      disabled={!onPress && !onLongPress}
      onPress={onPress}
      onLongPress={onLongPress}
      android_ripple={{ color: `${theme.text}1f` }}
      style={({ pressed }) => [styles.row, styles.segment, !ANDROID && pressed && { backgroundColor: theme.cardPressed }]}
    >
      {left}
      <View style={{ flex: 1, gap: 1 }}>
        <T bold numberOfLines={1}>{title}</T>
        {!!subtitle && <T size="small" color={theme.secondary} numberOfLines={lines}>{subtitle}</T>}
      </View>
      {right !== undefined ? right : (onPress && <Icon name="next" size={18} color={theme.muted} />)}
    </Pressable>
  );
}

export function Toggle({
  label, hint, value, onChange, color, disabled,
}: {
  label: string;
  hint?: string;
  value: boolean;
  onChange: (value: boolean) => void;
  color?: string;
  disabled?: boolean;
}) {
  return (
    <View style={[styles.toggle, styles.segment]}>
      <View style={{ flex: 1 }}>
        <T>{label}</T>
        {!!hint && <T size="tiny" color={theme.muted}>{hint}</T>}
      </View>
      <NativeSwitch label={label} value={value} onChange={onChange} color={color} disabled={disabled} />
    </View>
  );
}

export function Notice({ children, error }: { children: string; error?: boolean }) {
  return (
    <T
      size="small"
      color={error ? theme.red : theme.muted}
      style={{ textAlign: 'center', paddingVertical: 12, paddingHorizontal: 16 }}
    >
      {children}
    </T>
  );
}

type Ui = {
  toast: (text: string) => void;
  /** Runs an action and shows its error, if any. */
  attempt: (action: () => Promise<unknown>) => Promise<boolean>;
  sheet: (title: string | undefined, actions: SheetAction[], reactions?: Reaction[]) => void;
  confirm: (title: string, label: string, action: () => void) => void;
};
const UiContext = createContext<Ui | null>(null);

export function useUi() {
  return useContext(UiContext)!;
}

export function UiProvider({ children }: { children: ReactNode }) {
  const insets = useSafeAreaInsets();
  const [text, setText] = useState<string | null>(null);
  const [open, setOpen] = useState<Sheet | null>(null);
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);

  const toast = useCallback((next: string) => {
    clearTimeout(timer.current);
    setText(next);
    timer.current = setTimeout(() => setText(null), 2500 + next.length * 35);
  }, []);
  const closeSheet = useCallback(() => setOpen(null), []);
  const ui = useMemo<Ui>(
    () => ({
      toast,
      attempt: async (action) => {
        try {
          await action();
          return true;
        } catch (e) {
          toast(message(e));
          return false;
        }
      },
      sheet: (title, actions, reactions) => setOpen({ title, actions, reactions }),
      confirm: (title, label, onPress) => setOpen({ title, actions: [{ label, danger: true, onPress }], confirm: true }),
    }),
    [toast],
  );
  return (
    <UiContext.Provider value={ui}>
      {children}
      <SheetHost open={open} onClose={closeSheet} />
      {!!text && (
        <Animated.View
          entering={FadeInDown.duration(180)}
          exiting={FadeOutDown.duration(180)}
          accessibilityLiveRegion="polite"
          pointerEvents="none"
          style={[styles.toast, { top: insets.top + 64 }]}
        >
          <T size="small">{text}</T>
        </Animated.View>
      )}
    </UiContext.Provider>
  );
}

const styles = StyleSheet.create({
  field: {
    backgroundColor: ANDROID ? theme.raised : theme.card, color: theme.text, borderRadius: 16,
    paddingHorizontal: 16, paddingVertical: 14, fontSize: 16, minHeight: 56,
  },
  // Expressive lists are separate segments, iOS lists are one surface.
  card: ANDROID
    ? { borderRadius: 24, gap: 2, overflow: 'hidden' }
    : { borderRadius: 26, overflow: 'hidden', backgroundColor: theme.recessed },
  segment: ANDROID ? { backgroundColor: theme.recessed, borderRadius: 6 } : {},
  row: { flexDirection: 'row', alignItems: 'center', gap: 14, padding: 14, minHeight: 64 },
  toggle: { flexDirection: 'row', alignItems: 'center', gap: 12, paddingHorizontal: 16, paddingVertical: 8, minHeight: 64 },
  toast: {
    position: 'absolute', alignSelf: 'center', maxWidth: '90%', backgroundColor: theme.raised,
    paddingHorizontal: 16, paddingVertical: 11, borderRadius: 20, borderWidth: 1, borderColor: theme.borderStrong,
  },
});
