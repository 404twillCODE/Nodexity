import { motion } from "framer-motion";
import { memo, useState, useEffect } from "react";
import StatusBadge from "./StatusBadge";
import { useServerManager } from "../hooks/useServerManager";
import { useToast } from "./ToastProvider";

interface Server {
  id: string;
  name: string;
  version: string;
  status: "RUNNING" | "STOPPED" | "STARTING";
  port: number;
  ramGB?: number;
  lastStartError?: string | null;
}

interface ServerCardProps {
  server: Server;
  onStart?: () => void | Promise<void>;
  onStop?: () => void;
  onClick?: () => void;
}

const ServerCard = memo(function ServerCard({ server, onStart, onStop, onClick }: ServerCardProps) {
  const { restartServer, killServer, getPlayerCount } = useServerManager();
  const { notify } = useToast();
  const [playerCount, setPlayerCount] = useState<{ online: number; max: number } | null>(null);
  const [isRestarting, setIsRestarting] = useState(false);
  const [showKillConfirm, setShowKillConfirm] = useState(false);
  const [startPending, setStartPending] = useState(false);
  
  const isRunning = server.status === "RUNNING";
  const isStopped = server.status === "STOPPED";
  const isStarting = server.status === "STARTING";

  // Poll player count when server is running
  useEffect(() => {
    if (!isRunning) {
      setPlayerCount(null);
      return;
    }

    const updatePlayerCount = async () => {
      const result = await getPlayerCount(server.id);
      if (result.success && 'online' in result && 'max' in result && result.online !== undefined && result.max !== undefined) {
        setPlayerCount({ online: result.online, max: result.max });
      }
    };

    updatePlayerCount();
    const interval = setInterval(updatePlayerCount, 8000); // every 8s (getPlayerCount is cached ~4s)
    return () => clearInterval(interval);
  }, [isRunning, server.id, getPlayerCount]);

  const handleRestart = async (e: React.MouseEvent) => {
    e.stopPropagation();
    setIsRestarting(true);
    const ramGB = server.ramGB || 4;
    const result = await restartServer(server.id, ramGB);
    if (!result.success) {
      notify({
        type: "error",
        title: "Restart failed",
        message: result.error || "Unable to restart the server."
      });
    }
    setIsRestarting(false);
  };

  const handleKill = async (e: React.MouseEvent) => {
    e.stopPropagation();
    if (!showKillConfirm) {
      setShowKillConfirm(true);
      return;
    }
    
    const result = await killServer(server.id);
    if (!result.success) {
      notify({
        type: "error",
        title: "Kill failed",
        message: result.error || "Unable to kill the server."
      });
    }
    setShowKillConfirm(false);
  };

  const handleCardClick = (e: React.MouseEvent) => {
    // Don't trigger card click if clicking on buttons
    const target = e.target as HTMLElement;
    if (target.closest('button')) {
      return;
    }
    onClick?.();
  };

  return (
    <motion.article className="app-server-card" onClick={handleCardClick} initial={{ opacity: 0, y: 10 }} animate={{ opacity: 1, y: 0 }} transition={{ duration: 0.25 }}>
      <div className="app-server-card-top"><div className="app-server-identity"><span className="app-server-glyph" aria-hidden="true"><svg width="25" height="25" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.3"><rect x="3" y="3" width="18" height="8" rx="2" /><rect x="3" y="13" width="18" height="8" rx="2" /><path d="M7 7h.01M7 17h.01M11 7h6M11 17h6" /></svg></span><div><button type="button" className="app-server-name" onClick={() => onClick?.()}>{server.name}</button><p>Minecraft Java server</p></div></div><StatusBadge status={server.status} /></div>
      <div className="app-server-metadata"><span><small>VERSION</small>{server.version}</span><span><small>PORT</small>{server.port}</span><span><small>MEMORY</small>{server.ramGB || 4} GB</span>{isRunning && playerCount && <span><small>PLAYERS</small>{playerCount.online} / {playerCount.max}</span>}</div>
      {isStopped && server.lastStartError && <div className="app-server-start-error" role="alert"><strong>Couldn’t start this server</strong><p>{server.lastStartError}</p><button type="button" onClick={() => onClick?.()}>Open server details →</button></div>}
      <div className="app-server-card-footer"><button className="app-manage-server" type="button" onClick={() => onClick?.()}>Manage server <span aria-hidden="true">↗</span></button><div className="app-server-actions">
        {isStopped && <button type="button" className="btn-primary" disabled={startPending} onClick={async (event) => { event.stopPropagation(); setStartPending(true); try { await onStart?.(); } finally { setStartPending(false); } }}><span aria-hidden="true">▷</span> {startPending ? "Starting…" : "Start server"}</button>}
        {isRunning && <><button type="button" className="btn-secondary" onClick={(event) => { event.stopPropagation(); onStop?.(); }}>Stop</button><button type="button" className="btn-secondary" disabled={isRestarting} onClick={handleRestart}>{isRestarting ? "Restarting…" : "Restart"}</button></>}
        {isStarting && <span className="app-server-starting"><i />Starting server…</span>}
        {(isRunning || isStarting) && <button type="button" className={showKillConfirm ? "app-danger-button" : "app-force-stop"} onClick={handleKill}>{showKillConfirm ? "Confirm force stop" : "Force stop"}</button>}
      </div></div>
    </motion.article>
  );
}, (prev, next) => {
  return prev.server.id === next.server.id && prev.server.name === next.server.name && prev.server.status === next.server.status && prev.server.version === next.server.version && prev.server.port === next.server.port && (prev.server.ramGB || 0) === (next.server.ramGB || 0) && prev.server.lastStartError === next.server.lastStartError && prev.onStart === next.onStart && prev.onStop === next.onStop && prev.onClick === next.onClick;
});

export default ServerCard;
