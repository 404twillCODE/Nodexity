import { redirect } from "next/navigation";

// The patch notes moved to /patch-notes. Old links still work.
export default function ChangelogRedirect() {
  redirect("/patch-notes");
}
