import {
  IconBrandAndroid, IconBrandApple, IconBrandUbuntu,
  IconBrandWindows, IconDeviceMobile, IconServer,
} from "@tabler/icons-react";

export const repo = "https://github.com/Klema4/boots";
export const apps = [
  {
    name: "macOS", icon: IconBrandApple, description: "macOS 12+ · Apple silicon and Intel",
    setup: "Open the disk image and drag Boots to Applications.",
    files: [["DMG", "Boots-macOS.dmg"]],
  },
  {
    name: "Windows", icon: IconBrandWindows, description: "Portable app · 64-bit",
    setup: "Save the portable app and open it.",
    files: [["EXE", "Boots-Windows.exe"]],
  },
  {
    name: "Linux", icon: IconBrandUbuntu, description: "Debian, Ubuntu and other x64 distros",
    setup: "Install the DEB on Debian or Ubuntu. On other distributions, unpack the archive and run usr/bin/boots-companion.",
    files: [["DEB", "Boots-Linux-amd64.deb"], ["TAR.GZ", "Boots-Linux-amd64.tar.gz"]],
  },
  {
    name: "Android", icon: IconBrandAndroid, description: "Android 7+ · 64-bit",
    setup: "Open the APK on your phone to install it.",
    files: [["APK", "Boots-Android.apk"]],
  },
  {
    name: "iPhone", icon: IconDeviceMobile, description: "iOS 16.4+ · Sign the IPA before installing",
    setup: "Sign the IPA with your Apple ID on a computer before installing it.",
    files: [["Unsigned IPA", "Boots-iOS-unsigned.ipa"]],
  },
];

export const server = {
  name: "Server", icon: IconServer, description: "Linux · Docker or standalone binary",
  files: [["install.sh", "install.sh"], ["x64", "boots-server-linux-amd64.tar.gz"], ["ARM64", "boots-server-linux-arm64.tar.gz"]],
};
