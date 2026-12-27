import Link from "next/link";
import { IconArrowUpRight } from "@tabler/icons-react";
import { ServerCommand } from "../../../components/ServerCommand";
import { Avatar } from "../../../components/Avatar";
import { pageMetadata } from "../../metadata";
import { articles } from "./articles";

export const metadata = pageMetadata(
  "/docs/",
  "Guides · Boots",
  "Install the Boots server in one line. Pair your devices, choose a model and give each private bot a Linux computer.",
);

export default function Guides() {
  return (
    <>
      <div className="page-title">
        <h1>Boots guides</h1>
        <p>Install Boots in one line on your 64-bit Linux server. Then <Link href="/docs/start/#apps">get the app</Link>.</p>
        <ServerCommand />
      </div>
      <div className="manuals">
        {articles.map(({ slug, title, intro, avatar, color }) =>
          <Link href={"/docs/" + slug + "/"} key={slug}>
            <Avatar shape={avatar} color={color} tilted />
            <h2>{title}<IconArrowUpRight /></h2>
            <p>{intro}</p>
          </Link>
        )}
      </div>
    </>
  );
}
