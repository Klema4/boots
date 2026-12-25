// SF Symbols on iOS, Material Symbols on Android.
export const GLYPHS = {
  back: { ios: 'chevron.left', android: 'arrow_back' },
  next: { ios: 'chevron.right', android: 'chevron_right' },
  down: { ios: 'chevron.down', android: 'keyboard_arrow_down' },
  plus: { ios: 'plus', android: 'add' },
  close: { ios: 'xmark', android: 'close' },
  send: { ios: 'arrow.up', android: 'arrow_upward' },
  stop: { ios: 'stop.fill', android: 'stop' },
  check: { ios: 'checkmark', android: 'check' },
  chat: { ios: 'bubble.left', android: 'chat_bubble' },
  clock: { ios: 'clock', android: 'schedule' },
  plug: { ios: 'puzzlepiece.extension', android: 'extension' },
  gear: { ios: 'slider.horizontal.3', android: 'tune' },
  history: { ios: 'clock.arrow.circlepath', android: 'history' },
  image: { ios: 'photo', android: 'image' },
  camera: { ios: 'camera', android: 'photo_camera' },
  computer: { ios: 'desktopcomputer', android: 'desktop_windows' },
  brain: { ios: 'bookmark', android: 'bookmark' },
  trash: { ios: 'trash', android: 'delete' },
  copy: { ios: 'doc.on.doc', android: 'content_copy' },
  play: { ios: 'play.fill', android: 'play_arrow' },
  pause: { ios: 'pause.fill', android: 'pause' },
  keyboard: { ios: 'keyboard', android: 'keyboard' },
  search: { ios: 'magnifyingglass', android: 'search' },
  link: { ios: 'link', android: 'link' },
} as const;

export type IconName = keyof typeof GLYPHS;
