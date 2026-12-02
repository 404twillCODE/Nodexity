// Gives the existing React UI the same `window.electronAPI` it had under Electron.
(() => {
  const invoke = (cmd, args) => window.__TAURI__.core.invoke(cmd, args);
  const listen = (name, callback) => {
    const off = window.__TAURI__.event.listen(name, (e) => callback(e.payload));
    return () => off.then((f) => f());
  };
  const logListeners = [];
  const missing = (name) => () => Promise.reject(new Error(`${name} is not ported to Rust yet`));

  // Every preload method exists; the ones not ported yet fail loudly. See RUST-PORT.md.
  const server = Object.fromEntries([
    'checkJava',
    'getPaperVersions',
    'getSpigotVersions',
    'getVanillaVersions',
    'getFabricVersions',
    'getForgeVersions',
    'getPurpurVersions',
    'getVelocityVersions',
    'getWaterfallVersions',
    'getBungeeCordVersions',
    'selectJarFile',
    'getSystemInfo',
    'isSetupComplete',
    'getAppSettings',
    'saveAppSettings',
    'completeSetup',
    'resetSetup',
    'showFolderDialog',
    'listServers',
    'findAvailablePort',
    'createServer',
    'importServer',
    'startServer',
    'stopServer',
    'restartServer',
    'killServer',
    'getServerLogs',
    'setupLogStreaming',
    'getPlayerCount',
    'updateServerRAM',
    'sendCommand',
    'getServerFiles',
    'readServerFile',
    'readServerFileBinary',
    'writeServerFile',
    'writeServerFileBinary',
    'readServerFileNbt',
    'writeServerFileNbt',
    'getServerConfig',
    'listPlugins',
    'deletePlugin',
    'checkJarSupportsPlugins',
    'getModrinthPlugins',
    'installEssentialsXFromGitHub',
    'installModrinthPlugin',
    'listMods',
    'deleteMod',
    'checkJarSupportsMods',
    'getModrinthMods',
    'installModrinthMod',
    'installGeyserFloodgate',
    'listWorlds',
    'deleteWorld',
    'getServerProperties',
    'updateServerProperties',
    'deleteServer',
    'getServerUsage',
    'getAllServersUsage',
    'getServersDiskUsage',
    'onServerLog',
    'removeServerLogListener',
    'onAppSettingsUpdated',
    'onUpdateAvailable',
  ].map((name) => [name, missing(name)]));

  const versions = (kind) => () => invoke('get_versions', { kind });
  Object.assign(server, {
    getPaperVersions: versions('paper'),
    getSpigotVersions: versions('spigot'),
    getVanillaVersions: versions('vanilla'),
    getFabricVersions: versions('fabric'),
    getForgeVersions: versions('forge'),
    getPurpurVersions: versions('purpur'),
    getVelocityVersions: versions('velocity'),
    getWaterfallVersions: versions('waterfall'),
    getBungeeCordVersions: versions('bungeecord'),
    createServer: (serverName, serverType, version, ramGB, port, manualJarPath, displayName) =>
      invoke('create_server', { serverName, serverType, version, ramGb: ramGB, port, manualJarPath, displayName }),
    importServer: (sourceFolderPath, serverName) => invoke('import_server', { sourceFolderPath, serverName }),
    updateServerRAM: (serverName, ramGB) => invoke('update_server_ram', { serverName, ramGb: ramGB }),
    checkJava: () => invoke('check_java'),
    isSetupComplete: () => invoke('is_setup_complete'),
    getAppSettings: () => invoke('get_app_settings'),
    saveAppSettings: (settings) => invoke('save_app_settings', { settings }),
    completeSetup: (settings) => invoke('complete_setup', { settings }),
    resetSetup: () => invoke('reset_setup'),
    listServers: () => invoke('list_servers'),
    startServer: (serverName, ramGB) => invoke('start_server', { serverName, ramGb: ramGB }),
    stopServer: (serverName) => invoke('stop_server', { serverName }),
    restartServer: (serverName, ramGB) => invoke('restart_server', { serverName, ramGb: ramGB }),
    killServer: (serverName) => invoke('kill_server', { serverName }),
    deleteServer: (serverName) => invoke('delete_server', { serverName }),
    sendCommand: (serverName, command) => invoke('send_server_command', { serverName, command }),
    getServerLogs: (serverName, maxLines) => invoke('get_server_logs', { serverName, maxLines }),
    getPlayerCount: (serverName) => invoke('get_player_count', { serverName }),
    findAvailablePort: (startPort) => invoke('find_available_port', { startPort }),
    setupLogStreaming: (serverName) => invoke('setup_log_streaming', { serverName }),
    getServerConfig: (serverName) => invoke('get_server_config', { serverName }),
    onServerLog: (callback) => { logListeners.push(listen('server-log', callback)); },
    removeServerLogListener: () => { logListeners.splice(0).forEach((off) => off()); },
    onAppSettingsUpdated: (callback) => listen('app-settings-updated', callback),
    onUpdateAvailable: (callback) => listen('update-available', callback),
  });

  const platform = navigator.userAgent.includes('Windows') ? 'win32'
    : navigator.userAgent.includes('Mac') ? 'darwin' : 'linux';
  const windowAction = (action) => invoke('window_action', { action });
  window.electronAPI = {
    platform,
    windowControls: {
      minimize: () => windowAction('minimize'),
      maximize: () => windowAction('maximize'),
      close: () => windowAction('close'),
      onClosePrompt: (callback) => listen('close-prompt', callback),
      respondToClosePrompt: () => {},
    },
    server,
  };

  // Tauri has no `-webkit-app-region`, so drag from the same classes by hand.
  document.addEventListener('mousedown', (e) => {
    if (e.button !== 0 || e.target.closest('.-webkit-app-region-no-drag, button')) return;
    if (e.target.closest('.-webkit-app-region-drag')) window.__TAURI__.window.getCurrentWindow().startDragging();
  });

  window.addEventListener('load', async () => {
    if (!(await invoke('smoke_enabled'))) return;
    setTimeout(async () => {
      await invoke('smoke_report', { report: {
        text: document.body.innerText.slice(0, 2000),
        java: await server.checkJava(),
        setupComplete: await server.isSetupComplete(),
        servers: await server.listServers(),
      } });
    }, 8000);
  });
})();
