import {
  IconArrowUpRight, IconBrandAndroid, IconBrandApple, IconBrandUbuntu,
  IconBrandWindows, IconDeviceMobile, IconDownload, IconServer,
} from "@tabler/icons-react";
import "./downloads.css";

const repo = "https://github.com/Klema4/boots";
const cards = [
  {
    name: "macOS", icon: IconBrandApple, description: "macOS 12+ · Apple silicon and Intel",
    files: [["DMG", "Boots-macOS.dmg"]],
  },
  {
    name: "Windows", icon: IconBrandWindows, description: "Portable app · 64-bit",
    files: [["EXE", "Boots-Windows.exe"]],
  },
  {
    name: "Linux", icon: IconBrandUbuntu, description: "Debian, Ubuntu and other x64 distros",
    files: [["DEB", "Boots-Linux-amd64.deb"], ["TAR.GZ", "Boots-Linux-amd64.tar.gz"]],
  },
  {
    name: "Android", icon: IconBrandAndroid, description: "Android 7+ · 64-bit",
    files: [["APK", "Boots-Android.apk"]],
  },
  {
    name: "iPhone", icon: IconDeviceMobile, description: "iOS 16.4+ · Sign the IPA before installing",
    files: [["Unsigned IPA", "Boots-iOS-unsigned.ipa"]],
  },
  {
    name: "Server", icon: IconServer, description: "Linux · Docker or standalone binary",
    files: [["install.sh", "install.sh"], ["x64", "boots-server-linux-amd64.tar.gz"], ["ARM64", "boots-server-linux-arm64.tar.gz"]],
  },
];

export function Downloads() {
  return (
    <section className="downloads" id="downloads" aria-labelledby="downloads-title">
      <h2 id="downloads-title">Download Boots.</h2>
      <p>Run one server, then pair your phone or computer with it.</p>
      <div className="download-grid">
        {cards.map(({ name, icon: Icon, description, files }) => (
          <article key={name}>
            <Icon size={38} stroke={1.8} aria-hidden />
            <h3>{name}</h3>
            <p>{description}</p>
            <div className="download-files">
              {files.map(([label, file]) => (
                <a className="button" key={file} href={`${repo}/releases/latest/download/${file}`}
                  aria-label={`Download Boots for ${name} (${label})`}>
                  <IconDownload size={17} aria-hidden />{label}
                </a>
              ))}
            </div>
            <a className="download-guide" href={`${repo}/blob/main/docs/${name === "Server" ? "server.md" : "apps.md#" + name.toLowerCase()}`}>
              {name} setup <IconArrowUpRight size={16} aria-hidden />
            </a>
          </article>
        ))}
      </div>
    </section>
  );
}
