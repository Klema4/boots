import { Redirect } from 'expo-router';
import { NativeTabs } from 'expo-router/native-tabs';
import { useSession } from '../../lib/session';
import { theme } from '../../lib/theme';
import { GLYPHS, type IconName } from '../../ui/glyphs';

const TABS: [string, string, IconName][] = [
  ['(bots)', 'Bots', 'chat'],
  ['routines', 'Routines', 'clock'],
  ['connectors', 'Connectors', 'plug'],
  ['settings', 'Settings', 'gear'],
];

/** The Material navigation bar on Android, the Liquid Glass tab bar on iOS. */
export default function TabsLayout() {
  const { api } = useSession();
  if (!api) return <Redirect href="/pair" />;
  return (
    <NativeTabs
      minimizeBehavior="onScrollDown"
      labelVisibilityMode="labeled"
      backgroundColor={theme.bar}
      indicatorColor={theme.selected}
      tintColor={theme.accent}
      iconColor={{ default: theme.secondary, selected: theme.accent }}
      labelStyle={{ default: { color: theme.secondary }, selected: { color: theme.text } }}
    >
      {TABS.map(([name, label, icon]) => (
        <NativeTabs.Trigger key={name} name={name} contentStyle={{ backgroundColor: theme.bg }}>
          <NativeTabs.Trigger.Label>{label}</NativeTabs.Trigger.Label>
          <NativeTabs.Trigger.Icon sf={GLYPHS[icon].ios} md={GLYPHS[icon].android} />
        </NativeTabs.Trigger>
      ))}
    </NativeTabs>
  );
}
