import { Stack } from 'expo-router';
import { useTheme } from '../lib/theme';

/** Gives every tab a system bar with a large title that shrinks while scrolling. */
export default function TabStack() {
  const theme = useTheme();
  return <Stack screenOptions={{ headerLargeTitle: true, headerTransparent: true, contentStyle: { backgroundColor: theme.bg } }} />;
}
