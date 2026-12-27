import type { Metadata } from "next";
import card from "./boots-crew.png";

const image = {
  url: card.src,
  width: card.width,
  height: card.height,
  type: "image/png",
  alt: "Boots — Your own AI crew. Four colorful bots float above the clouds.",
};

export function pageMetadata(path: string, title: string, description: string): Metadata {
  return {
    title,
    description,
    alternates: { canonical: path },
    openGraph: {
      type: "website",
      siteName: "Boots",
      url: path,
      title,
      description,
      images: [image],
    },
    twitter: { card: "summary_large_image", title, description, images: [image] },
  };
}
