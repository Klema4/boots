# Boots for Android and iPhone

Expo SDK 58, React Native, TypeScript. The screens are in `src/app`, the API client and chat logic in `src/lib`, shared controls in `src/ui`.

Controls are native where the platform has them: Material 3 Expressive on Android (`src/ui/native.android.tsx`, Jetpack Compose through `@expo/ui`) and Liquid Glass on iOS 26 and later (`src/ui/native.ios.tsx`, `src/ui/Header.ios.tsx`). Older iOS versions get the standard system controls. Text fields, chat bubbles, lists and avatars are our own and only follow the platform's style.

The two apps look different on purpose. Android uses the colors of the wallpaper (Android 12 and later), a palette made from each bot's color for its chat and cards, and the Google Sans Flex font in `assets/fonts`. iOS keeps neutral grouped lists, large titles and the system font. A file that ends in `.ios.tsx` or `.android.ts` replaces the one without it.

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

The phone must reach the server. See [Phone app](../README.md#phone-app).

## Development

```bash
npm start        # Metro, for a development build
npm run check    # types
npm test         # protocol tests
```

The app never talks to a model directly. The server writes the reply, so it is finished and saved even when the phone sleeps or loses its connection.
