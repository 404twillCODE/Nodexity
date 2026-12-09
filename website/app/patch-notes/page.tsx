import type { Metadata } from "next";
import Link from "next/link";

export const metadata: Metadata = {
  alternates: { canonical: "/patch-notes" },
  title: "Patch notes",
  description: "Every Nodexity Server Manager release, newest first, in plain words.",
};

// Copied from PATCH-NOTES.md in the repository, newest first. Keep the two in step.
const releases: { version: string; changes: string[]; checked?: string; notChecked?: string }[] = [
  {
    version: "0.6.0",
    changes: [
      "File editor: configuration files are coloured, you can find and replace text, and you are warned before saving a file that looks broken (JSON, YAML, TOML or properties). You can still save it anyway.",
      "Game settings show Minecraft's defaults and will not save an unusable number or port.",
      "Plugins and mods show their version and description.",
      "The Advanced tab shows how much disk space the server uses.",
      "A damaged data file is now reported, instead of Nodexity looking like it was never set up.",
    ],
    checked: "The new screens on Windows and on Linux (in WSL), and an automatic click-through on Windows, macOS and Linux that now runs with every release.",
    notChecked: "Anything on a real Mac or a real Linux desktop by hand.",
  },
  {
    version: "0.5.0",
    changes: [
      "Worlds: create a new world (with an optional seed), switch between worlds, rename them, back them up and restore a backup. The Overworld, Nether and End are handled together. Stop the server first.",
      "Plugins and mods: turn them off and on without deleting them, check Modrinth for updates and update them. Only full releases are offered.",
      "Choosing a version now defaults to one your installed Java can run, and marks the ones it cannot.",
      "Quitting while files are being changed now waits for the change to finish, and nothing else can touch that server's worlds until it does.",
      "World backups are kept with your other backups, in a manual-worlds folder, and are never removed automatically.",
    ],
    checked: "On Windows and on Linux (in WSL), the new world and plugin buttons. On Linux also the version choices and quitting during a large restore.",
    notChecked: "Anything on a Mac beyond the automatic start check.",
  },
  {
    version: "0.4.0",
    changes: [
      "Nodexity is now written entirely in Rust, screens included. It looks and works the same.",
      "The console no longer shows raw colour codes.",
      "Fixed: Delete server and Reset setup now work.",
      "Fixed on Linux: the console stayed empty on systems set to the C language.",
      "Fixed on Linux and Mac: shutting down or killing Nodexity now stops your servers instead of leaving them running.",
      "Start with Windows is now Start when you sign in.",
      "On a Mac, Nodexity now needs macOS 13 or newer.",
    ],
    checked: "On Windows, creating a server, starting, console commands, stopping, plugins, worlds, files, game settings, world data editing, closing, first-time setup and updating.",
    notChecked: "The tray on Windows and macOS, the file and folder pickers, starting with the computer, and the Discord bot with a real bot token.",
  },
  {
    version: "0.3.1",
    changes: [
      "Updating is safer: the old copy now steps aside fully before the new one starts, so Update now cannot leave Nodexity closed.",
    ],
  },
  {
    version: "0.3.0",
    changes: [
      "Nodexity has been rebuilt in Rust. It starts faster and the download is much smaller.",
      "Nodexity can now update itself: it tells you when a newer version is out, and Update now downloads it and restarts. Running servers are stopped first and given time to save.",
      "After an update you see What's new once, and Settings has Patch notes and Check for updates.",
      "Fixed: editing values in a world's data files is now actually saved.",
      "Only one copy of Nodexity runs at a time.",
    ],
  },
  {
    version: "0.2.0",
    changes: [
      "Redesigned first-time setup, dashboard and server screens.",
      "Nodexity now looks for installed Java and tells you when it is missing, with a link to get it.",
      "Creating a Paper server works again.",
      "First downloads for macOS and Linux, alongside Windows. They are unsigned.",
    ],
  },
  {
    version: "0.1.0",
    changes: [
      "First numbered version. Create and run Minecraft servers, console, plugins from Modrinth, world list and delete, settings, and an optional Discord bot.",
    ],
  },
];

export default function ChangelogPage() {
  return (
    <div className="mx-auto w-full max-w-4xl px-6 pb-24 pt-16">
      <p className="rise text-xs font-semibold tracking-wide text-accent">Server Manager</p>
      <h1 className="rise mt-3 text-5xl font-extrabold tracking-[-0.045em] text-white sm:text-7xl">Patch notes</h1>
      <p className="rise mt-5 max-w-2xl text-lg leading-relaxed text-text-secondary">
        Every release, newest first. Each one says what was checked by hand and what was not.
      </p>
      <p className="rise mt-3 text-sm text-text-muted">
        The same notes are in the app under Settings, and in the{" "}
        <a href="https://github.com/404twillCODE/Nodexity/blob/main/PATCH-NOTES.md" className="text-accent hover:underline">repository</a>.
      </p>

      <div className="mt-12 space-y-4">
        {releases.map((r) => (
          <article key={r.version} data-tilt="2" className="system-card p-6 sm:p-7">
            <h2 className="text-2xl font-extrabold tracking-tight text-white">Nodexity {r.version}</h2>
            <ul className="mt-4 list-disc space-y-2 pl-5 text-sm leading-relaxed text-text-secondary">
              {r.changes.map((c) => (
                <li key={c}>{c}</li>
              ))}
            </ul>
            {r.checked && <p className="mt-4 text-sm text-text-muted"><span className="text-text-secondary">Checked:</span> {r.checked}</p>}
            {r.notChecked && <p className="mt-2 text-sm text-text-muted"><span className="text-text-secondary">Not checked yet:</span> {r.notChecked}</p>}
          </article>
        ))}
      </div>

      <p className="mt-12 text-sm text-text-muted">
        Want to try it? <Link href="/download" className="text-accent hover:underline">Download the Server Manager</Link>.
      </p>
    </div>
  );
}
