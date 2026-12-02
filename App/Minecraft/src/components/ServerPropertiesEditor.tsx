import { useState, useEffect } from "react";
import { motion } from "framer-motion";
import { useToast } from "./ToastProvider";
import ToggleSwitch from "./ToggleSwitch";

interface ServerPropertiesEditorProps {
  serverName: string;
}

export default function ServerPropertiesEditor({ serverName }: ServerPropertiesEditorProps) {
  const [showAdvanced, setShowAdvanced] = useState(false);
  const [search, setSearch] = useState("");
  const [loadError, setLoadError] = useState("");
  const [properties, setProperties] = useState<Record<string, string>>({});
  const [loading, setLoading] = useState(false);
  const [saving, setSaving] = useState(false);
  const [hasChanges, setHasChanges] = useState(false);
  const { notify } = useToast();

  useEffect(() => {
    loadProperties();
  }, [serverName]);

  const loadProperties = async () => {
    if (!window.electronAPI) return;
    setLoading(true);
    setLoadError("");
    try {
      const result = await window.electronAPI.server.getServerProperties(serverName);
      if (result.success) {
        setProperties(result.properties || {});
        setHasChanges(false);
      } else {
        setLoadError(result.error || "Server settings could not be loaded. Start the server once to generate them, then try again.");
      }
    } catch (error) {
      setLoadError('Could not load game settings. Try again.');
    } finally {
      setLoading(false);
    }
  };

  const handlePropertyChange = (key: string, value: string) => {
    setProperties(prev => ({ ...prev, [key]: value }));
    setHasChanges(true);
  };

  const handleSave = async () => {
    if (!window.electronAPI) return;
    setSaving(true);
    try {
      const result = await window.electronAPI.server.updateServerProperties(serverName, properties);
      if (result.success) {
        setHasChanges(false);
        notify({
          type: "success",
          title: "Properties saved",
          message: "Restart the server for changes to take effect."
        });
      } else {
        notify({
          type: "error",
          title: "Save failed",
          message: result.error || "Unable to save properties."
        });
      }
    } catch (error: unknown) {
      notify({
        type: "error",
        title: "Save failed",
        message: error instanceof Error ? error.message : "Unable to save properties."
      });
    } finally {
      setSaving(false);
    }
  };

  const propertyGroups = [
    {
      title: 'Network & Slots',
      description: 'Ports and player limits',
      items: [
        { key: 'server-port', label: 'Server Port', type: 'number' },
        { key: 'max-players', label: 'Max Players', type: 'number' }
      ]
    },
    {
      title: 'Performance',
      description: 'World simulation settings',
      items: [
        { key: 'view-distance', label: 'View Distance', type: 'number' },
        { key: 'simulation-distance', label: 'Simulation Distance', type: 'number' }
      ]
    },
    {
      title: 'Gameplay',
      description: 'Difficulty and rules',
      items: [
        { key: 'difficulty', label: 'Difficulty', type: 'select', options: ['peaceful', 'easy', 'normal', 'hard'] },
        { key: 'gamemode', label: 'Default Gamemode', type: 'select', options: ['survival', 'creative', 'adventure', 'spectator'] },
        { key: 'hardcore', label: 'Hardcore', type: 'checkbox' },
        { key: 'pvp', label: 'PvP', type: 'checkbox' }
      ]
    },
    {
      title: 'World Spawns',
      description: 'Mob spawning rules',
      items: [
        { key: 'spawn-monsters', label: 'Spawn Monsters', type: 'checkbox' },
        { key: 'spawn-animals', label: 'Spawn Animals', type: 'checkbox' },
        { key: 'spawn-npcs', label: 'Spawn NPCs', type: 'checkbox' }
      ]
    },
    {
      title: 'Access Control',
      description: 'Auth and whitelist',
      items: [
        { key: 'online-mode', label: 'Online Mode', type: 'checkbox' },
        { key: 'white-list', label: 'Whitelist', type: 'checkbox' },
        { key: 'enforce-whitelist', label: 'Enforce Whitelist', type: 'checkbox' }
      ]
    },
    {
      title: 'Messaging',
      description: 'Server announcement',
      items: [
        { key: 'motd', label: 'MOTD (Message of the Day)', type: 'text' }
      ]
    }
  ];

  const hints: Record<string, string> = {
    'difficulty': 'How challenging mobs and survival feel.', 'gamemode': 'The starting game mode for new players.',
    'hardcore': 'Players cannot respawn normally after dying.', 'pvp': 'Allow players to damage each other.',
    'white-list': 'Only approved players can join. Add names with “whitelist add PlayerName” in the console.',
    'online-mode': 'Verify Minecraft accounts. Keep enabled for a normal Java server.',
    'view-distance': 'How far players can see, in chunks. Higher values use more resources.',
    'simulation-distance': 'How far the world stays active around players. Lower values reduce server work.',
    'server-port': 'The port used in your join address. Changing it also changes how players connect.',
    'max-players': 'The maximum number of players who can join at once.',
    'motd': 'The description players see in their Minecraft server list.',
  };
  const advancedGroups = ['Network & Slots', 'Performance', 'Access Control'];
  const knownKeys = new Set(propertyGroups.flatMap(group => group.items.map(prop => prop.key)));
  if (showAdvanced) propertyGroups.push({ title: 'Other server properties', description: 'Additional settings from your server.properties file. Edit these only when you know what they do.', items: Object.keys(properties).filter(key => !knownKeys.has(key)).sort().map(key => ({ key, label: key, type: 'text' })) });
  const visibleGroups = propertyGroups.filter(group => showAdvanced || !advancedGroups.includes(group.title)).map(group => ({ ...group, items: group.items.filter(prop => `${prop.label} ${prop.key}`.toLowerCase().includes(search.toLowerCase())) })).filter(group => group.items.length);

  if (loading) {
    return (
      <div className="h-full flex items-center justify-center">
        <div className="text-text-muted font-mono">Loading properties...</div>
      </div>
    );
  }

  return (
    <div className="h-full overflow-y-auto p-8 custom-scrollbar">
      <div className="max-w-3xl mx-auto">
        <div className="mb-6 flex items-center justify-between">
          <div>
            <h2 className="text-xl font-semibold text-text-primary font-mono mb-2">
              Game settings
            </h2>
            <p className="text-text-secondary font-mono text-sm">
              Make the world yours. Save your changes, then restart the server to apply them.
            </p>
          </div>
          {hasChanges && (
            <motion.button
              onClick={handleSave}
              disabled={saving}
              className="btn-primary disabled:opacity-50"
              whileHover={{ scale: saving ? 1 : 1.02 }}
              whileTap={{ scale: saving ? 1 : 0.98 }}
            >
              {saving ? 'SAVING...' : 'SAVE CHANGES'}
            </motion.button>
          )}
        </div>

        {loadError ? <div className="app-server-start-error" role="alert"><p>{loadError}</p><button onClick={loadProperties}>Try again</button></div> : <>
        <div className="game-settings-toolbar"><input type="search" aria-label="Search game settings" placeholder="Find a setting…" value={search} onChange={event => setSearch(event.target.value)} /><button className="btn-secondary" aria-pressed={showAdvanced} onClick={() => setShowAdvanced(!showAdvanced)}>{showAdvanced ? 'Hide advanced settings' : 'Show advanced settings'}</button></div>
        {!visibleGroups.length && <p className="text-text-secondary mb-4">No matching settings. Try another search or show advanced settings.</p>}
        <div className="grid gap-6 lg:grid-cols-2">
          {visibleGroups.map((group) => (
            <div key={group.title} className="system-card p-5">
              <div className="mb-4">
                <h3 className="text-sm font-semibold text-text-primary font-mono uppercase tracking-wider">
                  {group.title}
                </h3>
                <p className="text-xs text-text-muted font-mono mt-1">
                  {group.description}
                </p>
              </div>
              <div className="grid gap-4">
                {group.items.map((prop) => {
                  const value = properties[prop.key] || '';
                  return (
                    <div key={prop.key}>
                      <label htmlFor={`property-${prop.key}`} className="block text-xs font-semibold text-text-secondary font-mono mb-2 uppercase tracking-wider">
                        {prop.label}
                      </label>
                      {prop.type === 'checkbox' ? (
                        <div className="flex items-center gap-3">
                          <ToggleSwitch
                            checked={value === 'true'}
                            onChange={(checked) => handlePropertyChange(prop.key, checked ? 'true' : 'false')}
                            ariaLabel={`${prop.label} toggle`}
                          />
                          <span className="text-sm text-text-secondary font-mono">
                            {value === 'true' ? 'Enabled' : 'Disabled'}
                          </span>
                        </div>
                      ) : prop.type === 'select' ? (
                        <select
                          id={`property-${prop.key}`}
                          value={value}
                          onChange={(e) => handlePropertyChange(prop.key, e.target.value)}
                          className="select-custom w-full"
                        >
                          {prop.options?.map((opt) => (
                            <option key={opt} value={opt}>
                              {opt}
                            </option>
                          ))}
                        </select>
                      ) : (
                        <input
                          id={`property-${prop.key}`}
                          type={prop.type}
                          value={value}
                          onChange={(e) => handlePropertyChange(prop.key, e.target.value)}
                          className="w-full bg-background-secondary border border-border px-4 py-2 text-text-primary font-mono text-sm focus:outline-none focus:border-accent/50 rounded"
                        />
                      )}
                      {hints[prop.key] && <p className="setting-hint">{hints[prop.key]}</p>}
                    </div>
                  );
                })}
              </div>
            </div>
          ))}
        </div>
        </>}
      </div>
    </div>
  );
}


