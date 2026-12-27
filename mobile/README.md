# Boots for Android and iPhone

Expo SDK 58, React Native, TypeScript. The screens are in `src/app`, the API client and chat logic in `src/lib`, shared controls in `src/ui`.

Controls are native where the platform has them: Material 3 Expressive on Android (`src/ui/native.android.tsx`, Jetpack Compose through `@expo/ui`) and Liquid Glass on iOS 26 and later (`src/ui/native.ios.tsx`, `src/ui/Header.ios.tsx`). Older iOS versions get the standard system controls. The buttons that change their shape and the floating toolbar that moves between the main screens are a small Compose module of our own in `modules/expressive`, because `@expo/ui` has no such controls. Text fields, chat bubbles, lists and avatars are our own and only follow the platform's style.

The two apps look different on purpose. Android uses the colors of the wallpaper (Android 12 and later) and the Google Sans Flex font in `assets/fonts`. iOS keeps neutral grouped lists, large titles and the system font, and each chat has the color of its bot. Samsung phones do not always update the finished colors that Compose reads, so there `PhonePalette.kt` in `modules/expressive` makes them from the tones of the palette. A file that ends in `.ios.tsx` or `.android.ts` replaces the one without it.

**Settings → Appearance** changes the text size, the colors (of the phone, of each bot, or one of your own), the light or dark theme, the font, the motion and the header of a chat. The choice stays on the phone. `src/lib/appearance.ts` has the options and `src/lib/theme.ts` makes the look from them: components read it with `useLook` and `makeStyles`, so a change shows at once. All text uses the sizes in `src/lib/type.ts`.

Connector logos are in `assets/connectors`, with their sources in its README. A connector without a logo shows its first letter.

## Install on an Android phone

Requires Node 22+, JDK 17 and the Android SDK (`ANDROID_HOME`).

```bash
cd mobile
npm ci
npx expo prebuild -p android
cd android && ./gradlew assembleRelease -PreactNativeArchitectures=arm64-v8a -Dorg.gradle.jvmargs=-Xmx4g
```

The app is in `android/app/build/outputs/apk/release/app-release.apk`. Copy it to the phone and open it, or connect the phone over USB with debugging on and run `adb install -r app-release.apk`. This build is signed with the debug key, which is fine for your own phone but not for Google Play.

## Install on an iPhone

Requires a Mac with Xcode, CocoaPods and an Apple ID.

```bash
cd mobile
npm ci
npx expo run:ios --device
```

For the simulator, leave out `--device`.

## Connect to the server

In the desktop app, open **Settings → Account → Connect a phone** and scan the QR code with the phone's camera. You can also type the server address and a device code. The code works once and expires in 15 minutes. The phone then stays connected for 90 days.

The phone must reach the server, see [Problems](../docs/server.md#problems) if it does not. A server that you run from source listens only on your computer, start it with `BOOTS_LISTEN=0.0.0.0:8080`.

## Choose a model

Tap **+ → Models** in chat to choose a server model. In private chats you can also select a [personal provider](../docs/model-providers.md) added in **Settings → Models**, including Kilo Free without a key. For Codex, Claude Code, Antigravity, OpenCode CLI, GitHub Copilot, Ollama or LM Studio, enable each provider in **Settings → Models → Use on my phone** on the computer, then keep Boots open and the computer awake. Both devices must use the same Boots account.

## Development

```bash
npm start        # Metro, for a development build
npm run check    # types
npm test         # protocol, routine and appearance tests
```

The app never talks to a model directly. The server writes the reply, so it is finished and saved even when the phone sleeps or loses its connection.
