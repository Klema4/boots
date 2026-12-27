import Link from "next/link";
import { IconArrowUpRight } from "@tabler/icons-react";
import { Avatar } from "../../../components/Avatar";
import { articles } from "./articles";

export const metadata = { title: "Guides · Boots" };

export default function Guides() {
  return (
    <>
      <div className="page-title">
        <h1>Boots guides</h1>
        <p>From your first local chat to a shared team bot.</p>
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
