"use client";

import { usePathname } from "next/navigation";
import type { CSSProperties } from "react";
import { assetPath } from "@/lib/asset";

// Where the camera stands on each page, in pixels from the middle (as in the app's scene.rs).
function camera(path: string): number {
  if (path.startsWith("/features")) return -120;
  if (path.startsWith("/launcher")) return 200;
  if (path.startsWith("/ark")) return -230;
  if (path.startsWith("/download")) return 90;
  if (path.startsWith("/patch-notes")) return -60;
  return 0;
}

const FIREFLIES = Array.from({ length: 14 }, (_, i) => ({
  left: (i * 37 + 11) % 100,
  top: 40 + ((i * 53) % 45),
}));

// The world behind every page. Most pages get the Minecraft night from the app. The ARK pages get
// their own world: a jungle under a volcano, with dinosaurs in the foreground and embers rising.
// The pointer moves the layers (see MotionFx); the page moves the camera.
export default function Scene() {
  const path = usePathname() || "/";
  const ark = path.startsWith("/ark");
  const art = (file: string) => ({ backgroundImage: `url("${assetPath(file)}")` });
  const style = { "--camera": `${camera(path)}px` } as CSSProperties;

  if (ark) {
    return (
      <div className="scene is-ark" aria-hidden style={style}>
        <div className="layer ark-stars" style={art("/art/ark/stars.svg")} />
        <div className="ember" />
        <div className="layer ark-volcano" style={art("/art/ark/volcano.svg")} />
        <div className="layer ark-jungle" style={art("/art/ark/jungle-mid.svg")} />
        <div className="layer ark-dinos" style={art("/art/ark/dinos-near.svg")} />
        <div className="fireflies">
          {FIREFLIES.map((f, i) => (
            <i key={i} className="ember-spark" style={{ "--i": i, left: `${f.left}%`, top: `${f.top}%` } as CSSProperties} />
          ))}
        </div>
        <div className="shade" />
      </div>
    );
  }

  return (
    <div className="scene" aria-hidden style={style}>
      <div className="layer stars" style={art(`/art/stars.svg`)} />
      <div className="orb" />
      <div className="layer clouds" style={art(`/art/clouds.svg`)} />
      <div className="layer far" style={art(`/art/far.svg`)} />
      <div className="layer mid" style={art(`/art/mid.svg`)} />
      <div className="layer near" style={art(`/art/near.svg`)} />
      <div className="fireflies">
        {FIREFLIES.map((f, i) => (
          <i key={i} style={{ "--i": i, left: `${f.left}%`, top: `${f.top}%` } as CSSProperties} />
        ))}
      </div>
      <div className="shade" />
    </div>
  );
}
