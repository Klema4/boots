// Material 3 Expressive, drawn by Jetpack Compose. Every Host applies MaterialExpressiveTheme.
import {
  AlertDialog, Column, FilterChip, Host as ComposeHost, Icon as ComposeIcon, ListItem,
  LoadingIndicator, ModalBottomSheet, Row, Slider, Spacer, Switch, Text, TextButton, type ModalBottomSheetRef,
} from '@expo/ui/jetpack-compose';
import {
  Shapes, clickable, clip, fillMaxWidth, height, padding, semantics, size as sized, verticalScroll, weight, width,
} from '@expo/ui/jetpack-compose/modifiers';
import back from '@expo/material-symbols/arrow_back.xml';
import next from '@expo/material-symbols/chevron_right.xml';
import down from '@expo/material-symbols/keyboard_arrow_down.xml';
import plus from '@expo/material-symbols/add.xml';
import close from '@expo/material-symbols/close.xml';
import send from '@expo/material-symbols/arrow_upward.xml';
import stop from '@expo/material-symbols/stop.xml';
import check from '@expo/material-symbols/check.xml';
import chat from '@expo/material-symbols/chat_bubble.xml';
import clock from '@expo/material-symbols/schedule.xml';
import plug from '@expo/material-symbols/extension.xml';
import gear from '@expo/material-symbols/tune.xml';
import history from '@expo/material-symbols/history.xml';
import image from '@expo/material-symbols/image.xml';
import camera from '@expo/material-symbols/photo_camera.xml';
import computer from '@expo/material-symbols/desktop_windows.xml';
import vault from '@expo/material-symbols/key.xml';
import show from '@expo/material-symbols/visibility.xml';
import hide from '@expo/material-symbols/visibility_off.xml';
import brain from '@expo/material-symbols/bookmark.xml';
import trash from '@expo/material-symbols/delete.xml';
import reply from '@expo/material-symbols/reply.xml';
import copy from '@expo/material-symbols/content_copy.xml';
import play from '@expo/material-symbols/play_arrow.xml';
import pause from '@expo/material-symbols/pause.xml';
import keyboard from '@expo/material-symbols/keyboard.xml';
import search from '@expo/material-symbols/search.xml';
import link from '@expo/material-symbols/link.xml';
import palette from '@expo/material-symbols/palette.xml';
import { useFocusEffect } from 'expo-router';
import { useCallback, useRef, useSyncExternalStore, type ComponentProps } from 'react';
import { View } from 'react-native';
import { useSafeAreaInsets } from 'react-native-safe-area-context';
import { inkOn, useLook, useTheme } from '../lib/theme';
import { ConnectedButtons, MorphButton, MorphIconButton, NavToolbar as NativeToolbar } from './expressive';
import type { IconName } from './glyphs';
import type {
  ButtonProps, ChipProps, FabProps, IconButtonProps, NavToolbarProps, SegmentsProps, SheetProps, SizeSliderProps, SwitchProps,
} from './native.types';

const XML: Record<IconName, number> = {
  back, next, down, plus, close, send, stop, check, chat, clock, plug, gear, history, image, camera, computer, vault, show, hide, brain, trash, reply, copy, play, pause, keyboard, search, link, palette,
};

function Host(props: ComponentProps<typeof ComposeHost>) {
  const { scheme, seed, native } = useLook();
  return <ComposeHost colorScheme={scheme} seedColor={seed} colorOverrides={native} {...props} />;
}

function Glyph({ name, color, size = 24, label }: { name: IconName; color?: string; size?: number; label?: string }) {
  return <ComposeIcon source={XML[name]} size={size} tint={color} contentDescription={label} />;
}

