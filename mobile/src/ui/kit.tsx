import {
  type ComponentRef, Children, Fragment, createContext, useCallback, useContext, useMemo, useRef, useState, type ReactNode,
} from 'react';
import {
  Platform, Pressable, RefreshControl, ScrollView, StyleSheet, TextInput, View,
  type RefreshControlProps, type StyleProp, type TextInputProps, type ViewStyle,
} from 'react-native';
import { KeyboardAvoidingView } from 'react-native-keyboard-controller';
import Animated from 'react-native-reanimated';
import { useSafeAreaInsets } from 'react-native-safe-area-context';
import { makeStyles, useLook, useTheme } from '../lib/theme';
import { message } from '../lib/session';
import { Cookie } from './Cookie';
import { Header, type HeaderProps } from './Header';
import { Icon, type IconName } from './icons';
import { Morph, useEntrance } from './motion';
import { T } from './text';
import { Button, NativeSwitch, SheetHost, useSideInsets, useTabInset } from './native';
import type { Reaction, Sheet, SheetAction } from './native.types';

export { Header, useHeaderInset } from './Header';
export { T } from './text';
export { Button, Chip, Fab, HAS_FAB, IconButton, Loader as Loading, Segments, SizeSlider, useTabInset } from './native';

const ANDROID = Platform.OS === 'android';

/** Forms stay in the middle of a large screen. */
const COLUMN = { width: '100%', maxWidth: 640, alignSelf: 'center' } as const;

