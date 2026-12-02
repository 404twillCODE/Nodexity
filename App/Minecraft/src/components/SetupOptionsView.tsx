import { AnimatePresence, motion, useReducedMotion } from "framer-motion";
import { useState, useEffect, useLayoutEffect, useRef, useCallback, type ReactNode } from "react";
import ToggleSwitch from "./ToggleSwitch";
import "./SetupOptionsView.css";
import SetupProgress from "./SetupProgress";

const setupSteps = [
  { key: "storage", label: "Storage", title: "A home for your servers", description: "Choose where Nodexity keeps your server files, worlds, and plugins.", detail: "Folders & files" },
  { key: "defaults", label: "Server defaults", title: "Start with the right defaults", description: "Set a starting point for new servers. You can fine-tune each one later.", detail: "Memory & backups" },
  { key: "presets", label: "Your first server", title: "Make it yours", description: "Pick a ready-made setup, or start with an empty dashboard.", detail: "Optional quick start" },
  { key: "behavior", label: "App preferences", title: "Settle into your workflow", description: "A few small choices to make Nodexity feel at home on your desktop.", detail: "Startup & background" },
  { key: "notifications", label: "Notifications", title: "Stay in the loop", description: "Choose which updates matter to you. Then you’re ready to go.", detail: "Alerts & updates" },
];

function SetupIcon({ kind }: { kind: number }) {
  return <svg width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
    {kind === 0 ? <path d="M3 7V5a2 2 0 0 1 2-2h5l3 3h6a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2Zm0 1h18" />
      : kind === 1 ? <><path d="M4 6h16M4 12h16M4 18h16" /><circle cx="8" cy="6" r="2" fill="currentColor" /><circle cx="16" cy="12" r="2" fill="currentColor" /><circle cx="10" cy="18" r="2" fill="currentColor" /></>
      : kind === 2 ? <><path d="m12 3 9 5v9l-9 5-9-5V8Zm0 10v9M3 8l9 5 9-5M7 5l10 6" /></>
      : kind === 3 ? <><path d="M12 2v10M6 5a9 9 0 1 0 12 0" /></>
      : <><path d="M18 8a6 6 0 0 0-12 0c0 7-3 7-3 9h18c0-2-3-2-3-9M9 21h6" /></>}
  </svg>;
}

function FolderField({ id, label, value, onBrowse }: { id: string; label: string; value: string; onBrowse: () => void }) {
  return <div className="wizard-folder-field"><label htmlFor={id}>{label}</label><div className="wizard-path-control"><span className="wizard-path-icon"><SetupIcon kind={0} /></span><input id={id} value={value} placeholder="Using Nodexity’s default folder" readOnly title={value || "Using the default folder"} /><button type="button" onClick={onBrowse}>Browse <span aria-hidden="true">↗</span></button></div></div>;
}

function PreferenceRow({ title, description, children }: { title: string; description: string; children: ReactNode }) {
  return <div className="wizard-preference"><div><h3>{title}</h3><p>{description}</p></div>{children}</div>;
}

function RamControl({ id, value, max, onChange }: { id: string; value: number; max: number; onChange: (value: number) => void }) {
  return <div className="wizard-ram"><div className="wizard-field-heading"><label htmlFor={id}>Memory allocation</label><span><strong>{value}</strong> GB</span></div><input id={id} type="range" min={1} max={max} value={value} onChange={(event) => onChange(Number(event.target.value))} style={{ background: `linear-gradient(to right, #2ef2a2 ${((value - 1) / Math.max(1, max - 1)) * 100}%, #2a382f 0)` }} /><div className="wizard-range-labels"><span>1 GB</span><span>{max} GB available to allocate</span></div></div>;
}

interface SetupOptionsViewProps {
  onComplete: () => void;
  onFinalizing?: () => void;
  onFinalizingStatus?: (status: string) => void;
}