export function Button({ label, onPress, color, kind = 'filled', busy, disabled, icon, wide = true, tones, selected }: ButtonProps) {
  const { theme, text } = useLook();
  const fill = color ?? theme.accent;
  const [container, ink] = {
    filled: [fill, color ? inkOn(fill) : theme.onAccent],
    plain: tones ? [tones.bubble, tones.onBubble] : [theme.selected, theme.onSelected],
    danger: ['#00000000', theme.red],
  }[kind];
  return (
    <Host matchContents={wide ? { vertical: true } : true} style={wide ? { width: '100%' } : undefined}>
      <MorphButton
        container={container}
        content={ink}
        outline={kind === 'danger' ? theme.border : undefined}
        height={wide ? 56 : 48}
        wide={wide}
        square={!!selected}
        enabled={!disabled}
        onButtonPressed={busy ? undefined : onPress}
      >
        {busy ? <LoadingIndicator color={ink} modifiers={[sized(28, 28)]} /> : (
          <>
            {icon && <Glyph name={icon} color={disabled ? undefined : ink} size={20} />}
            {icon && <Spacer modifiers={[width(8)]} />}
            <Text maxLines={1} overflow="ellipsis" style={text(wide ? 'body' : 'small', 'SemiBold')}>{label}</Text>
          </>
        )}
      </MorphButton>
    </Host>
  );
}

export function IconButton({ icon, label, onPress, color, size = 24, background, disabled, main }: IconButtonProps) {
  const theme = useTheme();
  const ink = color ?? theme.text;
  return (
    <Host matchContents>
      <MorphIconButton
        container={background}
        content={ink}
        width={main ? 60 : 48}
        height={main ? 56 : 48}
        square={!!main}
        enabled={!disabled}
        label={label}
        onButtonPressed={onPress}
      >
        <Glyph name={icon} size={size} color={disabled ? undefined : ink} />
      </MorphIconButton>
    </Host>
  );
}

let action: FabProps | null = null;
const watchers = new Set<() => void>();
const showAction = (next: FabProps | null) => {
  action = next;
  watchers.forEach((changed) => changed());
};

/** The main action of a tab. It is drawn next to the toolbar while the tab is open. */
export function Fab({ icon, label, onPress }: FabProps) {
  const press = useRef(onPress);
  press.current = onPress;
  useFocusEffect(useCallback(() => {
    const mine = { icon, label, onPress: () => press.current() };
    showAction(mine);
    return () => {
      // The next tab may have shown its own already.
      if (action === mine) showAction(null);
    };
  }, [icon, label]));
  return null;
}

/** Moves between the main screens. Their names are for screen readers, and at the top of each one. */
export function NavToolbar({ tabs, selected, onSelect }: NavToolbarProps) {
  const theme = useTheme();
  const fab = useSyncExternalStore((changed) => {
    watchers.add(changed);
    return () => void watchers.delete(changed);
  }, () => action);
  return (
    <Host style={{ width: '100%', height: TOOLBAR }}>
      <NativeToolbar
        labels={tabs.map(([, label]) => label)}
        selected={selected}
        action={fab?.label}
        container={theme.raised}
        content={theme.secondary}
        selectedContainer={theme.selected}
        selectedContent={theme.onSelected}
        actionContainer={theme.accent}
        actionContent={theme.onAccent}
        onChoose={({ nativeEvent }) => onSelect(nativeEvent.index)}
        onAction={() => fab?.onPress()}
      >
        {tabs.map(([name, , icon], i) => (
          <Glyph key={name} name={icon} color={i === selected ? theme.onSelected : theme.secondary} />
        ))}
        <Glyph key="action" name={fab?.icon ?? 'plus'} color={theme.onAccent} />
      </NativeToolbar>
    </Host>
  );
}
/** The toolbar is 64 high. The rest is room for the button next to it and the shadow. */
const TOOLBAR = 80;
/** The space that the toolbar covers at the end of a tab. */
export const useTabInset = () => useSafeAreaInsets().bottom + TOOLBAR + 16;
export const HAS_FAB = true;
export const useSideInsets = () => ({ left: 0, right: 0 });

export function NativeSwitch({ label, value, onChange, color, disabled }: SwitchProps) {
  return (
    <Host matchContents>
      <Switch
        value={value}
        enabled={!disabled}
        onCheckedChange={onChange}
        colors={color ? { checkedTrackColor: color, checkedThumbColor: inkOn(color), checkedIconColor: color } : undefined}
        modifiers={[semantics({ contentDescription: label })]}
      >
        {value ? <Switch.ThumbContent><Glyph name="check" size={16} color={color} /></Switch.ThumbContent> : null}
      </Switch>
    </Host>
  );
}

