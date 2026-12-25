import { Tabs, type BottomTabBarProps } from 'expo-router/js-tabs';
import { View } from 'react-native';
import { useSafeAreaInsets } from 'react-native-safe-area-context';
import { useTheme } from '../lib/theme';
import { NavToolbar } from './native';
import { TABS } from './tabs';

/** The floating toolbar of Material 3 Expressive, with the main action of the screen next to it. */
function Bar({ state, emitter, navigateToTab }: BottomTabBarProps) {
  const theme = useTheme();
  const { bottom } = useSafeAreaInsets();
  const select = (index: number) => {
    const route = state.routes.find((r) => r.name === TABS[index][0]);
    if (!route) return;
    const event = emitter.emit({ type: 'tabPress', target: route.key, canPreventDefault: true });
    if (!event.defaultPrevented && state.routes[state.index].key !== route.key) navigateToTab(route.key);
  };
  return (
    <View
      pointerEvents="box-none"
      style={{
        position: 'absolute', left: 0, right: 0, bottom: 0, paddingBottom: bottom + 8, paddingTop: 24,
        // The list fades out under the toolbar.
        experimental_backgroundImage: `linear-gradient(to bottom, ${theme.bg}00, ${theme.bg} 65%)`,
      }}
    >
      <NavToolbar tabs={TABS} selected={TABS.findIndex(([name]) => name === state.routes[state.index].name)} onSelect={select} />
    </View>
  );
}

export default function AppTabs() {
  const theme = useTheme();
  return (
    <Tabs
      tabBar={(props) => <Bar {...props} />}
      screenOptions={{ headerShown: false, animation: 'fade', sceneStyle: { backgroundColor: theme.bg } }}
    >
      {TABS.map(([name]) => <Tabs.Screen key={name} name={name} />)}
    </Tabs>
  );
}
