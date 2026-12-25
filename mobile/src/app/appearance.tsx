import { View } from 'react-native';
import { TEXT_SCALES, type Appearance } from '../lib/appearance';
import { isGray } from '../lib/color';
import { FONT_NAMES } from '../lib/fonts';
import { PHONE_COLORS } from '../lib/palette';
import { useApi, useResource } from '../lib/session';
import { botColor, inkOn, isDefault, resetAppearance, setAppearance, useLook } from '../lib/theme';
import { Avatar, COLORS } from '../ui/Avatar';
import { BubbleShape } from '../ui/Bubble';
import { Cookie } from '../ui/Cookie';
import { Icon } from '../ui/icons';
import { Pick, Swatch } from '../ui/motion';
import { FLOATING_BARS } from '../ui/native';
import { Button, Card, CardBody, Heading, Screen, Segments, SizeSlider, T } from '../ui/kit';

const SIZES = ['Smallest', 'Small', 'Normal', 'Large', 'Larger', 'Largest'];
// Gray, white and black make no palette.
const COLORFUL = COLORS.filter(({ hex }) => !isGray(hex));
const BOOTS = '#ff9310';

/** Every choice is applied at once, so the whole screen is a preview. */
export default function AppearanceScreen() {
  const { appearance: a, theme } = useLook();
  const own = a.colors.startsWith('#');
  const sources: [label: string, value: Appearance['colors']][] = [
    ...(PHONE_COLORS || !FLOATING_BARS ? [[PHONE_COLORS ? 'Phone' : 'Boots', 'phone'] as [string, string]] : []),
    ['Each bot', 'bots'],
    ['My color', own ? a.colors : BOOTS],
  ];
  const source = sources.findIndex(([, value]) => value === a.colors);
  const choice = <K extends 'mode' | 'font' | 'motion' | 'header'>(key: K, options: [label: string, value: Appearance[K]][]) => (
    <Card>
      <CardBody>
        <Segments
          options={options.map(([label]) => label)}
          selected={options.findIndex(([, value]) => value === a[key])}
          onSelect={(i) => setAppearance({ [key]: options[i][1] })}
        />
      </CardBody>
    </Card>
  );
  return (
    <Screen title="Appearance">
      <Preview />

      <Heading>Text size</Heading>
      <Card>
        <CardBody>
          <T bold style={{ textAlign: 'center' }}>{SIZES[a.text]}</T>
          <View style={{ flexDirection: 'row', alignItems: 'center', gap: 14 }}>
            <T size="small" color={theme.secondary}>A</T>
            <SizeSlider steps={TEXT_SCALES.length} value={a.text} onChange={(text) => setAppearance({ text })} />
            <T size="title" color={theme.secondary}>A</T>
          </View>
        </CardBody>
      </Card>

      <Heading>Colors</Heading>
      <Card>
        <CardBody>
          <Segments options={sources.map(([label]) => label)} selected={source} onSelect={(i) => setAppearance({ colors: sources[i][1] })} />
          <T size="small" color={theme.secondary}>
            {own ? 'The whole app uses the color you pick.'
              : a.colors === 'bots' ? 'Every chat has the color of its bot.'
              : PHONE_COLORS ? 'The app follows the wallpaper and colors of your phone.'
              : 'This phone has no colors to share, so the app uses its own.'}
          </T>
          {own && (
            <View accessibilityRole="radiogroup" style={{ flexDirection: 'row', flexWrap: 'wrap' }}>
              {COLORFUL.map(({ name, hex }) => (
                <Pick key={hex} label={name} selected={hex === a.colors} onPress={() => setAppearance({ colors: hex })} style={{ width: '14.28%' }}>
                  <Swatch color={hex} selected={hex === a.colors}>
                    {hex === a.colors && <Icon name="check" size={22} color={inkOn(hex)} />}
                  </Swatch>
                </Pick>
              ))}
            </View>
          )}
        </CardBody>
      </Card>

      <Heading>Theme</Heading>
      {choice('mode', [['System', 'system'], ['Light', 'light'], ['Dark', 'dark']])}

      <Heading>Font</Heading>
      {choice('font', [[FONT_NAMES.app, 'app'], [FONT_NAMES.phone, 'phone']])}

      <Heading>Motion</Heading>
      {choice('motion', [['Lively', 'lively'], ['Calm', 'calm']])}

      {!FLOATING_BARS && (
        <>
          <Heading>Bot at the top of a chat</Heading>
          {choice('header', [['Large', 'large'], ['Small', 'small']])}
        </>
      )}

      <Button label="Use the defaults" kind="plain" disabled={isDefault(a)} onPress={resetAppearance} />
    </Screen>
  );
}

/** A piece of a chat with the first bot. */
function Preview() {
  const api = useApi();
  const bots = useResource('bots', api.bots, ['bots']);
  const { tones } = useLook();
  const bot = bots.data?.[0];
  const color = botColor(bot, 0);
  const t = tones(color);
  const bubble = (text: string, mine: boolean, joined?: 'above' | 'below') => (
    <View style={{ alignSelf: mine ? 'flex-end' : 'flex-start', maxWidth: '85%', marginTop: joined === 'above' ? 2 : 8, marginHorizontal: 6 }}>
      <BubbleShape mine={mine} tones={t} above={joined === 'above'} below={joined === 'below'}>
        <T size="chat" color={mine ? t.onMine : t.onBubble}>{text}</T>
      </BubbleShape>
    </View>
  );
  return (
    <View style={{ borderRadius: 32, overflow: 'hidden', backgroundColor: t.top }}>
      <View style={{ flexDirection: 'row', alignItems: 'center', gap: 12, padding: 16 }}>
        <Cookie color={t.deep} size={64}><Avatar shape={bot?.avatar_shape} color={color} id={bot?.id} index={0} size={38} alive /></Cookie>
        <T bold size="name" color={t.text} numberOfLines={1} style={{ flex: 1 }}>{bot?.name ?? 'Boots'}</T>
      </View>
      <View style={{ padding: 14, paddingTop: 8, backgroundColor: t.panel, borderTopLeftRadius: 28, borderTopRightRadius: 28 }}>
        {bubble('Good morning!', true, 'below')}
        {bubble('What is on my calendar today?', true, 'above')}
        {bubble('Two meetings, and lunch at noon.', false)}
      </View>
    </View>
  );
}
