import { NativeTabs } from 'expo-router/native-tabs';
import { useTheme } from '../lib/theme';
import { GLYPHS } from './glyphs';
import { TABS } from './tabs';

/** The Liquid Glass tab bar of the system. */
export default function AppTabs() {
  const theme = useTheme();
  return (
    <NativeTabs
      minimizeBehavior="onScrollDown"
      tintColor={theme.accent}
      iconColor={{ default: theme.secondary, selected: theme.accent }}
      labelStyle={{ default: { color: theme.secondary }, selected: { color: theme.text } }}
    >
      {TABS.map(([name, label, icon]) => (
        <NativeTabs.Trigger key={name} name={name} contentStyle={{ backgroundColor: theme.bg }}>
          <NativeTabs.Trigger.Label>{label}</NativeTabs.Trigger.Label>
          <NativeTabs.Trigger.Icon sf={GLYPHS[icon].ios} />
        </NativeTabs.Trigger>
      ))}
    </NativeTabs>
  );
}
