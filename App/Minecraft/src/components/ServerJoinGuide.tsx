import { useToast } from "./ToastProvider";

interface Props {
  port: number; version: string; localAddress?: string | null; status: string;
  onConsole: () => void; onGameSettings: () => void;
}

export default function ServerJoinGuide({ port, version, localAddress, status, onConsole, onGameSettings }: Props) {
  const { notify } = useToast();
  const running = status === 'RUNNING';
  const copy = async (address: string) => {
    try { await navigator.clipboard.writeText(address); notify({ type: 'success', title: 'Address copied', message: 'Paste it into Minecraft’s Server Address field.' }); }
    catch { notify({ type: 'error', title: 'Could not copy address', message: 'You can select and copy the address below.' }); }
  };
  return <section className="join-guide" aria-label="How to play on your server">
    <div className="join-guide-heading"><div><span className="app-eyebrow">{running ? 'READY TO PLAY' : status === 'STARTING' ? 'GETTING YOUR WORLD READY' : 'YOUR NEXT STEP'}</span><h2>{running ? 'Your world is ready. Jump in.' : status === 'STARTING' ? 'Your server is starting up' : 'Start your server, then join Minecraft'}</h2><p>{running ? `Open Minecraft Java ${version}, choose Multiplayer → Add Server, and paste an address below.` : status === 'STARTING' ? 'The first start can take longer while Minecraft prepares the world. Watch its progress in the console.' : 'Use Start server above. When it’s ready, connect using the same Minecraft version.'}</p></div><button className="btn-secondary" onClick={onConsole}>{status === 'STARTING' ? 'Watch startup' : 'Open console'}</button></div>
    <div className="join-addresses">
      <div><span>Playing on this computer</span><button title="Copy address for this computer" onClick={() => copy(`localhost:${port}`)}><code>localhost:{port}</code><small>Copy address</small></button></div>
      <div><span>Friends on the same Wi-Fi / network</span>{localAddress ? <button title="Copy address for your network" onClick={() => copy(`${localAddress}:${port}`)}><code>{localAddress}:{port}</code><small>Copy address</small></button> : <p>Network address unavailable. Use this computer’s local network address and port {port}.</p>}</div>
    </div>
    <div className="join-guide-footer"><p>Friends outside your network? Open <strong>Connect tunnels</strong> in the sidebar to set up an internet address. These local addresses only work on your computer or network.</p><button onClick={onGameSettings}>Change difficulty &amp; game rules →</button></div>
  </section>;
}
