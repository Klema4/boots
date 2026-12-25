// Material 3 Expressive, drawn by Jetpack Compose. Every Host applies MaterialExpressiveTheme.
import {
  AlertDialog, Button as ComposeButton, Column, ExtendedFloatingActionButton, FilledIconButton, FilledTonalButton,
  Host, Icon as ComposeIcon, IconButton as ComposeIconButton, ListItem, LoadingIndicator, ModalBottomSheet, OutlinedButton, Row,
  Spacer, Switch, Text, TextButton, type ModalBottomSheetRef,
} from '@expo/ui/jetpack-compose';
import {
  clickable, fillMaxWidth, height, padding, semantics, size as sized, verticalScroll, width,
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
import brain from '@expo/material-symbols/bookmark.xml';
import trash from '@expo/material-symbols/delete.xml';
import copy from '@expo/material-symbols/content_copy.xml';
import play from '@expo/material-symbols/play_arrow.xml';
import pause from '@expo/material-symbols/pause.xml';
import keyboard from '@expo/material-symbols/keyboard.xml';
import search from '@expo/material-symbols/search.xml';
import link from '@expo/material-symbols/link.xml';
import { useRef } from 'react';
import { View } from 'react-native';
import { inkOn, SEED, theme } from '../lib/theme';
import type { IconName } from './glyphs';
import type { ButtonProps, FabProps, IconButtonProps, SheetProps, SwitchProps } from './native.types';

const XML: Record<IconName, number> = {
  back, next, down, plus, close, send, stop, check, chat, clock, plug, gear, history, image, camera, computer, brain, trash, copy, play, pause, keyboard, search, link,
};
const scheme = { colorScheme: 'dark', seedColor: SEED } as const;

function Glyph({ name, color, size = 24, label }: { name: IconName; color?: string; size?: number; label?: string }) {
  return <ComposeIcon source={XML[name]} size={size} tint={color} contentDescription={label} />;
}

export function Button({ label, onPress, color = theme.accent, kind = 'filled', busy, disabled, icon, wide = true }: ButtonProps) {
  const Shape = { filled: ComposeButton, plain: FilledTonalButton, danger: OutlinedButton }[kind];
  const ink = kind === 'filled' ? inkOn(color) : kind === 'danger' ? theme.red : undefined;
  const colors =
    kind === 'filled' ? { containerColor: color, contentColor: ink }
    : kind === 'danger' ? { contentColor: ink }
    : undefined;
  return (
    <Host {...scheme} matchContents={wide ? { vertical: true } : true} style={wide ? { width: '100%' } : undefined}>
      <Shape
        onClick={busy ? undefined : onPress}
        enabled={!disabled}
        colors={colors}
        modifiers={wide ? [fillMaxWidth(), height(56)] : [height(48)]}
      >
        {busy ? <LoadingIndicator color={ink} modifiers={[sized(28, 28)]} /> : (
          <>
            {icon && <Glyph name={icon} color={disabled ? undefined : ink} size={20} />}
            {icon && <Spacer modifiers={[width(8)]} />}
            <Text maxLines={1} overflow="ellipsis" style={{ typography: wide ? 'titleMedium' : 'labelLarge' }}>{label}</Text>
          </>
        )}
      </Shape>
    </Host>
  );
}

export function IconButton({ icon, label, onPress, color, size = 24, background, disabled }: IconButtonProps) {
  const Shape = background ? FilledIconButton : ComposeIconButton;
  return (
    <Host {...scheme} matchContents>
      <Shape
        onClick={onPress}
        enabled={!disabled}
        colors={{ containerColor: background, contentColor: color ?? theme.text }}
        modifiers={[sized(48, 48), semantics({ contentDescription: label })]}
      >
        <Glyph name={icon} size={size} color={disabled ? undefined : (color ?? theme.text)} />
      </Shape>
    </Host>
  );
}

/** The main action of a screen floats above the content. */
export function Fab({ icon, label, onPress }: FabProps) {
  return (
    <View style={{ position: 'absolute', right: 16, bottom: 16 }}>
      <Host {...scheme} matchContents>
        {/* Compose hides the text of this button from screen readers, so the icon carries the label. */}
        <ExtendedFloatingActionButton expanded onClick={onPress}>
          <ExtendedFloatingActionButton.Icon><Glyph name={icon} label={label} /></ExtendedFloatingActionButton.Icon>
          <ExtendedFloatingActionButton.Text><Text>{label}</Text></ExtendedFloatingActionButton.Text>
        </ExtendedFloatingActionButton>
      </Host>
    </View>
  );
}
export const HAS_FAB = true;

export function NativeSwitch({ label, value, onChange, color, disabled }: SwitchProps) {
  return (
    <Host {...scheme} matchContents>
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

export function Loader() {
  return (
    <View accessibilityLabel="Loading" style={{ padding: 24, alignItems: 'center' }}>
      <Host {...scheme} matchContents><LoadingIndicator color={theme.accent} modifiers={[sized(56, 56)]} /></Host>
    </View>
  );
}

export function SheetHost({ open, onClose }: SheetProps) {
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
      <Host {...scheme} matchContents>
        <AlertDialog onDismissRequest={onClose}>
          <AlertDialog.Title><Text>{action.label}</Text></AlertDialog.Title>
          <AlertDialog.Text><Text>{open.title ?? ''}</Text></AlertDialog.Text>
          <AlertDialog.ConfirmButton>
            <TextButton
              colors={{ contentColor: theme.red }}
              onClick={() => {
                onClose();
                action.onPress();
              }}
            >
              <Text>{action.label}</Text>
            </TextButton>
          </AlertDialog.ConfirmButton>
          <AlertDialog.DismissButton>
            <TextButton onClick={onClose}><Text>Cancel</Text></TextButton>
          </AlertDialog.DismissButton>
        </AlertDialog>
      </Host>
    );
  }
  return (
    <Host {...scheme} matchContents>
      <ModalBottomSheet ref={sheet} onDismissRequest={onClose}>
        <Column modifiers={[fillMaxWidth(), verticalScroll(), padding(8, 0, 8, 16)]}>
          {open.title && (
            <Text style={{ typography: 'titleLarge' }} modifiers={[padding(16, 0, 16, 12)]}>{open.title}</Text>
          )}
          {open.reactions && (
            <Row horizontalArrangement="spaceEvenly" modifiers={[fillMaxWidth(), padding(0, 0, 0, 8)]}>
              {open.reactions.map((reaction) => (
                <FilledIconButton
                  key={reaction.emoji}
                  colors={{ containerColor: reaction.selected ? theme.selected : theme.raised }}
                  onClick={() => run(reaction.onPress)}
                  modifiers={[sized(56, 56), semantics({ contentDescription: `React with ${reaction.emoji}` })]}
                >
                  <Text style={{ fontSize: 24 }}>{reaction.emoji}</Text>
                </FilledIconButton>
              ))}
            </Row>
          )}
          {open.actions.map((action, i) => {
            const ink = action.danger ? theme.red : undefined;
            return (
              <ListItem
                key={i}
                colors={{ containerColor: '#00000000', contentColor: ink, leadingContentColor: ink }}
                modifiers={[clickable(() => run(action.onPress))]}
              >
                <ListItem.HeadlineContent><Text maxLines={2}>{action.label}</Text></ListItem.HeadlineContent>
                {action.icon && <ListItem.LeadingContent><Glyph name={action.icon} color={ink} /></ListItem.LeadingContent>}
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
