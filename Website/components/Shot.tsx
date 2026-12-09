import { assetPath } from "@/lib/asset";

// A picture of the real app, in a glass frame, with a short caption.
export default function Shot({ src, caption, alt }: { src: string; caption: string; alt?: string }) {
  return (
    <figure data-tilt="3" className="system-card overflow-hidden p-2">
      <img
        src={assetPath(src)}
        alt={alt ?? caption}
        loading="lazy"
        width={1280}
        height={800}
        className="block h-auto w-full rounded-[12px]"
      />
      <figcaption className="px-3 pb-2 pt-3 text-sm text-text-secondary">{caption}</figcaption>
    </figure>
  );
}
