import { Stack } from 'expo-router';
import { useTheme } from '../lib/theme';
import { useSideInsets } from './native.ios';

/** Gives every tab a system bar with a large title that shrinks while scrolling. */
export default function TabStack() {
  const theme = useTheme();
  const { left, right } = useSideInsets();
  const contentStyle = { backgroundColor: theme.bg, paddingLeft: left, paddingRight: right };
  return <Stack screenOptions={{ headerLargeTitle: true, headerTransparent: true, contentStyle }} />;
}
