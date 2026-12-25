import type { BotRowProps } from './BotRow.types';
import { Card, Row } from './kit';

/** One card with rows, like the lists on the other screens. */
export const BotList = Card;

export function BotRow({ avatar, name, shared, preview, time, onPress, onLongPress }: BotRowProps) {
  return (
    <Row
      left={avatar(48)}
      title={name}
      tag={shared ? 'Shared' : undefined}
      note={time}
      subtitle={preview}
      lines={2}
      onPress={onPress}
      onLongPress={onLongPress}
    />
  );
}
