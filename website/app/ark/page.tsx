import PartPage from "@/components/PartPage";

export default function ArkPage() {
  return (
    <PartPage
      tone="ark"
      eyebrow="Part three of Nodexity"
      title="ARK server manager"
      lead="A server manager for ARK: Survival, under a jungle and a volcano. Set up a dedicated server and keep it running from one screen."
      planned={[
        { title: "Dedicated servers", text: "Set up an ARK: Survival server on your computer and start or stop it from the app." },
        { title: "Settings in plain words", text: "Change the server's settings without editing its files by hand." },
        { title: "Players and status", text: "See the server's status and who is playing." },
        { title: "The same Nodexity", text: "Looks, updates and settings in line with the Server Manager." },
      ]}
      note="The ARK server manager is being built now and is not available to download yet. It is one of three parts of Nodexity, which you can install together or one at a time."
    />
  );
}