/** A screen with a header and content that scrolls above the keyboard. */
export function Screen({
  children, footer, refresh, tab, full, ...header
}: HeaderProps & {
  children: ReactNode;
  footer?: ReactNode;
  /** One of the main screens, with the toolbar over its end. */
  tab?: boolean;
  /** Uses the whole width of a large screen. */
  full?: boolean;
  refresh?: React.ComponentProps<typeof ScrollView>['refreshControl'];
}) {
  const insets = useSafeAreaInsets();
  const tabInset = useTabInset();
  const theme = useTheme();
  const column = !ANDROID && !tab && !full && COLUMN;
  return (
    <View style={{ flex: 1, backgroundColor: theme.bg }}>
      <Header {...header} />
      <KeyboardAvoidingView behavior="padding" style={{ flex: 1 }}>
        <ScrollView
          keyboardShouldPersistTaps="handled"
          contentInsetAdjustmentBehavior="automatic"
          refreshControl={refresh}
          contentContainerStyle={[{ flexGrow: 1, padding: 16, paddingBottom: tab && ANDROID ? tabInset : 24 + (footer ? 0 : insets.bottom), gap: 12 }, column]}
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

/** How many there are, for the line under a title. */
export const count = (n: number | undefined, thing: string) => (n ? `${n} ${thing}${n === 1 ? '' : 's'}` : undefined);

/** Pulling a list down loads it again. */
export function Refresh({ from, ...props }: { from: { refreshing: boolean; refresh: () => void } } & Partial<RefreshControlProps>) {
  const theme = useTheme();
  return (
    <RefreshControl
      {...props}
      refreshing={from.refreshing}
      onRefresh={from.refresh}
      tintColor={theme.muted}
      colors={[theme.accent]}
      progressBackgroundColor={theme.raised}
    />
  );
}

export function Field({
  label, hint, style, ...props
}: TextInputProps & { label?: string; hint?: string }) {
  const { theme, scheme, appearance } = useLook();
  const styles = useStyles();
  return (
    <View style={{ gap: 6 }}>
      {!!label && <T bold size="small" color={theme.secondary} style={{ marginLeft: 4 }}>{label}</T>}
      <TextInput
        // An open field keeps its old typeface on Android.
        key={appearance.font}
        accessibilityLabel={label}
        placeholderTextColor={theme.muted}
        selectionColor={theme.accent}
        keyboardAppearance={scheme}
        {...props}
        style={[styles.field, props.multiline && { minHeight: 110, textAlignVertical: 'top' }, style]}
      />
      {!!hint && <T size="tiny" color={theme.muted} style={{ marginLeft: 4 }}>{hint}</T>}
    </View>
  );
}

export function SearchField({ value, onChangeText, label }: { value: string; onChangeText: (text: string) => void; label: string }) {
  const { theme, scheme, text } = useLook();
  const styles = useStyles();
  const input = useRef<ComponentRef<typeof TextInput>>(null);
  const clear = () => {
    onChangeText('');
    input.current?.focus();
  };
  return (
    <View style={styles.search}>
      <Icon name="search" size={20} color={theme.muted} />
      <TextInput
        ref={input}
        accessibilityLabel={label}
        placeholder={label}
        placeholderTextColor={theme.muted}
        selectionColor={theme.accent}
        keyboardAppearance={scheme}
        autoCorrect={false}
        autoCapitalize="none"
        returnKeyType="search"
        value={value}
        onChangeText={onChangeText}
        style={{ flex: 1, color: theme.text, ...text('body'), lineHeight: undefined, paddingVertical: 12 }}
      />
      {!!value && (
        <Pressable accessibilityRole="button" accessibilityLabel="Clear" hitSlop={14} onPress={clear}>
          <Icon name="close" size={18} color={theme.muted} />
        </Pressable>
      )}
    </View>
  );
}

/** Free content inside a card. */
export function CardBody({ children }: { children: ReactNode }) {
  return <View style={[useSegment(), { padding: 16, gap: 12 }]}>{children}</View>;
}

/** Rows inside take the color of the card, if it has one. */
const CardColor = createContext<string | undefined>(undefined);

export function Card({ children, style, color }: { children: ReactNode; style?: StyleProp<ViewStyle>; color?: string }) {
  const styles = useStyles();
  return (
    <CardColor value={color}>
    <View style={[styles.card, !ANDROID && !!color && { backgroundColor: color }, style]}>
      {ANDROID ? children : Children.toArray(children).map((child, i) => (
        <Fragment key={i}>{i > 0 && <View style={styles.separator} />}{child}</Fragment>
      ))}
    </View>
    </CardColor>
  );
}

/** Expressive lists are separate segments, iOS lists are one surface. */
const SEGMENT = 6;
const CARD = ANDROID ? 28 : 26;

function useSegment() {
  const color = useContext(CardColor);
  const theme = useTheme();
  return ANDROID ? { backgroundColor: color ?? theme.recessed, borderRadius: SEGMENT } : undefined;
}

/** A card in a long list, where every row is drawn on its own. */
export function CardRow({ first, last, children }: { first: boolean; last: boolean; children: ReactNode }) {
  const theme = useTheme();
  const styles = useStyles();
  const top = first ? CARD : 0;
  const bottom = last ? CARD : 0;
  return (
    <View
      style={{
        marginHorizontal: 16, marginBottom: ANDROID && !last ? 3 : 0, overflow: 'hidden',
        backgroundColor: ANDROID ? undefined : theme.recessed,
        borderTopLeftRadius: top, borderTopRightRadius: top, borderBottomLeftRadius: bottom, borderBottomRightRadius: bottom,
      }}
    >
      {!ANDROID && !first && <View style={styles.separator} />}
      {children}
    </View>
  );
}

/** The name of a group above a card. */
export function Heading({ children }: { children: string }) {
  const theme = useTheme();
  return (
    <T accessibilityRole="header" size="small" bold color={theme.secondary} style={{ marginTop: 12, marginBottom: -4, marginLeft: 4 }}>
      {children}
    </T>
  );
}

export function Row({
  title, subtitle, left, right, onPress, onLongPress, lines = 1, tag, note, tone,
}: {
  title: string;
  subtitle?: string | null;
  left?: ReactNode;
  right?: ReactNode;
  onPress?: () => void;
  onLongPress?: () => void;
  lines?: number;
  /** A short note after the title. */
  tag?: string;
  /** On the right of the title, for example a time. */
  note?: string;
  /** The color of the subtitle. */
  tone?: string;
}) {
  const theme = useTheme();
  const styles = useStyles();
  const segment = useSegment();
  const press = {
    accessibilityRole: onPress ? 'button' as const : undefined, disabled: !onPress && !onLongPress, onPress, onLongPress,
  };
  const content = (
    <>
      {left}
      <View style={{ flex: 1, gap: 1 }}>
        <View style={{ flexDirection: 'row', alignItems: 'center', gap: 8 }}>
          <T bold numberOfLines={1} style={{ flexShrink: 1 }}>{title}</T>
          {!!tag && <T bold size="tiny" color={theme.secondary} style={styles.tag}>{tag}</T>}
          {!!note && <T size="small" color={theme.muted} style={{ marginLeft: 'auto' }}>{note}</T>}
        </View>
        {!!subtitle && <T size="small" color={tone ?? theme.secondary} numberOfLines={lines}>{subtitle}</T>}
      </View>
      {right !== undefined ? right : (onPress && <Icon name="next" size={ANDROID ? 18 : 13} color={theme.muted} />)}
    </>
  );
  return segment ? (
    <Morph {...press} radius={SEGMENT} held={24} color={segment.backgroundColor} style={styles.row}>{content}</Morph>
  ) : (
    <Pressable {...press} style={({ pressed }) => [styles.row, pressed && { backgroundColor: theme.cardPressed }]}>{content}</Pressable>
  );
}

export function Toggle({
  label, hint, value, onChange, color, disabled, left,
}: {
  label: string;
  left?: ReactNode;
  hint?: string;
  value: boolean;
  onChange: (value: boolean) => void;
  color?: string;
  disabled?: boolean;
}) {
  const theme = useTheme();
  const styles = useStyles();
  return (
    <View style={[styles.toggle, useSegment()]}>
      {left}
      <View style={{ flex: 1 }}>
        <T bold>{label}</T>
        {!!hint && <T size="small" color={theme.secondary}>{hint}</T>}
      </View>
      <NativeSwitch label={label} value={value} onChange={onChange} color={color} disabled={disabled} />
    </View>
  );
}

/** Fills an empty screen: what belongs here, and what to do about it. */
export function Empty({
  icon, title, children, action,
}: {
  icon: IconName;
  title: string;
  children?: ReactNode;
  action?: { label: string; busy?: boolean; onPress: () => void };
}) {
  const theme = useTheme();
  const styles = useStyles();
  return (
    <View style={styles.empty}>
      {ANDROID
        ? <Cookie color={theme.selected} size={132}><Icon name={icon} size={52} color={theme.accent} /></Cookie>
        : <Icon name={icon} size={52} color={theme.muted} />}
      <T bold size="title" style={{ textAlign: 'center', marginTop: 12 }}>{title}</T>
      {!!children && <T size="small" color={theme.secondary} style={{ textAlign: 'center' }}>{children}</T>}
      {action && (
        <View style={{ marginTop: 12 }}>
          <Button wide={false} kind="plain" label={action.label} busy={action.busy} onPress={action.onPress} />
        </View>
      )}
    </View>
  );
}

/** For a screen that could not be loaded. */
export function Failed({ from }: { from: { error: string | null; refreshing: boolean; refresh: () => unknown } }) {
  return (
    <Empty icon="link" title="Could not load this" action={{ label: 'Try again', busy: from.refreshing, onPress: from.refresh }}>
      {from.error}
    </Empty>
  );
}

export function Notice({ children, error }: { children: string; error?: boolean }) {
  const theme = useTheme();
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
  const sides = useSideInsets();
  const styles = useStyles();
  const entrance = useEntrance();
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
        <View pointerEvents="none" style={{ position: 'absolute', top: insets.top + 64, ...sides, alignItems: 'center' }}>
          <Animated.View {...entrance} accessibilityLiveRegion="polite" style={styles.toast}>
            <T size="small">{text}</T>
          </Animated.View>
        </View>
      )}
    </UiContext.Provider>
  );
}