export default function SetupOptionsView({
  onComplete,
  onFinalizing,
  onFinalizingStatus
}: SetupOptionsViewProps) {
  const reduceMotion = useReducedMotion();
  const [direction, setDirection] = useState(1);
  const stepScrollRef = useRef<HTMLDivElement>(null);
  const stepHeadingRef = useRef<HTMLHeadingElement>(null);
  const [validationError, setValidationError] = useState<string | null>(null);
  const [completing, setCompleting] = useState(false);
  const [completingStatus, setCompletingStatus] = useState("Saving setup...");
  const [serversPath, setServersPath] = useState("");
  const [backupsPath, setBackupsPath] = useState("");
  const [showBootSequence, setShowBootSequence] = useState(true);
  const [minimizeToTray, setMinimizeToTray] = useState(false);
  const [startWithWindows, setStartWithWindows] = useState(false);
  const [autoBackup, setAutoBackup] = useState(true);
  const [backupInterval, setBackupInterval] = useState(24);
  const [maxBackups, setMaxBackups] = useState(10);
  const [defaultRAM, setDefaultRAM] = useState(4);
  const [defaultPort, setDefaultPort] = useState(25565);
  const [maxRAM, setMaxRAM] = useState(32); // Default, will be updated from system
  const [stepIndex, setStepIndex] = useState(0);
  useLayoutEffect(() => {
    if (stepScrollRef.current) stepScrollRef.current.scrollTop = 0;
  }, [stepIndex]);
  type PresetType = "paper_plugins" | "vanilla" | "java_bedrock";
  const [presetEnabled, setPresetEnabled] = useState(true);
  const [presetType, setPresetType] = useState<PresetType>("paper_plugins");
  const [presetName, setPresetName] = useState("");
  const [presetVersion, setPresetVersion] = useState<string | null>(null);
  const [presetVersions, setPresetVersions] = useState<string[]>([]);
  const [presetLoading, setPresetLoading] = useState(false);
  const [presetError, setPresetError] = useState<string | null>(null);
  const [presetRAM, setPresetRAM] = useState(4);
  const [presetRamTouched, setPresetRamTouched] = useState(false);
  const [presetStartNow, setPresetStartNow] = useState(true);
  const [notifications, setNotifications] = useState({
    statusChanges: true,
    crashes: true,
    updates: true
  });

  useEffect(() => {
    loadDefaultSettings();
    loadSystemRAM();
  }, []);

  useEffect(() => {
    if (maxRAM > 0) {
      setDefaultRAM((value) => Math.min(value, maxRAM));
      setPresetRAM((value) => Math.min(value, maxRAM));
    }
  }, [maxRAM]);

  useEffect(() => {
    if (!presetEnabled) {
      setPresetRamTouched(false);
      setPresetRAM(defaultRAM);
      return;
    }
    if (!presetRamTouched) setPresetRAM(defaultRAM);
  }, [defaultRAM, presetEnabled, presetRamTouched]);

  const loadSystemRAM = async () => {
    if (!window.electronAPI) return;
    
    try {
      const systemInfo = await window.electronAPI.server.getSystemInfo();
      // Use system RAM as max, but ensure minimum of 4GB
      const systemMaxRAM = Math.max(4, Math.floor(systemInfo.memory.totalGB * 0.8)); // Use 80% of total as safe max
      setMaxRAM(systemMaxRAM);
    } catch (error) {
      console.error('Failed to load system RAM:', error);
    }
  };

  const loadDefaultSettings = async () => {
    if (!window.electronAPI) return;
    
    try {
      const settings = await window.electronAPI.server.getAppSettings();
      // Use settings if available, otherwise use defaults (which come from backend)
      setServersPath(settings.serversDirectory || "");
      setBackupsPath(settings.backupsDirectory || "");
      setShowBootSequence(settings.showBootSequence !== false);
      setMinimizeToTray(settings.minimizeToTray || false);
      setStartWithWindows(settings.startWithWindows || false);
      setAutoBackup(settings.autoBackup !== false);
      setBackupInterval(settings.backupInterval || 24);
      setMaxBackups(settings.maxBackups || 10);
      setDefaultRAM(settings.defaultRAM || 4);
      setDefaultPort(settings.defaultPort || 25565);
      setPresetRAM(settings.defaultRAM || 4);
      setNotifications({
        statusChanges: settings.notifications?.statusChanges ?? true,
        crashes: settings.notifications?.crashes ?? true,
        updates: settings.notifications?.updates ?? true
      });
    } catch (error) {
      console.error('Failed to load settings:', error);
    }
  };

  const handleSelectFolder = async (type: 'servers' | 'backups') => {
    if (!window.electronAPI) return;

    try {
      const result = await window.electronAPI.server.showFolderDialog({
        title: type === 'servers' ? 'Select Servers Directory' : 'Select Backups Directory',
        defaultPath: type === 'servers' ? serversPath : backupsPath
      });

      if (result.success && result.path) {
        if (type === 'servers') {
          setServersPath(result.path);
        } else {
          setBackupsPath(result.path);
        }
      }
    } catch (error) {
      console.error('Failed to select folder:', error);
    }
  };

  const updateStatus = (status: string) => {
    setCompletingStatus(status);
    onFinalizingStatus?.(status);
  };

  const handleComplete = async () => {
    if (!window.electronAPI) {
      onComplete();
      return;
    }

    onFinalizing?.();
    setCompleting(true);
    updateStatus("Setting up dashboard...");
    setPresetError(null);
    
    try {
      // Small delay to ensure status is visible
      await new Promise(resolve => setTimeout(resolve, 500));
      
      updateStatus("Saving settings...");
      const settings = {
        serversDirectory: serversPath || undefined,
        backupsDirectory: autoBackup ? (backupsPath || undefined) : undefined,
        showBootSequence,
        minimizeToTray,
        startWithWindows,
        autoBackup,
        backupInterval,
        maxBackups,
        defaultRAM,
        defaultPort,
        notifications
      };

      await window.electronAPI.server.completeSetup(settings);

      if (presetEnabled) {
        const fallbackName = "My First Server";
        const trimmedName = presetName.trim() || fallbackName;
        if (defaultPort < 1024 || defaultPort > 65535) {
          setPresetError("Please set a valid default port (1024-65535).");
          return;
        }

        const sanitizedName = trimmedName.replace(/\s+/g, '-');
        let presetPort = defaultPort;
        if (window.electronAPI?.server?.findAvailablePort) {
          updateStatus("Checking port availability...");
          const resolvedPort = await window.electronAPI.server.findAvailablePort(defaultPort);
          if (resolvedPort) {
            presetPort = resolvedPort;
            if (resolvedPort !== defaultPort) {
              updateStatus(`Port ${defaultPort} in use. Using ${resolvedPort}...`);
              await new Promise(resolve => setTimeout(resolve, 800));
            }
          }
        }

        const serverType = presetType === "vanilla" ? "vanilla" : "paper";
        const version = presetVersion || (presetType === "vanilla" ? (await window.electronAPI.server.getVanillaVersions())[0] : (await window.electronAPI.server.getPaperVersions())[0]);

        updateStatus("Downloading server jar...");
        const createResult = await window.electronAPI.server.createServer(
          sanitizedName,
          serverType,
          version,
          presetRAM,
          presetPort,
          null,
          trimmedName
        );

        if (!createResult.success) {
          setPresetError(createResult.error || "Failed to create the server.");
          return;
        }

        if (presetType === "paper_plugins") {
          updateStatus("Installing EssentialsX (from GitHub)...");
          const exResult = await window.electronAPI.server.installEssentialsXFromGitHub(sanitizedName);
          if (!exResult.success) console.warn("Could not install EssentialsX:", exResult.error);
          const modrinthPlugins = [
            { id: "luckperms", name: "LuckPerms" },
            { id: "worldedit", name: "WorldEdit" },
            { id: "chunky", name: "Chunky" }
          ];
          for (const p of modrinthPlugins) {
            updateStatus(`Installing ${p.name}...`);
            const r = await window.electronAPI.server.installModrinthPlugin(sanitizedName, p.id, version);
            if (!r.success) console.warn(`Could not install ${p.name}:`, r.error);
          }
        } else if (presetType === "java_bedrock") {
          updateStatus("Installing Geyser and Floodgate (Java + Bedrock)...");
          const r = await window.electronAPI.server.installGeyserFloodgate(sanitizedName, presetPort);
          if (!r.success) {
            setPresetError(r.error || "Failed to install Geyser/Floodgate.");
            return;
          }
        }

        if (presetStartNow) {
          updateStatus("Starting server...");
          const startResult = await window.electronAPI.server.startServer(sanitizedName, presetRAM);
          // The server exists either way. Staying here would trap someone whose Java is too old;
          // the server screen shows why it did not start.
          if (!startResult.success) console.warn("Server created, but not started:", startResult.error);
          await new Promise(resolve => setTimeout(resolve, 1000));
        }
      }

      updateStatus("Opening dashboard...");
      await new Promise(resolve => setTimeout(resolve, 500));
      onComplete();
    } catch (error) {
      console.error('Failed to complete setup:', error);
      setPresetError(error instanceof Error ? error.message : "Setup couldn’t finish. Please try again.");
    } finally {
      setCompleting(false);
    }
  };

  const updateNotification = (key: string, value: boolean) => {
    setNotifications(prev => ({ ...prev, [key]: value }));
  };

  const loadPresetVersions = useCallback(async () => {
    if (!window.electronAPI) return;
    setPresetLoading(true);
    setPresetError(null);
    try {
      let versions: string[] = [];
      if (presetType === "paper_plugins" || presetType === "java_bedrock") {
        versions = await window.electronAPI.server.getPaperVersions();
      } else if (presetType === "vanilla") {
        versions = await window.electronAPI.server.getVanillaVersions();
      }
      setPresetVersions(versions);
      setPresetVersion(versions[0] || null);
    } catch (error) {
      setPresetVersions([]);
      setPresetVersion(null);
      setPresetError("Failed to load server versions.");
    } finally {
      setPresetLoading(false);
    }
  }, [presetType]);

  useEffect(() => {
    if (presetEnabled) void loadPresetVersions();
  }, [presetEnabled, loadPresetVersions]);

  const steps = setupSteps;

  const handleNextStep = () => {
    if (stepIndex === 1 && (!Number.isInteger(defaultPort) || defaultPort < 1024 || defaultPort > 65535)) {
      setValidationError("Choose a port between 1024 and 65535.");
      return;
    }
    setValidationError(null);
    setDirection(1);
    setStepIndex((prev) => Math.min(prev + 1, steps.length - 1));
  };

  const handlePrevStep = () => {
    setValidationError(null);
    setDirection(-1);
    setStepIndex((prev) => Math.max(prev - 1, 0));
  };

  return (
    <motion.main className="setup-wizard" initial={{ opacity: 0 }} animate={{ opacity: 1 }}>
      <section className="wizard-shell" aria-label="Configure Nodexity" aria-busy={completing}>
        <aside className="wizard-sidebar">
          <div className="wizard-brand"><span className="wizard-brand-symbol">N</span> NODEXITY</div>
          <div className="wizard-sidebar-intro"><span className="wizard-eyebrow">MAKE YOURSELF AT HOME</span><h2>Your setup.<br />Your way.</h2><p>A few choices now.<br />More time playing later.</p></div>
          <nav aria-label="Setup steps"><ol>{steps.map((step, index) => <li key={step.key} className={`${index === stepIndex ? "is-current" : ""} ${index < stepIndex ? "is-finished" : ""}`}>
            <button type="button" disabled={index > stepIndex || completing} aria-current={index === stepIndex ? "step" : undefined} onClick={() => { if (index < stepIndex) { setDirection(-1); setValidationError(null); setStepIndex(index); } }}>
              <span className="wizard-step-number">{index < stepIndex ? "✓" : `0${index + 1}`}</span><span><strong>{step.label}</strong><small>{step.detail}</small></span>{index === stepIndex && <span className="wizard-current-dot" />}
            </button>
          </li>)}</ol></nav>
          <div className="wizard-sidebar-note"><span aria-hidden="true">↺</span><p>Nothing is set in stone.<br />Change these anytime in Settings.</p></div>
        </aside>

        <div className="wizard-main">
          <header className="wizard-topbar"><span className="wizard-eyebrow">FIRST-TIME SETUP</span><span>Step <strong>{stepIndex + 1}</strong> / {steps.length}</span></header>
          <div className="wizard-progress" aria-hidden="true"><motion.div animate={{ width: `${((stepIndex + 1) / steps.length) * 100}%` }} transition={{ duration: reduceMotion ? 0 : 0.4 }} /></div>
          <div ref={stepScrollRef} className="wizard-content custom-scrollbar">
            <AnimatePresence mode="wait" initial={false} custom={direction} onExitComplete={() => { if (stepScrollRef.current) stepScrollRef.current.scrollTop = 0; }}>
              <motion.div key={stepIndex} custom={direction} onAnimationComplete={() => { if (stepScrollRef.current) stepScrollRef.current.scrollTop = 0; stepHeadingRef.current?.focus({ preventScroll: true }); }} variants={{ enter: (value: number) => ({ opacity: 0, x: reduceMotion ? 0 : value * 18 }), visible: { opacity: 1, x: 0 }, leave: (value: number) => ({ opacity: 0, x: reduceMotion ? 0 : value * -12 }) }} initial="enter" animate="visible" exit="leave" transition={{ duration: reduceMotion ? 0 : 0.22, ease: "easeOut" }}>
                <div className="wizard-page-heading"><span className="wizard-page-icon"><SetupIcon kind={stepIndex} /></span><span className="wizard-eyebrow">{steps[stepIndex].label}</span><h1 ref={stepHeadingRef} tabIndex={-1}>{steps[stepIndex].title}</h1><p>{steps[stepIndex].description}</p></div>

                {stepIndex === 0 && <>
                  <div className="wizard-storage-preview" aria-hidden="true"><div className="wizard-folder-art"><SetupIcon kind={0} /></div><div className="wizard-folder-tree"><span><i />Servers</span><span>Worlds <b>·</b> Plugins <b>·</b> Configuration</span></div><span className="wizard-local-badge">LOCAL STORAGE</span></div>
                  <div className="wizard-section"><FolderField id="setup-servers-folder" label="Server folder" value={serversPath} onBrowse={() => void handleSelectFolder('servers')} /><p className="wizard-field-help">All your Minecraft server files live here. The default folder works well for most setups.</p></div>
                  <div className="wizard-tip"><span aria-hidden="true">i</span><p><strong>A little room to grow</strong><br />An SSD with free space is a great home for your worlds. You’ll choose your backup location in the next step.</p></div>
                </>}

                {stepIndex === 1 && <>
                  <div className="wizard-section"><RamControl id="setup-default-ram" value={defaultRAM} max={maxRAM} onChange={setDefaultRAM} /><p className="wizard-field-help">A starting allocation for new servers. Each server can have its own setting.</p><div className="wizard-field wizard-port"><label htmlFor="setup-default-port">Default port</label><input id="setup-default-port" type="number" min={1024} max={65535} value={defaultPort} aria-invalid={!!validationError} aria-describedby="setup-port-help" onChange={(event) => { setDefaultPort(parseInt(event.target.value) || 0); setValidationError(null); }} /><p id="setup-port-help" className="wizard-field-help">25565 is the standard Minecraft Java port.</p></div></div>
                  <div className="wizard-section"><PreferenceRow title="Automatic backups" description="Keep a safety net for your worlds and server files."><ToggleSwitch checked={autoBackup} onChange={setAutoBackup} ariaLabel="Automatic backups" /></PreferenceRow>
                    {autoBackup && <div className="wizard-backup-options"><FolderField id="setup-backups-folder" label="Backup folder" value={backupsPath} onBrowse={() => void handleSelectFolder('backups')} /><div className="wizard-field-grid"><div className="wizard-field"><label htmlFor="setup-backup-interval">Back up every <span>(hours)</span></label><input id="setup-backup-interval" type="number" min={1} max={168} value={backupInterval} onChange={(event) => setBackupInterval(Math.max(1, Math.min(168, parseInt(event.target.value) || 24)))} /></div><div className="wizard-field"><label htmlFor="setup-backup-limit">Backups to keep</label><input id="setup-backup-limit" type="number" min={1} max={100} value={maxBackups} onChange={(event) => setMaxBackups(Math.max(1, Math.min(100, parseInt(event.target.value) || 10)))} /></div></div><p className="wizard-field-help">Older backups are removed when this limit is reached.</p></div>}
                  </div>
                </>}

                {stepIndex === 2 && <>
                  <div className="wizard-section"><PreferenceRow title="Create my first server" description="We’ll download and prepare it when you finish setup."><ToggleSwitch checked={presetEnabled} onChange={setPresetEnabled} ariaLabel="Create my first server" /></PreferenceRow></div>
                  {presetEnabled ? <>
                    <div className="wizard-presets" role="group" aria-label="Server preset">{([
                      { value: "paper_plugins", label: "Paper + Plugins", description: "EssentialsX, LuckPerms, WorldEdit & Chunky", badge: "POPULAR" },
                      { value: "vanilla", label: "Vanilla", description: "The original Minecraft experience", badge: "" },
                      { value: "java_bedrock", label: "Java + Bedrock", description: "Play together with Geyser & Floodgate", badge: "CROSSPLAY" },
                    ] as const).map((preset) => <button type="button" key={preset.value} aria-pressed={presetType === preset.value} className={presetType === preset.value ? "is-selected" : ""} onClick={() => setPresetType(preset.value)}><span className="wizard-preset-top"><span className="wizard-radio-dot" />{preset.badge && <small>{preset.badge}</small>}</span><strong>{preset.label}</strong><p>{preset.description}</p></button>)}</div>
                    <div className="wizard-section"><div className="wizard-field-grid"><div className="wizard-field"><label htmlFor="setup-server-name">Server name</label><input id="setup-server-name" type="text" value={presetName} onChange={(event) => setPresetName(event.target.value)} placeholder="My First Server" /></div><div className="wizard-field"><label htmlFor="setup-server-version">Minecraft version</label><select id="setup-server-version" value={presetVersion || ""} onChange={(event) => setPresetVersion(event.target.value || null)} disabled={presetLoading || !presetVersions.length}><option value="" disabled>{presetLoading ? "Loading versions…" : "Choose a version"}</option>{presetVersions.map((version) => <option key={version} value={version}>{version}</option>)}</select></div></div><RamControl id="setup-preset-ram" value={presetRAM} max={maxRAM} onChange={(value) => { setPresetRAM(value); setPresetRamTouched(true); }} /><PreferenceRow title="Start after setup" description="Launch your server as soon as everything is ready."><ToggleSwitch checked={presetStartNow} onChange={setPresetStartNow} ariaLabel="Start server after setup" /></PreferenceRow></div>
                    {presetError && <div className="wizard-error" role="alert">{presetError} <button type="button" onClick={() => void loadPresetVersions()}>Try again</button></div>}
                  </> : <div className="wizard-tip"><span aria-hidden="true">✓</span><p><strong>A fresh start</strong><br />Your dashboard will be ready for you. Create or import a server whenever you like.</p></div>}
                </>}

                {stepIndex === 3 && <div className="wizard-section wizard-preferences">
                  <PreferenceRow title="Startup animation" description="A short Nodexity boot sequence when you open the app."><ToggleSwitch checked={showBootSequence} onChange={setShowBootSequence} ariaLabel="Show boot sequence" /></PreferenceRow>
                  <PreferenceRow title="Keep running in the tray" description="Minimize to the system tray so Nodexity stays in the background."><ToggleSwitch checked={minimizeToTray} onChange={setMinimizeToTray} ariaLabel="Minimize to system tray" /></PreferenceRow>
                  <PreferenceRow title="Launch with Windows" description="Have Nodexity ready when you sign in to your computer."><ToggleSwitch checked={startWithWindows} onChange={setStartWithWindows} ariaLabel="Start with Windows" /></PreferenceRow>
                </div>}

                {stepIndex === 4 && <>
                  <div className="wizard-section wizard-preferences">
                    <PreferenceRow title="Server activity" description="Know when a server starts or stops."><ToggleSwitch checked={notifications.statusChanges} onChange={(value) => updateNotification('statusChanges', value)} ariaLabel="Server status changes notifications" /></PreferenceRow>
                    <PreferenceRow title="Unexpected crashes" description="Get a heads-up if a server needs your attention."><ToggleSwitch checked={notifications.crashes} onChange={(value) => updateNotification('crashes', value)} ariaLabel="Server crashes notifications" /></PreferenceRow>
                    <PreferenceRow title="Nodexity updates" description="Find out when a new app version is available."><ToggleSwitch checked={notifications.updates} onChange={(value) => updateNotification('updates', value)} ariaLabel="Update available notifications" /></PreferenceRow>
                  </div>
                  <div className="wizard-tip"><span aria-hidden="true">✓</span><p><strong>You’re all set</strong><br />{presetEnabled ? `We’ll save your choices and prepare ${presetName.trim() || "My First Server"}. Downloads can take a few minutes.` : "We’ll save your choices and take you to your dashboard."}</p></div>
                </>}
                {presetError && stepIndex !== 2 && <div className="wizard-error" role="alert">{presetError}</div>}
              </motion.div>
            </AnimatePresence>
          </div>
          <footer className="wizard-footer">
            <div>{stepIndex > 0 ? <button type="button" className="wizard-back" onClick={handlePrevStep} disabled={completing}><span aria-hidden="true">←</span> Back</button> : <span className="wizard-footer-note">Let’s make room for great worlds.</span>}</div>
            <div className="wizard-footer-action">{validationError && <span className="wizard-validation" role="alert">{validationError}</span>}<button type="button" className="wizard-next" onClick={stepIndex < steps.length - 1 ? handleNextStep : () => void handleComplete()} disabled={completing || (presetEnabled && stepIndex >= 2 && (presetLoading || !presetVersion))}>{completing ? "Setting up…" : stepIndex === steps.length - 1 ? "Finish setup" : "Continue"}<span aria-hidden="true">→</span></button></div>
          </footer>
        </div>
        {completing && <div className="wizard-saving"><SetupProgress status={completingStatus} /></div>}
      </section>
    </motion.main>
  );
}
