import PartPage from "@/components/PartPage";
import LauncherDemo from "@/components/LauncherDemo";

export default function LauncherPage() {
  return (
    <PartPage
      eyebrow="Part two of Nodexity"
      title="Launcher"
      lead="A Minecraft launcher for playing with mods and modpacks. Each setup is kept as its own instance, and one click plays it."
      demo={<LauncherDemo />}
      planned={[
        { title: "Instances", text: "Separate Minecraft setups, each with its own version, mods and settings, so one mod pack does not break another." },
        { title: "One-click Play", text: "Pick an instance and press Play. The launcher gets the right files and starts the game." },
        { title: "Mods and modpacks from Modrinth", text: "Search Modrinth for mods and modpacks, and add them to an instance." },
        { title: "Mod loaders", text: "Install a mod loader such as Fabric or Forge for an instance, with the right Java chosen for it." },
      ]}
      note="The launcher is being built now. Nothing on this page is available to download yet. The animation above is a made-up preview. It is one of three parts of Nodexity, which you can install together or one at a time."
    />
  );
}