const useStyles = makeStyles(({ theme, text }) => ({
  field: {
    backgroundColor: ANDROID ? theme.raised : theme.card, color: theme.text, borderRadius: 18,
    paddingHorizontal: 16, paddingVertical: 14, ...text('body'), lineHeight: undefined, minHeight: 56,
  },
  search: {
    flexDirection: 'row', alignItems: 'center', gap: 12, minHeight: ANDROID ? 56 : 46, borderRadius: 28,
    paddingHorizontal: 18, backgroundColor: ANDROID ? theme.raised : theme.card,
  },
  // A little above the middle looks centered.
  empty: { flexGrow: 1, alignItems: 'center', justifyContent: 'center', gap: 6, paddingHorizontal: 32, paddingTop: 24, paddingBottom: 96 },
  card: { borderRadius: CARD, overflow: 'hidden', ...(ANDROID ? { gap: 3 } : { backgroundColor: theme.recessed }) },
  separator: { height: StyleSheet.hairlineWidth, backgroundColor: theme.borderStrong, marginLeft: 16, opacity: 0.6 },
  row: { flexDirection: 'row', alignItems: 'center', gap: 14, padding: 14, minHeight: 64 },
  tag: { paddingHorizontal: 6, borderRadius: 6, overflow: 'hidden', backgroundColor: theme.raised },
  toggle: { flexDirection: 'row', alignItems: 'center', gap: 12, paddingHorizontal: 16, paddingVertical: 8, minHeight: 64 },
  toast: {
    maxWidth: '90%', backgroundColor: theme.raised,
    paddingHorizontal: 18, paddingVertical: 12, borderRadius: 24, borderWidth: ANDROID ? 0 : 1, borderColor: theme.borderStrong,
  },
}));
