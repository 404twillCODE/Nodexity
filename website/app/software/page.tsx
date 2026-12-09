import { redirect } from "next/navigation";

// The downloads moved to /download. Old links still work.
export default function SoftwareRedirect() {
  redirect("/download");
}
