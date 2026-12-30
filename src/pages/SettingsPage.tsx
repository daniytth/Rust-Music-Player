import { useEffect, useRef, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import type { IconType } from "react-icons";
import {
  MdHeadphones,
  MdDownload,
  MdMic,
  MdSystemUpdate,
} from "react-icons/md";
import { SiDiscord } from "react-icons/si";
import { api } from "../services/tauri";
import { useLyrics } from "../stores/lyrics";
import { useDiscord } from "../stores/discord";
import { usePlayer } from "../stores/player";
import { useSleepTimer } from "../stores/sleepTimer";
import type { ProviderInfo } from "../types/lyrics";
import type { AudioDevice, RgMode, EqState, EqPreset } from "../types/audio";
import type { BrowserInfo, YtdlpOptions } from "../types/downloads";
import UpdateChecker from "../components/UpdateChecker";

type SettingsTab = "playback" | "downloads" | "lyrics" | "discord" | "updates";

const TABS: { id: SettingsTab; label: string; Icon: IconType }[] = [
  { id: "playback", label: "Playback", Icon: MdHeadphones },
  { id: "downloads", label: "Downloads", Icon: MdDownload },
  { id: "lyrics", label: "Lyrics", Icon: MdMic },
  { id: "discord", label: "Discord", Icon: SiDiscord },
  { id: "updates", label: "Updates", Icon: MdSystemUpdate },
];

const FORMATS: { value: string; label: string }[] = [
  { value: "m4a", label: "M4A (AAC) — most compatible" },
  { value: "mp3", label: "MP3 — universal" },
  { value: "opus", label: "Opus — best quality/size" },
  { value: "flac", label: "FLAC — lossless" },
  { value: "wav", label: "WAV — uncompressed" },
  { value: "best", label: "Original container — no re-encode" },
];

const EQ_BAND_FREQS = [
  31.25, 62.5, 125, 250, 500, 1000, 2000, 4000, 8000, 16000,
];

function formatBandFreq(hz: number): string {
  if (hz >= 1000) return `${hz / 1000}K`;
  return `${Math.round(hz)}`;
}

function formatRemaining(secs: number): string {
  if (secs >= 60) return `${Math.floor(secs / 60)}m ${secs % 60}s`;
  return `${secs}s`;
}

export default function SettingsPage() {
  const [tab, setTab] = useState<SettingsTab>("playback");
  const {
    providers,
    loadProviders,
    toggleProvider,
    reorderProviders,
    resetProviders,
    clearCache,
  } = useLyrics();
  const [cacheCleared, setCacheCleared] = useState(false);

  const [ytKey, setYtKey] = useState("");
  const [ytKeySaved, setYtKeySaved] = useState(false);

  const [downloadDir, setDownloadDir] = useState("");
  const [downloadDirSaved, setDownloadDirSaved] = useState(false);

  const [ytdlpPath, setYtdlpPath] = useState("");
  const [ytdlpDetected, setYtdlpDetected] = useState<string | null>(null);
  const [ytdlpSaved, setYtdlpSaved] = useState(false);

  const [ytdlpExtra, setYtdlpExtra] = useState("");
  const [ytdlpExtraSaved, setYtdlpExtraSaved] = useState(false);

  const [ytdlpOptions, setYtdlpOptions] = useState<YtdlpOptions>({
    format: "m4a",
    embedMetadata: true,
    embedThumbnail: false,
  });

  const [cookiesFrom, setCookiesFrom] = useState("");
  const [cookiesSaved, setCookiesSaved] = useState(false);
  const [browsers, setBrowsers] = useState<BrowserInfo[]>([]);

  const [audioCacheMsg, setAudioCacheMsg] = useState<string | null>(null);

  const [lrcredUa, setLrcredUa] = useState("");
  const [lrcredUaSaved, setLrcredUaSaved] = useState(false);

  const [devices, setDevices] = useState<AudioDevice[]>([]);
  const [audioDevice, setAudioDevice] = useState<string | null>(null);
  const [deviceSwitching, setDeviceSwitching] = useState(false);

  // v1.8.0 — folder watcher
  const [watchedFolder, setWatchedFolder] = useState<string | null>(null);

  // v1.5.0
  const {
    speed,
    replaygainMode,
    crossfadeSecs,
    fadeSkipOnTranscode,
    setSpeed,
    setReplaygainMode,
    setCrossfadeSecs,
    setFadeSkipOnTranscode,
  } = usePlayer();
  const {
    info: timerInfo,
    set: setTimer,
    cancel: cancelTimer,
  } = useSleepTimer();
  const [localSpeed, setLocalSpeed] = useState(speed);
  const [localCrossfade, setLocalCrossfade] = useState(0);

  // v1.6.0 — Equalizer
  const [eq, setEqState] = useState<EqState>({
    enabled: false,
    preset: "flat",
    gains: Array(10).fill(0) as number[],
  });
  const [eqPresets, setEqPresets] = useState<EqPreset[]>([]);
  const [eqDirty, setEqDirty] = useState(false);
  const eqApplyTimer = useRef<number | null>(null);

  const {
    config: discordCfg,
    status: discordStatus,
    loadConfig: loadDiscord,
    saveConfig: saveDiscord,
    loadStatus: loadDiscordStatus,
  } = useDiscord();
  const [localAppId, setLocalAppId] = useState("");
  const [localImageKey, setLocalImageKey] = useState("");

  useEffect(() => {
    loadProviders();
    api.youtubeGetApiKey().then((k) => setYtKey(k ?? ""));
    api.downloadGetDir().then(setDownloadDir);
    api.ytdlpGetPath().then((p) => setYtdlpDetected(p));
    api.ytdlpGetExtraArgs().then((a) => setYtdlpExtra(a ?? ""));
    api.ytdlpGetCookiesFromBrowser().then((c) => setCookiesFrom(c ?? ""));
    api
      .ytdlpAvailableBrowsers()
      .then(setBrowsers)
      .catch(() => {});
    api
      .ytdlpGetOptions()
      .then(setYtdlpOptions)
      .catch(() => {});
    api.lrcredGetUserAgent().then((ua) => setLrcredUa(ua ?? ""));
    api
      .listAudioDevices()
      .then(setDevices)
      .catch(() => {});
    api
      .getAudioDevice()
      .then(setAudioDevice)
      .catch(() => {});
    api
      .eqPresets()
      .then(setEqPresets)
      .catch(() => {});
    api
      .getEq()
      .then(setEqState)
      .catch(() => {});
    api
      .watcherStatus()
      .then(setWatchedFolder)
      .catch(() => {});
    loadDiscord();
    loadDiscordStatus();
  }, [loadProviders, loadDiscord, loadDiscordStatus]);

  useEffect(() => {
    if (discordCfg) {
      setLocalAppId(discordCfg.appId);
      setLocalImageKey(discordCfg.largeImageKey);
    }
  }, [discordCfg]);

  useEffect(() => {
    setLocalSpeed(speed);
  }, [speed]);

  useEffect(() => {
    setLocalCrossfade(crossfadeSecs);
  }, [crossfadeSecs]);

  useEffect(() => {
    if (!eqDirty) return;
    if (eqApplyTimer.current) window.clearTimeout(eqApplyTimer.current);
    eqApplyTimer.current = window.setTimeout(() => {
      api.setEq(eq).catch(() => {});
      setEqDirty(false);
    }, 500);
    return () => {
      if (eqApplyTimer.current) window.clearTimeout(eqApplyTimer.current);
    };
  }, [eq, eqDirty]);

  async function onClearLyricsCache() {
    await clearCache();
    setCacheCleared(true);
    setTimeout(() => setCacheCleared(false), 2000);
  }

  async function onClearAudioCache() {
    try {
      const count = await api.audioCacheClear();
      setAudioCacheMsg(
        `Cleared ${count} cached file${count === 1 ? "" : "s"}.`,
      );
      setTimeout(() => setAudioCacheMsg(null), 3000);
    } catch (e) {
      setAudioCacheMsg(`Failed: ${e}`);
    }
  }

  async function saveYtKey() {
    await api.youtubeSetApiKey(ytKey.trim());
    setYtKeySaved(true);
    setTimeout(() => setYtKeySaved(false), 2000);
  }

  async function saveDownloadDir() {
    await api.downloadSetDir(downloadDir.trim());
    setDownloadDirSaved(true);
    setTimeout(() => setDownloadDirSaved(false), 2000);
  }

  async function pickDownloadDir() {
    const picked = await open({ directory: true, multiple: false });
    if (picked && !Array.isArray(picked)) setDownloadDir(picked);
  }

  async function saveYtdlpPath() {
    await api.ytdlpSetPath(ytdlpPath.trim());
    setYtdlpSaved(true);
    const detected = await api.ytdlpGetPath();
    setYtdlpDetected(detected);
    setTimeout(() => setYtdlpSaved(false), 2000);
  }

  async function pickYtdlpPath() {
    const picked = await open({ multiple: false });
    if (picked && !Array.isArray(picked)) setYtdlpPath(picked);
  }

  async function saveYtdlpExtra() {
    await api.ytdlpSetExtraArgs(ytdlpExtra.trim());
    setYtdlpExtraSaved(true);
    setTimeout(() => setYtdlpExtraSaved(false), 2000);
  }

  async function updateYtdlpOptions(next: YtdlpOptions) {
    setYtdlpOptions(next);
    try {
      await api.ytdlpSetOptions(next);
    } catch (e) {
      console.error("Failed to save yt-dlp options:", e);
    }
  }

  async function saveCookies() {
    await api.ytdlpSetCookiesFromBrowser(cookiesFrom.trim());
    setCookiesSaved(true);
    setTimeout(() => setCookiesSaved(false), 2000);
  }

  async function saveLrcredUa() {
    await api.lrcredSetUserAgent(lrcredUa.trim());
    setLrcredUaSaved(true);
    setTimeout(() => setLrcredUaSaved(false), 2000);
  }

  async function handleDeviceChange(e: React.ChangeEvent<HTMLSelectElement>) {
    const value = e.target.value;
    const newDevice = value === "" ? null : value;
    setDeviceSwitching(true);
    try {
      const actual = await api.setAudioDevice(newDevice);
      setAudioDevice(actual);
    } catch (err) {
      console.error("Device switch failed:", err);
    } finally {
      setDeviceSwitching(false);
    }
  }

  async function commitSpeed() {
    if (localSpeed !== speed) {
      await setSpeed(localSpeed);
    }
  }

  async function commitCrossfade() {
    if (localCrossfade !== crossfadeSecs) {
      await setCrossfadeSecs(localCrossfade);
    }
  }

  // ---- EQ helpers ----

  function toggleEqEnabled(enabled: boolean) {
    setEqState((prev) => ({ ...prev, enabled }));
    setEqDirty(true);
  }

  function changeEqPreset(presetId: string) {
    if (presetId === "custom") {
      setEqState((prev) => ({ ...prev, preset: "custom" }));
    } else {
      const preset = eqPresets.find((p) => p.id === presetId);
      if (preset) {
        setEqState((prev) => ({
          ...prev,
          preset: presetId,
          gains: [...preset.gains],
        }));
      }
    }
    setEqDirty(true);
  }

  function updateEqGain(index: number, value: number) {
    setEqState((prev) => {
      const next = [...prev.gains];
      next[index] = value;
      return { ...prev, preset: "custom", gains: next };
    });
    setEqDirty(true);
  }

  function move(id: string, direction: -1 | 1) {
    const idx = providers.findIndex((p) => p.id === id);
    const target = idx + direction;
    if (target < 0 || target >= providers.length) return;
    const ids = providers.map((p) => p.id);
    [ids[idx], ids[target]] = [ids[target], ids[idx]];
    reorderProviders(ids);
  }

  const inputStyle: React.CSSProperties = {
    padding: "6px 10px",
    borderRadius: 8,
    border: "1px solid var(--md-outline)",
    background: "transparent",
    color: "inherit",
    flex: 1,
    maxWidth: 480,
  };

  const checkboxRowStyle: React.CSSProperties = {
    display: "flex",
    alignItems: "center",
    gap: 8,
    marginBottom: 6,
  };

  const codeStyle: React.CSSProperties = {
    background: "var(--md-surface-variant)",
    padding: "1px 6px",
    borderRadius: 4,
    fontFamily: "var(--md-font-mono)",
    fontSize: "0.9em",
  };

  function Switch({
    checked,
    onChange,
    disabled,
  }: {
    checked: boolean;
    onChange: (v: boolean) => void;
    disabled?: boolean;
  }) {
    return (
      <button
        type="button"
        role="switch"
        aria-checked={checked}
        disabled={disabled}
        onClick={() => !disabled && onChange(!checked)}
        style={{
          width: 40,
          height: 22,
          borderRadius: 11,
          padding: 2,
          border: "none",
          background: checked
            ? "var(--md-primary)"
            : "var(--md-surface-variant)",
          position: "relative",
          cursor: disabled ? "not-allowed" : "pointer",
          opacity: disabled ? 0.5 : 1,
          transition: "background 150ms ease",
          display: "inline-flex",
          alignItems: "center",
        }}
      >
        <span
          style={{
            width: 18,
            height: 18,
            borderRadius: "50%",
            background: checked ? "var(--md-on-primary)" : "var(--md-outline)",
            transform: checked ? "translateX(18px)" : "translateX(0)",
            transition: "transform 150ms ease",
          }}
        />
      </button>
    );
  }

  return (
    <section>
      <h1>Settings</h1>

      <nav className="settings-tabs" role="tablist">
        {TABS.map(({ id, label, Icon }) => (
          <button
            key={id}
            role="tab"
            aria-selected={tab === id}
            className={`settings-tab${tab === id ? " active" : ""}`}
            onClick={() => setTab(id)}
          >
            <Icon size={16} aria-hidden />
            <span>{label}</span>
          </button>
        ))}
      </nav>

      {tab === "playback" && renderPlaybackTab()}
      {tab === "downloads" && renderDownloadsTab()}
      {tab === "lyrics" && renderLyricsTab()}
      {tab === "discord" && renderDiscordTab()}
      {tab === "updates" && renderUpdatesTab()}

      <style>{`
        .settings-tabs {
          display: flex;
          gap: 4px;
          border-bottom: 1px solid var(--md-surface-variant);
          margin-bottom: 24px;
          overflow-x: auto;
        }
        .settings-tab {
          display: inline-flex;
          align-items: center;
          gap: 6px;
          padding: 10px 16px;
          border-radius: 8px 8px 0 0;
          color: var(--md-on-surface-variant);
          font-size: 14px;
          font-weight: 500;
          white-space: nowrap;
          border-bottom: 2px solid transparent;
          margin-bottom: -1px;
          background: transparent;
        }
        .settings-tab:hover:not(:disabled) {
          background: color-mix(in srgb, currentColor 6%, transparent);
        }
        .settings-tab.active {
          color: var(--md-primary);
          border-bottom-color: var(--md-primary);
        }
      `}</style>
    </section>
  );

  function renderPlaybackTab() {
    return (
      <>
        <h2>Output device</h2>
        <p style={{ color: "var(--md-on-surface-variant)" }}>
          Choose where audio plays. Switching devices briefly stops and resumes
          the current track — Bluetooth devices may take a second to connect.
        </p>
        <div
          style={{
            display: "flex",
            gap: 8,
            alignItems: "center",
            margin: "8px 0 24px",
          }}
        >
          <select
            value={audioDevice ?? ""}
            onChange={handleDeviceChange}
            disabled={deviceSwitching}
            style={{
              padding: "8px 12px",
              borderRadius: 8,
              border: "1px solid var(--md-outline)",
              background: "var(--md-surface)",
              color: "var(--md-on-surface)",
              minWidth: 280,
              maxWidth: 500,
              flex: 1,
            }}
          >
            {devices.map((d) => (
              <option key={d.name || "__default__"} value={d.name}>
                {d.displayName}
              </option>
            ))}
          </select>
          {deviceSwitching && (
            <span
              style={{ color: "var(--md-on-surface-variant)", fontSize: 13 }}
            >
              Switching…
            </span>
          )}
        </div>

        <h2>Equalizer</h2>
        <p style={{ color: "var(--md-on-surface-variant)" }}>
          10-band graphic equalizer. Changes apply with a brief pause — the app
          rebuilds the audio pipeline at the current position.
        </p>

        <div
          style={{
            display: "flex",
            gap: 16,
            alignItems: "center",
            margin: "8px 0 16px",
            flexWrap: "wrap",
          }}
        >
          <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
            <Switch checked={eq.enabled} onChange={toggleEqEnabled} />
            <span style={{ fontSize: 14 }}>
              {eq.enabled ? "Enabled" : "Disabled"}
            </span>
          </div>

          <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
            <label
              style={{ fontSize: 13, color: "var(--md-on-surface-variant)" }}
            >
              Preset:
            </label>
            <select
              value={eq.preset}
              onChange={(e) => changeEqPreset(e.target.value)}
              disabled={!eq.enabled}
              style={{
                padding: "6px 10px",
                borderRadius: 8,
                border: "1px solid var(--md-outline)",
                background: "var(--md-surface)",
                color: "var(--md-on-surface)",
                minWidth: 160,
                opacity: eq.enabled ? 1 : 0.5,
              }}
            >
              {eqPresets.map((p) => (
                <option key={p.id} value={p.id}>
                  {p.name}
                </option>
              ))}
              <option value="custom">Custom</option>
            </select>
          </div>
        </div>

        <div
          className="eq-bands"
          style={{
            display: "flex",
            gap: 10,
            padding: "16px 4px 20px",
            background: "var(--md-surface-variant)",
            borderRadius: 12,
            marginBottom: 24,
            opacity: eq.enabled ? 1 : 0.55,
          }}
        >
          {EQ_BAND_FREQS.map((freq, i) => (
            <div
              key={i}
              className="eq-band"
              style={{
                flex: 1,
                display: "flex",
                flexDirection: "column",
                alignItems: "center",
                gap: 6,
              }}
            >
              <span
                style={{
                  fontSize: 11,
                  color: "var(--md-on-surface-variant)",
                  fontWeight: 500,
                }}
              >
                {formatBandFreq(freq)}
              </span>
              <input
                type="range"
                min={-12}
                max={12}
                step={0.5}
                value={eq.gains[i] ?? 0}
                onChange={(e) => updateEqGain(i, Number(e.target.value))}
                disabled={!eq.enabled}
                className="eq-slider"
                style={{
                  writingMode:
                    "vertical-lr" as React.CSSProperties["writingMode"],
                  direction: "rtl",
                  width: 24,
                  height: 130,
                  accentColor: "var(--md-primary)",
                  cursor: eq.enabled ? "pointer" : "not-allowed",
                }}
              />
              <span
                style={{
                  fontSize: 10,
                  color: "var(--md-on-surface-variant)",
                  minWidth: 36,
                  textAlign: "center",
                }}
              >
                {(eq.gains[i] ?? 0) >= 0 ? "+" : ""}
                {(eq.gains[i] ?? 0).toFixed(1)}
              </span>
            </div>
          ))}
        </div>

        <h2>Crossfade</h2>
        <p style={{ color: "var(--md-on-surface-variant)" }}>
          When greater than 0, the outgoing track fades out while the next fades
          in. At 0, tracks transition gaplessly — the next starts the moment the
          previous ends, with no silence.
        </p>
        <div
          style={{
            display: "flex",
            gap: 12,
            alignItems: "center",
            margin: "8px 0 12px",
          }}
        >
          <input
            type="range"
            min={0}
            max={12}
            step={0.5}
            value={localCrossfade}
            onChange={(e) => setLocalCrossfade(Number(e.target.value))}
            onPointerUp={commitCrossfade}
            onKeyUp={commitCrossfade}
            style={{ flex: 1, maxWidth: 400 }}
          />
          <span style={{ minWidth: 64, textAlign: "right", fontSize: 14 }}>
            {localCrossfade === 0 ? "Gapless" : `${localCrossfade.toFixed(1)}s`}
          </span>
          {localCrossfade !== 0 && (
            <button
              onClick={async () => {
                setLocalCrossfade(0);
                await setCrossfadeSecs(0);
              }}
            >
              Gapless
            </button>
          )}
        </div>
        <label
          style={{
            display: "flex",
            alignItems: "center",
            gap: 8,
            margin: "8px 0 24px",
            fontSize: 13,
            color:
              localCrossfade === 0 ? "var(--md-on-surface-variant)" : "inherit",
            opacity: localCrossfade === 0 ? 0.5 : 1,
          }}
        >
          <input
            type="checkbox"
            checked={fadeSkipOnTranscode}
            onChange={(e) => setFadeSkipOnTranscode(e.target.checked)}
            disabled={localCrossfade === 0}
          />
          Skip crossfade when the incoming track needs ffmpeg transcode
          <span style={{ fontSize: 11, opacity: 0.7 }}>
            (transcode blocks for 1–3s — can't be hidden inside a fade)
          </span>
        </label>

        <h2>ReplayGain</h2>
        <p style={{ color: "var(--md-on-surface-variant)" }}>
          Normalizes volume across tracks by reading ReplayGain tags. Peak
          values are respected to prevent clipping.
        </p>
        <div
          style={{
            display: "flex",
            gap: 8,
            alignItems: "center",
            margin: "8px 0 24px",
          }}
        >
          <select
            value={replaygainMode}
            onChange={(e) => setReplaygainMode(e.target.value as RgMode)}
            style={{
              padding: "8px 12px",
              borderRadius: 8,
              border: "1px solid var(--md-outline)",
              background: "var(--md-surface)",
              color: "var(--md-on-surface)",
              minWidth: 200,
            }}
          >
            <option value="off">Off</option>
            <option value="track">Per-track gain</option>
            <option value="album">Per-album gain</option>
          </select>
        </div>

        <h2>Playback speed</h2>
        <p style={{ color: "var(--md-on-surface-variant)" }}>
          Pitch shifts at speeds other than 1× — this uses simple resampling.
        </p>
        <div
          style={{
            display: "flex",
            gap: 12,
            alignItems: "center",
            margin: "8px 0 24px",
          }}
        >
          <input
            type="range"
            min={0.5}
            max={2.0}
            step={0.05}
            value={localSpeed}
            onChange={(e) => setLocalSpeed(Number(e.target.value))}
            onPointerUp={commitSpeed}
            onKeyUp={commitSpeed}
            style={{ flex: 1, maxWidth: 400 }}
          />
          <span style={{ minWidth: 64, textAlign: "right", fontSize: 14 }}>
            {localSpeed.toFixed(2)}×
          </span>
          {localSpeed !== 1 && (
            <button
              onClick={async () => {
                setLocalSpeed(1);
                await setSpeed(1);
              }}
            >
              Reset
            </button>
          )}
        </div>

        <h2>Sleep timer</h2>
        <p style={{ color: "var(--md-on-surface-variant)" }}>
          {timerInfo
            ? timerInfo.kind === "end-of-track"
              ? "Active: stop when the current track ends."
              : `Active: pauses in ${formatRemaining(timerInfo.remaining_secs)}.`
            : "Not active. Also available from the timer button in the playback bar."}
        </p>
        <div
          style={{
            display: "flex",
            gap: 8,
            alignItems: "center",
            flexWrap: "wrap",
            margin: "8px 0 24px",
          }}
        >
          <button
            onClick={() => setTimer("end-of-track")}
            disabled={timerInfo?.kind === "end-of-track"}
          >
            End of track
          </button>
          <button onClick={() => setTimer("minutes", 5)}>5 min</button>
          <button onClick={() => setTimer("minutes", 15)}>15 min</button>
          <button onClick={() => setTimer("minutes", 30)}>30 min</button>
          <button onClick={() => setTimer("minutes", 60)}>60 min</button>
          {timerInfo && (
            <button
              onClick={() => cancelTimer()}
              style={{ color: "var(--md-error)" }}
            >
              Cancel
            </button>
          )}
        </div>

        <h2>Folder watcher</h2>
        <p style={{ color: "var(--md-on-surface-variant)" }}>
          When enabled, the app watches the current music folder and imports new
          audio files automatically. Duplicates are skipped, so this is safe to
          leave on. Only one folder is watched at a time — change it by scanning
          a new folder.
        </p>
        <div
          style={{
            display: "flex",
            gap: 8,
            alignItems: "center",
            margin: "8px 0 24px",
          }}
        >
          <span style={{ fontSize: 13 }}>
            {watchedFolder ? (
              <>
                Watching: <code>{watchedFolder}</code>
              </>
            ) : (
              "Not watching"
            )}
          </span>
          {watchedFolder && (
            <button
              onClick={async () => {
                await api.watcherStop();
                setWatchedFolder(null);
              }}
            >
              Stop
            </button>
          )}
        </div>

        <h2>Audio transcode cache</h2>
        <p style={{ color: "var(--md-on-surface-variant)" }}>
          When a file can't be decoded directly (e.g. some Opus or WebM
          variants), the app transcodes it once with ffmpeg and caches the
          result. Clearing the cache frees disk space; tracks will be
          re-transcoded on next play.
        </p>
        <div
          style={{
            display: "flex",
            gap: 8,
            alignItems: "center",
            margin: "8px 0 24px",
          }}
        >
          <button onClick={onClearAudioCache}>
            Clear audio transcode cache
          </button>
          {audioCacheMsg && (
            <span style={{ color: "var(--md-primary)" }}>{audioCacheMsg}</span>
          )}
        </div>
      </>
    );
  }

  function renderDownloadsTab() {
    const canEmbedThumbnail =
      ytdlpOptions.format !== "wav" && ytdlpOptions.format !== "best";

    return (
      <>
        <h2>Download directory</h2>
        <p style={{ color: "var(--md-on-surface-variant)" }}>
          Destination folder for downloaded audio files.
        </p>
        <div
          style={{
            display: "flex",
            gap: 8,
            alignItems: "center",
            margin: "8px 0 24px",
          }}
        >
          <input
            style={inputStyle}
            value={downloadDir}
            onChange={(e) => setDownloadDir(e.target.value)}
          />
          <button onClick={pickDownloadDir}>Browse…</button>
          <button onClick={saveDownloadDir}>Save</button>
          {downloadDirSaved && (
            <span style={{ color: "var(--md-primary)" }}>Saved ✓</span>
          )}
        </div>

        <h2>YouTube Search</h2>
        <p style={{ color: "var(--md-on-surface-variant)" }}>
          YouTube search uses the official Data API v3 when a key is provided,
          or HTML scraping as a fallback. Create an API key in the{" "}
          <a
            href="https://console.cloud.google.com/apis/credentials"
            target="_blank"
            rel="noreferrer"
            style={{ color: "var(--md-primary)" }}
          >
            Google Cloud Console
          </a>{" "}
          and enable "YouTube Data API v3".
        </p>
        <div
          style={{
            display: "flex",
            gap: 8,
            alignItems: "center",
            margin: "8px 0 24px",
          }}
        >
          <input
            style={inputStyle}
            value={ytKey}
            onChange={(e) => setYtKey(e.target.value)}
            placeholder="AIza…"
            type="password"
          />
          <button onClick={saveYtKey}>Save</button>
          {ytKeySaved && (
            <span style={{ color: "var(--md-primary)" }}>Saved ✓</span>
          )}
        </div>

        <h2>yt-dlp (YouTube downloads)</h2>
        <p style={{ color: "var(--md-on-surface-variant)" }}>
          yt-dlp is an external tool the app uses to download from YouTube and
          YouTube Music. It is not bundled. By using this feature you accept
          responsibility for ensuring you have the right to download the content
          and that your use complies with the relevant platform's terms of
          service and your local copyright law.
        </p>

        <details
          style={{
            margin: "8px 0 16px",
            padding: "12px 16px",
            borderRadius: 8,
            background: "var(--md-surface-variant)",
          }}
        >
          <summary style={{ cursor: "pointer", fontWeight: 500, fontSize: 14 }}>
            Install yt-dlp on Windows — click to expand
          </summary>
          <div style={{ marginTop: 12, fontSize: 13, lineHeight: 1.7 }}>
            <p style={{ margin: "8px 0 4px" }}>
              <strong>Option 1 — pip</strong> (if you have Python 3.7+):
            </p>
            <pre
              style={{
                ...codeStyle,
                padding: "8px 12px",
                margin: "4px 0 12px",
                overflow: "auto",
              }}
            >
              pip install --upgrade yt-dlp
            </pre>

            <p style={{ margin: "8px 0 4px" }}>
              <strong>Option 2 — winget</strong> (Windows 10/11, built-in):
            </p>
            <pre
              style={{
                ...codeStyle,
                padding: "8px 12px",
                margin: "4px 0 12px",
                overflow: "auto",
              }}
            >
              winget install yt-dlp
            </pre>

            <p style={{ margin: "8px 0 4px" }}>
              <strong>Option 3 — Scoop:</strong>
            </p>
            <pre
              style={{
                ...codeStyle,
                padding: "8px 12px",
                margin: "4px 0 12px",
                overflow: "auto",
              }}
            >
              scoop install yt-dlp
            </pre>

            <p style={{ margin: "8px 0 4px" }}>
              <strong>Option 4 — Chocolatey</strong> (elevated PowerShell):
            </p>
            <pre
              style={{
                ...codeStyle,
                padding: "8px 12px",
                margin: "4px 0 12px",
                overflow: "auto",
              }}
            >
              choco install yt-dlp
            </pre>

            <p style={{ margin: "8px 0 4px" }}>
              <strong>Option 5 — standalone .exe:</strong>
            </p>
            <ol style={{ margin: "4px 0 12px 20px" }}>
              <li>
                Download <code style={codeStyle}>yt-dlp.exe</code> from{" "}
                <a
                  href="https://github.com/yt-dlp/yt-dlp/releases/latest"
                  target="_blank"
                  rel="noreferrer"
                  style={{ color: "var(--md-primary)" }}
                >
                  github.com/yt-dlp/yt-dlp/releases
                </a>
              </li>
              <li>
                Place it somewhere permanent — e.g.{" "}
                <code style={codeStyle}>C:\Tools\yt-dlp.exe</code>
              </li>
              <li>
                Either add that folder to your{" "}
                <code style={codeStyle}>PATH</code> or use the <em>Browse…</em>{" "}
                button below
              </li>
            </ol>

            <p
              style={{
                margin: "12px 0 4px",
                color: "var(--md-on-surface-variant)",
              }}
            >
              <strong>Verify install</strong> — open a new terminal and run:
            </p>
            <pre
              style={{
                ...codeStyle,
                padding: "8px 12px",
                margin: "4px 0 8px",
                overflow: "auto",
              }}
            >
              yt-dlp --version
            </pre>
            <p
              style={{ margin: "4px 0", color: "var(--md-on-surface-variant)" }}
            >
              You should see a date-like version string, e.g.{" "}
              <code style={codeStyle}>2024.12.13</code>.
            </p>

            <p
              style={{
                margin: "12px 0 4px",
                color: "var(--md-on-surface-variant)",
              }}
            >
              <strong>Also install ffmpeg</strong> for format conversion (needed
              to produce playable M4A files):
            </p>
            <pre
              style={{
                ...codeStyle,
                padding: "8px 12px",
                margin: "4px 0 8px",
                overflow: "auto",
              }}
            >
              winget install ffmpeg
            </pre>

            <p
              style={{
                margin: "12px 0 4px",
                color: "var(--md-on-surface-variant)",
              }}
            >
              <strong>SmartScreen note:</strong> the standalone{" "}
              <code style={codeStyle}>yt-dlp.exe</code> is unsigned. On first
              run, Windows may warn about an "unknown publisher" — click{" "}
              <em>More info</em> → <em>Run anyway</em>.
            </p>
          </div>
        </details>

        <div
          style={{
            display: "flex",
            gap: 8,
            alignItems: "center",
            margin: "8px 0",
          }}
        >
          <input
            style={inputStyle}
            value={ytdlpPath}
            onChange={(e) => setYtdlpPath(e.target.value)}
            placeholder={
              ytdlpDetected ??
              "Path to yt-dlp binary (or leave blank to use PATH)"
            }
          />
          <button onClick={pickYtdlpPath}>Browse…</button>
          <button onClick={saveYtdlpPath}>Save</button>
          {ytdlpSaved && (
            <span style={{ color: "var(--md-primary)" }}>Saved ✓</span>
          )}
        </div>
        <p
          style={{
            fontSize: 13,
            color: "var(--md-on-surface-variant)",
            margin: "0 0 20px",
          }}
        >
          {ytdlpDetected ? (
            <>
              Detected: <code>{ytdlpDetected}</code>
            </>
          ) : (
            "yt-dlp not detected. YouTube downloads will fail until it is installed."
          )}
        </p>

        <h3>Download format &amp; tagging</h3>
        <div style={{ marginBottom: 16 }}>
          <label style={{ display: "block", fontSize: 13, marginBottom: 4 }}>
            File type
          </label>
          <select
            value={ytdlpOptions.format}
            onChange={(e) =>
              updateYtdlpOptions({ ...ytdlpOptions, format: e.target.value })
            }
            style={{
              padding: "8px 12px",
              borderRadius: 8,
              border: "1px solid var(--md-outline)",
              background: "var(--md-surface)",
              color: "var(--md-on-surface)",
              minWidth: 280,
              maxWidth: 400,
              width: "100%",
            }}
          >
            {FORMATS.map((f) => (
              <option key={f.value} value={f.value}>
                {f.label}
              </option>
            ))}
          </select>
          <small
            style={{
              display: "block",
              color: "var(--md-on-surface-variant)",
              marginTop: 6,
              lineHeight: 1.6,
            }}
          >
            Converting formats requires ffmpeg. "Original container" keeps the
            source (usually WebM or M4A) without re-encoding.
          </small>
        </div>

        <div
          style={{
            display: "flex",
            alignItems: "center",
            gap: 12,
            marginBottom: 8,
          }}
        >
          <Switch
            checked={ytdlpOptions.embedMetadata}
            onChange={(v) =>
              updateYtdlpOptions({ ...ytdlpOptions, embedMetadata: v })
            }
          />
          <div>
            <div style={{ fontSize: 14 }}>Embed metadata</div>
            <div
              style={{ fontSize: 12, color: "var(--md-on-surface-variant)" }}
            >
              Writes title, artist, album into the file's tags.
            </div>
          </div>
        </div>

        <div
          style={{
            display: "flex",
            alignItems: "center",
            gap: 12,
            marginBottom: 8,
          }}
        >
          <Switch
            checked={ytdlpOptions.embedThumbnail}
            onChange={(v) =>
              updateYtdlpOptions({ ...ytdlpOptions, embedThumbnail: v })
            }
            disabled={!canEmbedThumbnail}
          />
          <div>
            <div style={{ fontSize: 14 }}>Embed thumbnail</div>
            <div
              style={{ fontSize: 12, color: "var(--md-on-surface-variant)" }}
            >
              {canEmbedThumbnail
                ? "Downloads the video thumbnail and sets it as cover art."
                : "WAV and original container can't embed thumbnails. Pick M4A, MP3, Opus, or FLAC to enable."}
            </div>
          </div>
        </div>

        <div style={{ marginBottom: 20 }} />

        <h3>Cookies</h3>
        <div
          style={{
            display: "flex",
            gap: 8,
            alignItems: "center",
            margin: "8px 0",
          }}
        >
          <label style={{ fontSize: 13 }}>Cookies from browser:</label>
          <select
            value={cookiesFrom}
            onChange={(e) => setCookiesFrom(e.target.value)}
            style={{
              padding: "6px 10px",
              borderRadius: 8,
              border: "1px solid var(--md-outline)",
              background: "transparent",
              color: "inherit",
            }}
          >
            <option value="">None (public content only)</option>
            {browsers.map((b) => (
              <option key={b.key} value={b.key}>
                {b.name}
                {b.installed ? "" : " (not found)"}
              </option>
            ))}
          </select>
          <button onClick={saveCookies}>Save</button>
          {cookiesSaved && (
            <span style={{ color: "var(--md-primary)" }}>Saved ✓</span>
          )}
        </div>
        <p
          style={{
            fontSize: 12,
            color: "var(--md-on-surface-variant)",
            margin: "0 0 8px",
          }}
        >
          Cookies are only needed for age-restricted or private videos. If
          cookie extraction fails (Chrome running, or its encryption changed),
          the download retries automatically without cookies. If you need
          cookies and they keep failing: close the browser and retry, or switch
          to Firefox.
        </p>
        <p
          style={{
            fontSize: 12,
            color: "var(--md-on-surface-variant)",
            margin: "0 0 20px",
          }}
        >
          <strong>Derivative browsers:</strong> Firefox Developer Edition, Zen,
          and the Brave / Opera channels map to their base browser's default
          profile, which may not match the channel you selected. If cookies fail
          for a derivative, set a custom profile in Advanced arguments below
          (e.g.{" "}
          <code style={codeStyle}>
            --cookies-from-browser
            "brave:C:\Users\you\AppData\Local\BraveSoftware\Brave-Browser-Beta\User
            Data\Default"
          </code>
          ).
        </p>

        <details
          style={{
            margin: "8px 0 24px",
            padding: "12px 16px",
            borderRadius: 8,
            background: "var(--md-surface-variant)",
          }}
        >
          <summary style={{ cursor: "pointer", fontWeight: 500, fontSize: 14 }}>
            Advanced — extra yt-dlp arguments
          </summary>
          <div style={{ marginTop: 12 }}>
            <div style={{ display: "flex", gap: 8, alignItems: "center" }}>
              <input
                style={inputStyle}
                value={ytdlpExtra}
                onChange={(e) => setYtdlpExtra(e.target.value)}
                placeholder="e.g. --restrict-filenames"
              />
              <button onClick={saveYtdlpExtra}>Save</button>
              {ytdlpExtraSaved && (
                <span style={{ color: "var(--md-primary)" }}>Saved ✓</span>
              )}
            </div>
            <small
              style={{
                display: "block",
                color: "var(--md-on-surface-variant)",
                marginTop: 6,
                lineHeight: 1.6,
              }}
            >
              Appended after all other flags. Conflicts override the structured
              options above (e.g. a second{" "}
              <code style={codeStyle}>--audio-format</code> here wins). Useful
              for: custom browser profiles (
              <code style={codeStyle}>
                --cookies-from-browser "firefox:C:\...\xyz.default"
              </code>
              ),
              <code style={codeStyle}>--restrict-filenames</code>,
              <code style={codeStyle}>--playlist-items 1-10</code>,
              <code style={codeStyle}>--sponsorblock-remove sponsor</code>.
            </small>
          </div>
        </details>
      </>
    );
  }

  function renderLyricsTab() {
    return (
      <>
        <h2>lrc.red (word-synced lyrics)</h2>
        <p style={{ color: "var(--md-on-surface-variant)" }}>
          lrc.red provides word-synced lyrics — the best sync quality of any
          provider we support. Their API requires a{" "}
          <code style={codeStyle}>User-Agent</code> that names your app, with a
          link and an email address so they can reach you. Bulk requests without
          this may be IP-blocked. See{" "}
          <a
            href="https://lrc.red/api"
            target="_blank"
            rel="noreferrer"
            style={{ color: "var(--md-primary)" }}
          >
            lrc.red/api
          </a>
          .
        </p>
        <div
          style={{
            display: "flex",
            gap: 8,
            alignItems: "center",
            margin: "8px 0 24px",
          }}
        >
          <input
            style={inputStyle}
            value={lrcredUa}
            onChange={(e) => setLrcredUa(e.target.value)}
            placeholder="DesktopMusicPlayer/1.8.0 (+https://github.com/you/repo; you@example.com)"
          />
          <button onClick={saveLrcredUa}>Save</button>
          {lrcredUaSaved && (
            <span style={{ color: "var(--md-primary)" }}>Saved ✓</span>
          )}
        </div>

        <h2>Lyrics Providers</h2>
        <p style={{ color: "var(--md-on-surface-variant)" }}>
          Providers are tried in priority order. Only providers with verified,
          publicly documented APIs are enabled by default.
        </p>

        <ul style={{ listStyle: "none", padding: 0 }}>
          {providers.map((p: ProviderInfo, i) => (
            <li
              key={p.id}
              style={{
                display: "flex",
                alignItems: "center",
                gap: 8,
                padding: "6px 0",
                borderBottom: "1px solid var(--md-surface-variant)",
              }}
            >
              <span
                style={{
                  width: 24,
                  textAlign: "right",
                  color: "var(--md-on-surface-variant)",
                }}
              >
                {i + 1}.
              </span>
              <input
                type="checkbox"
                checked={p.enabled}
                onChange={(e) => toggleProvider(p.id, e.target.checked)}
              />
              <span style={{ flex: 1 }}>
                {p.name}
                <span
                  style={{
                    marginLeft: 8,
                    fontSize: "0.8em",
                    color: "var(--md-on-surface-variant)",
                  }}
                >
                  ({p.syncCapability}-synced)
                </span>
                {!p.implemented && (
                  <span
                    style={{
                      marginLeft: 8,
                      fontSize: "0.8em",
                      color: "var(--md-error)",
                    }}
                  >
                    not implemented
                  </span>
                )}
              </span>
              <button
                onClick={() => move(p.id, -1)}
                disabled={i === 0}
                aria-label="Move up"
              >
                ↑
              </button>
              <button
                onClick={() => move(p.id, 1)}
                disabled={i === providers.length - 1}
                aria-label="Move down"
              >
                ↓
              </button>
            </li>
          ))}
        </ul>

        <div style={{ marginTop: 16, display: "flex", gap: 8 }}>
          <button onClick={() => resetProviders()}>Reset to defaults</button>
          <button onClick={onClearLyricsCache}>Clear lyrics cache</button>
          {cacheCleared && (
            <span style={{ color: "var(--md-primary)" }}>Cache cleared.</span>
          )}
        </div>
      </>
    );
  }

  function renderDiscordTab() {
    return (
      <>
        <h2>Discord Rich Presence</h2>
        <p style={{ color: "var(--md-on-surface-variant)" }}>
          Show what you're listening to on your Discord profile. Requires the
          Discord desktop app to be running. You'll need a Discord application —
          create one at the{" "}
          <a
            href="https://discord.com/developers/applications"
            target="_blank"
            rel="noreferrer"
            style={{ color: "var(--md-primary)" }}
          >
            Discord Developer Portal
          </a>{" "}
          and copy its Application ID below.
        </p>

        <div
          style={{
            padding: "8px 12px",
            borderRadius: 8,
            background: discordStatus.connected
              ? "color-mix(in srgb, var(--md-primary) 15%, transparent)"
              : "var(--md-surface-variant)",
            marginBottom: 16,
            fontSize: 13,
          }}
        >
          {discordStatus.connected ? (
            <>
              ● Connected as <strong>{discordStatus.username}</strong>
            </>
          ) : discordStatus.error ? (
            <>○ Not connected — {discordStatus.error}</>
          ) : (
            <>○ Not connected</>
          )}
        </div>

        {discordCfg && (
          <>
            <label style={checkboxRowStyle}>
              <input
                type="checkbox"
                checked={discordCfg.enabled}
                onChange={(e) =>
                  saveDiscord({ ...discordCfg, enabled: e.target.checked })
                }
              />
              Enable Discord Rich Presence
            </label>

            <div style={{ marginBottom: 12 }}>
              <label
                style={{ display: "block", fontSize: 13, marginBottom: 4 }}
              >
                Application ID
              </label>
              <input
                value={localAppId}
                onChange={(e) => setLocalAppId(e.target.value)}
                onBlur={() => saveDiscord({ ...discordCfg, appId: localAppId })}
                placeholder="123456789012345678"
                style={{ ...inputStyle, maxWidth: 400 }}
              />
            </div>

            <div style={{ marginBottom: 12 }}>
              <label
                style={{ display: "block", fontSize: 13, marginBottom: 4 }}
              >
                Artwork asset key
              </label>
              <input
                value={localImageKey}
                onChange={(e) => setLocalImageKey(e.target.value)}
                onBlur={() =>
                  saveDiscord({ ...discordCfg, largeImageKey: localImageKey })
                }
                placeholder="music"
                style={{ ...inputStyle, maxWidth: 400 }}
              />
              <small
                style={{
                  display: "block",
                  color: "var(--md-on-surface-variant)",
                  marginTop: 4,
                }}
              >
                Upload an image in your Discord application's Rich Presence
                assets using this key.
              </small>
            </div>

            <h3 style={{ fontSize: 15, marginBottom: 8 }}>Show in presence</h3>
            <label style={checkboxRowStyle}>
              <input
                type="checkbox"
                checked={discordCfg.showTitle}
                onChange={(e) =>
                  saveDiscord({ ...discordCfg, showTitle: e.target.checked })
                }
              />
              Track title
            </label>
            <label style={checkboxRowStyle}>
              <input
                type="checkbox"
                checked={discordCfg.showArtist}
                onChange={(e) =>
                  saveDiscord({ ...discordCfg, showArtist: e.target.checked })
                }
              />
              Artist name
            </label>
            <label style={checkboxRowStyle}>
              <input
                type="checkbox"
                checked={discordCfg.showAlbum}
                onChange={(e) =>
                  saveDiscord({ ...discordCfg, showAlbum: e.target.checked })
                }
              />
              Album (as artwork tooltip)
            </label>
            <label style={checkboxRowStyle}>
              <input
                type="checkbox"
                checked={discordCfg.showElapsed}
                onChange={(e) =>
                  saveDiscord({ ...discordCfg, showElapsed: e.target.checked })
                }
              />
              Elapsed time
            </label>
            <label style={{ ...checkboxRowStyle, marginBottom: 24 }}>
              <input
                type="checkbox"
                checked={discordCfg.hideWhenPaused}
                onChange={(e) =>
                  saveDiscord({
                    ...discordCfg,
                    hideWhenPaused: e.target.checked,
                  })
                }
              />
              Hide presence while paused
            </label>
          </>
        )}
      </>
    );
  }

  function renderUpdatesTab() {
    return (
      <>
        <h2>Updates</h2>
        <p style={{ color: "var(--md-on-surface-variant)" }}>
          Checks GitHub Releases for a new version. Updates are signed and
          verified before installation.
        </p>
        <UpdateChecker />
      </>
    );
  }
}
