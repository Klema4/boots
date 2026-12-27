import Link from "next/link";
import { notFound } from "next/navigation";
import { IconArrowUpRight, IconArrowRight } from "@tabler/icons-react";
import { Avatar } from "../../../../components/Avatar";
import { pageMetadata } from "../../../metadata";
import { articles } from "../articles";

type Props = {params: Promise<{slug: string}>};

export function generateStaticParams() {
  return articles.map(({slug}) => ({slug}));
}

export async function generateMetadata({params}: Props) {
  const {slug} = await params;
  const guide = articles.find(item => item.slug === slug);
  if (!guide) notFound();
  return pageMetadata(`/docs/${slug}/`, guide.title + " · Boots guides", guide.intro);
}

export default async function Manual({params}: Props) {
  const {slug} = await params;
  const index = articles.findIndex(guide => guide.slug === slug);
  if (index < 0) notFound();
  const guide = articles[index];
  const next = articles[index + 1];

  return (
    <div className="reader">
      <aside>
        <Link href="/docs/">Boots guides</Link>
        {articles.map(item => (
          <Link key={item.slug} href={"/docs/" + item.slug + "/"} aria-current={item === guide ? "page" : undefined}>
            <Avatar shape={item.avatar} color={item.color} />{item.title}
          </Link>
        ))}
      </aside>
      <article>
        <h1>{guide.title}</h1>
        <p>{guide.intro}</p>
        {guide.body}
        <div className="references">
          <a className="inline-link" href={"https://github.com/Klema4/boots/blob/main/" + guide.source}>
            Full reference <IconArrowUpRight size={17} />
          </a>
          <Link className="inline-link" href={next ? "/docs/" + next.slug + "/" : "/docs/"}>
            {next?.title ?? "All guides"} <IconArrowRight size={17} />
          </Link>
        </div>
      </article>
    </div>
  );
}
