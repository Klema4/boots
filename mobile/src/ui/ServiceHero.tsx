import type { ReactNode } from 'react';
import { View } from 'react-native';
import { useTheme } from '../lib/theme';
import { Icon } from './icons';
import { Logo } from './Logo';
import { Card, CardBody, T } from './kit';

/** The mark and name of a service at the top of its screen. */
export function ServiceHero({ id, name, color, off, children }: {
  id: string; name: string; color?: string; off?: boolean; children?: ReactNode;
}) {
  return (
    <View style={{ alignItems: 'center', gap: 8, paddingTop: 4, paddingBottom: 12, paddingHorizontal: 12 }}>
      <Logo id={id} name={name} color={color} size={84} off={off} />
      <T bold size="headline" accessibilityRole="header" style={{ marginTop: 6, textAlign: 'center' }}>{name}</T>
      {children}
    </View>
  );
}

/** What bots can do with a service. Actions that change something wait for the permission. */
export function Abilities({ read = [], write = [], allowed }: { read?: string[]; write?: string[]; allowed: boolean }) {
  const theme = useTheme();
  if (!read.length && !write.length) return null;
  const line = (text: string, on: boolean) => (
    <View key={text} style={{ flexDirection: 'row', gap: 12, alignItems: 'center' }}>
      <Icon name={on ? 'check' : 'close'} size={18} color={on ? theme.green : theme.muted} />
      <T size="small" color={on ? theme.text : theme.muted} style={{ flex: 1 }}>{text}</T>
    </View>
  );
  return (
    <Card>
      <CardBody>
        {read.map((text) => line(text, true))}
        {write.map((text) => line(text, allowed))}
        {write.length > 0 && !allowed && <T size="tiny" color={theme.muted}>Turn on “Allow changes” for the rest.</T>}
      </CardBody>
    </Card>
  );
}