export function Chip({ label, selected, onPress }: ChipProps) {
  const { text } = useLook();
  return (
    <Host matchContents>
      <FilterChip selected={selected} onClick={onPress}>
        <FilterChip.Label><Text style={text('small', 'SemiBold')}>{label}</Text></FilterChip.Label>
        {selected ? <FilterChip.LeadingIcon><Glyph name="check" size={18} /></FilterChip.LeadingIcon> : null}
      </FilterChip>
    </Host>
  );
}

/** A connected button group. The selected button becomes round on a spring. */
export function Segments({ options, selected, onSelect, tones }: SegmentsProps) {
  const { theme, text } = useLook();
  return (
    <Host matchContents={{ vertical: true }} style={{ width: '100%' }}>
      <ConnectedButtons
        selected={selected}
        container={theme.raised}
        content={theme.secondary}
        selectedContainer={tones?.mine ?? theme.accent}
        selectedContent={tones?.onMine ?? theme.onAccent}
        onChoose={({ nativeEvent }) => onSelect(nativeEvent.index)}
      >
        {options.map((option) => (
          <Text key={option} maxLines={1} overflow="ellipsis" style={text('small', 'SemiBold')}>{option}</Text>
        ))}
      </ConnectedButtons>
    </Host>
  );
}

export function SizeSlider({ steps, value, onChange }: SizeSliderProps) {
  const theme = useTheme();
  return (
    <Host matchContents={{ vertical: true }} style={{ flex: 1 }}>
      <Slider
        value={value}
        min={0}
        max={steps - 1}
        steps={steps - 2}
        onValueChange={(next) => Math.round(next) !== value && onChange(Math.round(next))}
        colors={{ inactiveTrackColor: theme.selected }}
      />
    </Host>
  );
}

export function Loader({ color }: { color?: string }) {
  const theme = useTheme();
  return (
    <View accessibilityLabel="Loading" style={{ padding: 24, alignItems: 'center' }}>
      <Working color={color ?? theme.accent} size={56} />
    </View>
  );
}

/** A shape that keeps changing while something is being prepared. */
export function Working({ color, size }: { color: string; size: number }) {
  return <Host matchContents><LoadingIndicator color={color} modifiers={[sized(size, size)]} /></Host>;
}

/** Sheets and dialogs have a window of their own, so the screen must not make room for them. */
const OVER = { position: 'absolute' } as const;

