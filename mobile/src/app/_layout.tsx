import { DarkTheme, DefaultTheme, Stack, ThemeProvider } from 'expo-router';
import { useFonts } from 'expo-font';
import * as SplashScreen from 'expo-splash-screen';
import * as SystemUI from 'expo-system-ui';
import { StatusBar } from 'expo-status-bar';
import { useEffect, useMemo } from 'react';
import { GestureHandlerRootView } from 'react-native-gesture-handler';
import { KeyboardProvider } from 'react-native-keyboard-controller';
import { SafeAreaProvider } from 'react-native-safe-area-context';
import { FONTS } from '../lib/fonts';
import { SessionProvider, useSession } from '../lib/session';
import { useLook, useTheme } from '../lib/theme';
import { UiProvider } from '../ui/kit';
import { useSideInsets } from '../ui/native';
import { EDGE } from '../ui/Swipe';

SplashScreen.preventAutoHideAsync();

export default function Layout() {
  const { theme, dark } = useLook();
  // The system bars and their glass follow this theme.
  const navigation = useMemo(() => {
    const base = dark ? DarkTheme : DefaultTheme;
    return { ...base, colors: { ...base.colors, background: theme.bg, card: theme.bg, text: theme.text, primary: theme.accent } };
  }, [theme, dark]);
  useEffect(() => void SystemUI.setBackgroundColorAsync(theme.bg).catch(() => {}), [theme.bg]);
  return (
    <GestureHandlerRootView style={{ flex: 1, backgroundColor: theme.bg }}>
      <SafeAreaProvider>
        <KeyboardProvider>
          <SessionProvider>
            <UiProvider>
              <StatusBar style={dark ? 'light' : 'dark'} />
              <ThemeProvider value={navigation}>
                <Screens />
              </ThemeProvider>
            </UiProvider>
          </SessionProvider>
        </KeyboardProvider>
      </SafeAreaProvider>
    </GestureHandlerRootView>
  );
}

function Screens() {
  const { ready, api } = useSession();
  const theme = useTheme();
  const { left, right } = useSideInsets();
  const [loaded, failed] = useFonts(FONTS);
  const start = ready && (loaded || !!failed);
  useEffect(() => {
    if (start) SplashScreen.hideAsync();
  }, [start]);
  if (!start) return null;
  // These two leave the space at the sides themselves.
  const wide = { contentStyle: { backgroundColor: theme.bg } };
  return (
    <Stack screenOptions={{ headerShown: false, contentStyle: { backgroundColor: theme.bg, paddingLeft: left, paddingRight: right } }}>
      <Stack.Protected guard={!!api}>
        <Stack.Screen name="(tabs)" options={wide} />
        {/* iOS would go back from anywhere. Here a swipe replies to a message, so going back starts at the edge.
            The finger has already moved a little when iOS checks. */}
        <Stack.Screen name="bot/[id]/index" options={{ ...wide, gestureResponseDistance: { end: EDGE * 2 } }} />
        <Stack.Screen name="bot/[id]/edit" />
        <Stack.Screen name="bot/[id]/memories" />
        <Stack.Screen name="bot/[id]/computer" />
        <Stack.Screen name="routine/[id]" />
        <Stack.Screen name="appearance" />
        <Stack.Screen name="models" />
        <Stack.Screen name="connectors/add" />
        <Stack.Screen name="connectors/connect" />
        <Stack.Screen name="connectors/[id]" />
      </Stack.Protected>
      <Stack.Screen name="pair" />
    </Stack>
  );
}
