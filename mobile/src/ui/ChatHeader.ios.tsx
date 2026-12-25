import { Stack } from 'expo-router';
import { useHeaderHeight } from 'expo-router/react-navigation';
import { Pressable, View } from 'react-native';
import Animated, { FadeIn, LinearTransition } from 'react-native-reanimated';
import { theme } from '../lib/theme';
import type { ChatHeaderProps } from './ChatHeader.types';
import { Glass, InBar } from './native.ios';
import { T } from './text';

const NAME = 44;

/** The space that messages under the bar and the name must leave free. */
export const useChatInset = () => useHeaderHeight() + NAME;

/** The bot is in the system bar and its name on glass below, as in Messages. */
export function ChatHeader({ avatar, name, activity, onOpen, right }: ChatHeaderProps) {
  const top = useHeaderHeight();
  return (
    <>
      <Stack.Screen
        options={{
          headerShown: true,
          title: name,
          headerTintColor: theme.text,
          headerTransparent: true,
          headerBackButtonDisplayMode: 'minimal',
          headerTitle: () => (
            <Pressable accessibilityRole="button" accessibilityLabel="Bot settings" disabled={!onOpen} onPress={onOpen}>
              {avatar(46)}
            </Pressable>
          ),
          headerRight: () => <InBar value><View style={{ flexDirection: 'row' }}>{right}</View></InBar>,
        }}
      />
      <View pointerEvents="box-none" style={{ position: 'absolute', top, left: 0, right: 0, alignItems: 'center', zIndex: 2 }}>
        <Animated.View layout={LinearTransition.duration(180)} style={{ maxWidth: '70%' }}>
          <Pressable accessibilityRole="button" accessibilityLabel={[name, activity].filter(Boolean).join(', ')} disabled={!onOpen} onPress={onOpen}>
            <Glass style={{ borderRadius: 20, paddingHorizontal: 14, paddingVertical: 5, alignItems: 'center' }}>
              <T bold size="small" numberOfLines={1}>{name}</T>
              {!!activity && (
                <Animated.View key={activity} entering={FadeIn.duration(180)}>
                  <T size="tiny" color={theme.secondary} numberOfLines={1} style={{ fontSize: 11, lineHeight: 14 }}>{activity}</T>
                </Animated.View>
              )}
            </Glass>
          </Pressable>
        </Animated.View>
      </View>
    </>
  );
}
