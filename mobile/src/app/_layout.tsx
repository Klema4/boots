import { DarkTheme, Stack, ThemeProvider } from 'expo-router';
import { useFonts } from 'expo-font';
import * as SplashScreen from 'expo-splash-screen';
import { StatusBar } from 'expo-status-bar';
import { useEffect } from 'react';
import { GestureHandlerRootView } from 'react-native-gesture-handler';
import { KeyboardProvider } from 'react-native-keyboard-controller';
import { SafeAreaProvider } from 'react-native-safe-area-context';
import { FONTS } from '../lib/fonts';
import { SessionProvider, useSession } from '../lib/session';
import { theme } from '../lib/theme';
import { UiProvider } from '../ui/kit';

// The system bars and their glass follow this theme.
const navigation = { ...DarkTheme, colors: { ...DarkTheme.colors, background: theme.bg, card: theme.bg, text: theme.text, primary: theme.accent } };

SplashScreen.preventAutoHideAsync();

export default function Layout() {
  return (
    <GestureHandlerRootView style={{ flex: 1, backgroundColor: theme.bg }}>
      <SafeAreaProvider>
        <KeyboardProvider>
          <SessionProvider>
            <UiProvider>
              <StatusBar style="light" />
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
  const [loaded, failed] = useFonts(FONTS);
  const start = ready && (loaded || !!failed);
  useEffect(() => {
    if (start) SplashScreen.hideAsync();
  }, [start]);
  if (!start) return null;
  return (
    <Stack screenOptions={{ headerShown: false, contentStyle: { backgroundColor: theme.bg } }}>
      <Stack.Protected guard={!!api}>
        <Stack.Screen name="(tabs)" />
        <Stack.Screen name="bot/[id]/index" />
        <Stack.Screen name="bot/[id]/edit" />
        <Stack.Screen name="bot/[id]/memories" />
        <Stack.Screen name="bot/[id]/computer" />
        <Stack.Screen name="routine/[id]" />
        <Stack.Screen name="connectors/add" />
        <Stack.Screen name="connectors/connect" />
        <Stack.Screen name="connectors/[id]" />
      </Stack.Protected>
      <Stack.Screen name="pair" />
    </Stack>
  );
}