export function SheetHost({ open, onClose }: SheetProps) {
  const { theme, text } = useLook();
  const insets = useSafeAreaInsets();
  const sheet = useRef<ModalBottomSheetRef>(null);
  if (!open) return null;
  const run = async (action: () => void) => {
    // Let the sheet slide away before anything else opens.
    await sheet.current?.hide().catch(() => {});
    onClose();
    action();
  };
  if (open.confirm) {
    const [action] = open.actions;
    return (
      <Host matchContents style={OVER}>
        <AlertDialog onDismissRequest={onClose}>
          <AlertDialog.Title><Text style={text('title', 'SemiBold')}>{action.label}</Text></AlertDialog.Title>
          <AlertDialog.Text><Text style={text('small')}>{open.title ?? ''}</Text></AlertDialog.Text>
          <AlertDialog.ConfirmButton>
            <TextButton
              colors={{ contentColor: theme.red }}
              onClick={() => {
                onClose();
                action.onPress();
              }}
            >
              <Text style={text('small', 'SemiBold')}>{action.label}</Text>
            </TextButton>
          </AlertDialog.ConfirmButton>
          <AlertDialog.DismissButton>
            <TextButton onClick={onClose}><Text style={text('small', 'SemiBold')}>Cancel</Text></TextButton>
          </AlertDialog.DismissButton>
        </AlertDialog>
      </Host>
    );
  }
  const tiles = open.actions.filter((action) => action.tile);
  const rows = open.actions.filter((action) => !action.tile);
  return (
    <Host matchContents style={OVER}>
      <ModalBottomSheet
        ref={sheet}
        onDismissRequest={onClose}
        containerColor={theme.sheet}
        contentColor={theme.text}
        // It reaches the end of the screen, and the content makes room for the system bar itself.
        contentWindowInsets={{ top: insets.top }}
      >
        <Column horizontalAlignment="center" modifiers={[fillMaxWidth(), verticalScroll(), padding(12, 0, 12, 12 + insets.bottom)]}>
          {open.title && (
            <Text color={theme.text} style={text('title', 'SemiBold')} modifiers={[fillMaxWidth(), padding(12, 0, 12, 12)]}>{open.title}</Text>
          )}
          {open.reactions && (
            <Row horizontalArrangement="spaceEvenly" modifiers={[fillMaxWidth(), padding(0, 0, 0, 12)]}>
              {open.reactions.map((reaction) => (
                <MorphIconButton
                  key={reaction.emoji}
                  container={reaction.selected ? theme.accent : theme.raised}
                  content={theme.text}
                  width={56}
                  height={56}
                  square={reaction.selected}
                  enabled
                  label={`React with ${reaction.emoji}`}
                  onButtonPressed={() => run(reaction.onPress)}
                >
                  <Text style={text('title')}>{reaction.emoji}</Text>
                </MorphIconButton>
              ))}
            </Row>
          )}
          {tiles.length > 0 && (
            <Row horizontalArrangement={{ spacedBy: 8 }} modifiers={[fillMaxWidth(), padding(0, 0, 0, 12)]}>
              {tiles.map((tile) => (
                <Column key={tile.label} modifiers={[weight(1)]}>
                  <MorphButton
                    container={theme.raised}
                    content={theme.text}
                    height={tiles.length > 1 ? 104 : 64}
                    wide
                    square
                    enabled
                    onButtonPressed={() => run(tile.onPress)}
                  >
                    {tiles.length > 1 ? (
                      <Column horizontalAlignment="center">
                        {tile.icon && <Glyph name={tile.icon} color={theme.accent} size={28} />}
                        <Spacer modifiers={[height(8)]} />
                        <Text maxLines={1} color={theme.text} style={text('body', 'SemiBold')}>{tile.label}</Text>
                      </Column>
                    ) : (
                      <>
                        {tile.icon && <Glyph name={tile.icon} color={theme.accent} />}
                        <Spacer modifiers={[width(10)]} />
                        <Text maxLines={1} color={theme.text} style={text('body', 'SemiBold')}>{tile.label}</Text>
                      </>
                    )}
                  </MorphButton>
                </Column>
              ))}
            </Row>
          )}
          {rows.map((action, i) => {
            const ink = action.danger ? theme.red : action.selected ? theme.onSelected : theme.text;
            return (
              <ListItem
                key={i}
                colors={{ containerColor: action.selected ? theme.selected : '#00000000', contentColor: ink, leadingContentColor: ink }}
                modifiers={[clip(Shapes.RoundedCorner(24)), clickable(() => run(action.onPress))]}
              >
                <ListItem.HeadlineContent>
                  <Text maxLines={action.hint ? 1 : 2} overflow="ellipsis" color={ink} style={text('body', 'SemiBold')}>{action.label}</Text>
                </ListItem.HeadlineContent>
                {action.hint && (
                  <ListItem.SupportingContent>
                    <Text color={action.selected ? ink : theme.secondary} style={text('small')}>{action.hint}</Text>
                  </ListItem.SupportingContent>
                )}
                {action.icon && <ListItem.LeadingContent><Glyph name={action.icon} color={ink} /></ListItem.LeadingContent>}
                {action.selected && <ListItem.TrailingContent><Glyph name="check" color={ink} label="Open now" /></ListItem.TrailingContent>}
              </ListItem>
            );
          })}
        </Column>
      </ModalBottomSheet>
    </Host>
  );
}

/** Material uses solid tonal surfaces where iOS uses glass. */
export { View as Glass } from 'react-native';
export const FLOATING_BARS = false;
