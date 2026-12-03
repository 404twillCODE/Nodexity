use leptos::prelude::*;

#[component]
pub fn TunnelsView() -> impl IntoView {
    view! {
        <div class="app-page app-tunnels h-full overflow-y-auto p-6 font-mono">
            <div class="w-full space-y-6 text-left">
                <h1 class="text-2xl font-semibold text-text-primary uppercase tracking-wider text-center">
                    "Connect tunnels"
                </h1>
                <p class="text-sm text-text-secondary text-center">
                    "Give your Minecraft server a public address without port forwarding. Use any tunneling tool you like; run it on your machine and point it at your server port."
                </p>

                <div class="system-card p-6 border-l-4 border-accent space-y-4">
                    <h2 class="text-sm font-semibold text-text-primary uppercase tracking-wider">
                        "Options for external access"
                    </h2>
                    <ul class="space-y-3 text-sm text-text-secondary list-disc list-inside">
                        <li>
                            <strong class="text-text-primary">"playit.gg"</strong>" — Install from "
                            <a href="https://playit.gg/download" target="_blank" rel="noopener noreferrer" class="text-accent hover:underline">"playit.gg/download"</a>
                            ". Run the app, add a Minecraft tunnel for your server port (e.g. 25565), then share the address it gives you."
                        </li>
                        <li>
                            <strong class="text-text-primary">"ngrok"</strong>" — Install ngrok, then run e.g. "
                            <code class="text-accent bg-background-secondary px-1 rounded">"ngrok tcp 25565"</code>
                            ". Use the TCP address it shows for Minecraft."
                        </li>
                        <li>
                            <strong class="text-text-primary">"localtunnel"</strong>" — With Node.js: "
                            <code class="text-accent bg-background-secondary px-1 rounded">"npx localtunnel --port 25565"</code>
                            ". Note: Minecraft uses TCP; some tunnel tools expose HTTP by default — use one that supports TCP or the correct protocol."
                        </li>
                        <li>
                            <strong class="text-text-primary">"Cloudflare Tunnel (cloudflared)"</strong>" — Install cloudflared, create a tunnel, and configure a TCP route to "
                            <code class="text-accent bg-background-secondary px-1 rounded">"localhost:25565"</code>
                            " (or your server port)."
                        </li>
                    </ul>
                    <p class="text-xs text-text-muted pt-2 border-t border-border">
                        "Your server port is shown on each server’s dashboard (and in server settings). Use that port when configuring the tunnel. Share the public URL/host the tunnel gives you so players can connect."
                    </p>
                </div>
            </div>
        </div>
    }
}
