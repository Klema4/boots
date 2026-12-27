import { Suspense } from "react";
import Link from "next/link";
import { IconArrowUpRight } from "@tabler/icons-react";
import { pageMetadata } from "../../metadata";
import { Catalog } from "./Catalog";

export const metadata = pageMetadata(
  "/connectors/",
  "Connector directory · Boots",
  "Explore the apps and tools your Boots bots can use. Find connectors for your calendar, inbox, projects and more.",
);

export default function ConnectorsPage() {
  return (
    <>
      <div className="page-title">
        <h1>Connectors</h1>
        <p>Find an app for your bot. Open Connectors in Boots to set it up.</p>
        <Link className="inline-link" href="/docs/connectors/">Connection guide <IconArrowUpRight size={17} /></Link>
      </div>
      <Suspense fallback={<p>Loading connectors…</p>}><Catalog /></Suspense>
    </>
  );
}
