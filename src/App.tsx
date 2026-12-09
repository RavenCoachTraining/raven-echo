import { useCallback, useEffect, useState, type FormEvent, type MouseEvent } from "react";
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import {
  Ban,
  Check,
  ChevronDown,
  Copy,
  Eye,
  EyeOff,
  Mic,
  MicOff,
  Pin,
  Plus,
  RefreshCw,
  ShieldCheck,
  Trash2,
  X,
} from "lucide-react";
import "./App.css";

interface MicDeviceInfo {
  name: string;
  is_default: boolean;
}

interface EchoToken {
  phrase: string;
  count: number;
  category: "metaphor" | "observation" | "mirror" | "theme" | string;
  warmth: number;
  pinned: boolean;
  last_seen_seq: number;
}

interface FillerToken {
  phrase: string;
  count: number;
}

interface PrivacyDiagnostics {
  model_loaded: boolean;
  model_name: string;
  engine_status: string;
  disk_writes: number;
  outbound_sockets: number;
  loopback_blocked: boolean;
  blocklist_count: number;
}

interface SessionSnapshot {
  is_listening: boolean;
  is_transcribing: boolean;
  active_mic: string | null;
  vad_preset: string;
  broad_capture: boolean;
  rms_level: number;
  vad_open: boolean;
  ram_samples: number;
  ram_kb: number;
  tokens: EchoToken[];
  fillers: FillerToken[];
  total_fillers: number;
  session_blocked_count: number;
  global_blocked: string[];
  privacy: PrivacyDiagnostics;
}

const IS_MAC = typeof navigator !== "undefined" && /Mac|iPhone|iPad/i.test(navigator.platform || navigator.userAgent);

const VAD_PRESETS = [
  { id: "soft", label: "Soft" },
  { id: "normal", label: "Normal" },
  { id: "noisy", label: "Noisy" },
] as const;

function formatClock(totalSeconds: number): string {
  const mins = Math.floor(totalSeconds / 60);
  const secs = totalSeconds % 60;
  return `${String(mins).padStart(2, "0")}:${String(secs).padStart(2, "0")}`;
}

function formatMicError(err: unknown): string {
  const raw = String(err);
  const lower = raw.toLowerCase();
  if (
    lower.includes("permission") ||
    lower.includes("denied") ||
    lower.includes("not permitted") ||
    lower.includes("no hardware coach microphone") ||
    lower.includes("could not start microphone")
  ) {
    return IS_MAC
      ? "Microphone access needed: open System Settings → Privacy & Security → Microphone, enable RavenEcho, then relaunch."
      : "Microphone access needed: open Windows Settings → Privacy & security → Microphone, allow desktop apps, then relaunch.";
  }
  return raw;
}

export default function App() {
  const [mics, setMics] = useState<MicDeviceInfo[]>([]);
  const [selectedMic, setSelectedMic] = useState<string>("");
  const [snapshot, setSnapshot] = useState<SessionSnapshot | null>(null);
  const [viewMode, setViewMode] = useState<"mirror" | "fillers">("mirror");
  const [pinnedWindow, setPinnedWindow] = useState<boolean>(true);
  const [showPrivacy, setShowPrivacy] = useState<boolean>(false);
  const [calmMode, setCalmMode] = useState<boolean>(false);
  const [blockInput, setBlockInput] = useState<string>("");
  const [elapsedSec, setElapsedSec] = useState<number>(0);
  const [toastMsg, setToastMsg] = useState<string | null>(null);
  const [copied, setCopied] = useState<boolean>(false);
  const [hasCopiedCurrent, setHasCopiedCurrent] = useState<boolean>(false);
  const [confirmWipe, setConfirmWipe] = useState<boolean>(false);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);

  const showToast = useCallback((msg: string) => {
    setToastMsg(msg);
    window.setTimeout(() => {
      setToastMsg((curr) => (curr === msg ? null : curr));
    }, 2400);
  }, []);

  const refreshMics = useCallback(async () => {
    try {
      const list = await invoke<MicDeviceInfo[]>("list_microphones");
      setMics(list);
      setSelectedMic((current) => {
        if (current && list.some((m) => m.name === current)) return current;
        const def = list.find((m) => m.is_default) ?? list[0];
        return def ? def.name : "";
      });
    } catch (err) {
      setErrorMsg(formatMicError(err));
    }
  }, []);

  useEffect(() => {
    refreshMics();

    const timer = window.setInterval(() => {
      invoke<SessionSnapshot>("get_session_snapshot")
        .then(setSnapshot)
        .catch(() => {});
    }, 180);

    return () => window.clearInterval(timer);
  }, [refreshMics]);

  const isListening = snapshot?.is_listening ?? false;

  useEffect(() => {
    if (!isListening) return;
    const tick = window.setInterval(() => {
      setElapsedSec((prev) => prev + 1);
    }, 1000);
    return () => window.clearInterval(tick);
  }, [isListening]);

  useEffect(() => {
    if (!confirmWipe) return;
    const reset = window.setTimeout(() => setConfirmWipe(false), 3500);
    return () => window.clearTimeout(reset);
  }, [confirmWipe]);

  const handleMicChange = async (nextMic: string) => {
    setSelectedMic(nextMic);
    setErrorMsg(null);
    if (snapshot?.is_listening) {
      try {
        await invoke("start_listening", { micName: nextMic || null });
        showToast(`Switched mic to ${nextMic}`);
      } catch (err) {
        setErrorMsg(formatMicError(err));
      }
    }
  };

  const handleBroadCapture = async (enabled: boolean) => {
    try {
      await invoke("set_broad_capture", { enabled });
      const updated = await invoke<SessionSnapshot>("get_session_snapshot");
      setSnapshot(updated);
    } catch (err) {
      setErrorMsg(String(err));
    }
  };

  const handleVadPreset = async (preset: string) => {
    try {
      await invoke("set_vad_preset", { preset });
      const updated = await invoke<SessionSnapshot>("get_session_snapshot");
      setSnapshot(updated);
    } catch (err) {
      setErrorMsg(String(err));
    }
  };

  const togglePinWindow = async () => {
    const next = !pinnedWindow;
    await getCurrentWindow().setAlwaysOnTop(next);
    setPinnedWindow(next);
  };

  const toggleListening = useCallback(async () => {
    setErrorMsg(null);
    try {
      if (snapshot?.is_listening) {
        await invoke("stop_listening");
      } else {
        setHasCopiedCurrent(false);
        await invoke("start_listening", {
          micName: selectedMic || null,
        });
      }
      const updated = await invoke<SessionSnapshot>("get_session_snapshot");
      setSnapshot(updated);
    } catch (err) {
      setErrorMsg(formatMicError(err));
    }
  }, [snapshot?.is_listening, selectedMic]);

  const handleToggleTokenPin = async (phrase: string) => {
    setHasCopiedCurrent(false);
    await invoke("toggle_pin_token", { phrase }).catch(() => {});
    const updated = await invoke<SessionSnapshot>("get_session_snapshot").catch(() => null);
    if (updated) setSnapshot(updated);
  };

  const handleMuteForSession = async (e: MouseEvent, phrase: string) => {
    e.stopPropagation();
    await invoke("dismiss_token", { phrase }).catch(() => {});
    const updated = await invoke<SessionSnapshot>("get_session_snapshot").catch(() => null);
    if (updated) setSnapshot(updated);
    showToast(`Muted "${phrase}" for this session`);
  };

  const handleBlockAlways = async (e: MouseEvent, phrase: string) => {
    e.stopPropagation();
    await invoke("block_word_permanently", { phrase }).catch(() => {});
    const updated = await invoke<SessionSnapshot>("get_session_snapshot").catch(() => null);
    if (updated) setSnapshot(updated);
    showToast(`Added "${phrase}" to Always-Ignore list`);
  };

  const handleAddBlockInput = async (e: FormEvent) => {
    e.preventDefault();
    const trimmed = blockInput.trim();
    if (!trimmed) return;
    await invoke("block_word_permanently", { phrase: trimmed }).catch(() => {});
    setBlockInput("");
    const updated = await invoke<SessionSnapshot>("get_session_snapshot").catch(() => null);
    if (updated) setSnapshot(updated);
  };

  const handleUnblockAlways = async (phrase: string) => {
    await invoke("unblock_word_permanently", { phrase }).catch(() => {});
    const updated = await invoke<SessionSnapshot>("get_session_snapshot").catch(() => null);
    if (updated) setSnapshot(updated);
  };

  const handleCopy = useCallback(async () => {
    if (viewMode === "fillers") {
      const fillers = snapshot?.fillers ?? [];
      if (fillers.length === 0) return;
      const lines = [
        `RavenEcho Filler Check (${snapshot?.total_fillers ?? 0} total · ${formatClock(elapsedSec)})`,
        ...fillers.map((f) => `- ${f.phrase}: ${f.count}`),
      ];
      try {
        await navigator.clipboard.writeText(lines.join("\n"));
        setCopied(true);
        setHasCopiedCurrent(true);
        setConfirmWipe(false);
        showToast("Filler summary copied");
        window.setTimeout(() => setCopied(false), 1800);
      } catch (err) {
        setErrorMsg(`Clipboard notice: ${String(err)}`);
      }
      return;
    }

    const tokens = snapshot?.tokens ?? [];
    if (tokens.length === 0) return;

    const pinnedList = tokens.filter((t) => t.pinned).map((t) => t.phrase);
    const metaphors = tokens
      .filter((t) => !t.pinned && t.category === "metaphor")
      .slice(0, 10)
      .map((t) => (t.count > 1 ? `${t.phrase} (${t.count}x)` : t.phrase));
    const observations = tokens
      .filter((t) => !t.pinned && t.category === "observation")
      .slice(0, 10)
      .map((t) => (t.count > 1 ? `${t.phrase} (${t.count}x)` : t.phrase));
    const mirrors = tokens
      .filter((t) => !t.pinned && t.category === "mirror")
      .slice(0, 8)
      .map((t) => t.phrase);
    const themes = tokens
      .filter((t) => !t.pinned && t.category === "theme")
      .slice(0, 10)
      .map((t) => (t.count > 1 ? `${t.phrase} (${t.count}x)` : t.phrase));

    const lines: string[] = ["RavenEcho Session Themes"];
    if (pinnedList.length) lines.push(`- Pinned: ${pinnedList.join(", ")}`);
    if (metaphors.length) lines.push(`- Metaphors: ${metaphors.join(", ")}`);
    if (observations.length) lines.push(`- Observations: ${observations.join(", ")}`);
    if (mirrors.length) lines.push(`- Reflections: ${mirrors.join(", ")}`);
    if (themes.length) lines.push(`- Recurring Themes: ${themes.join(", ")}`);

    try {
      await navigator.clipboard.writeText(lines.join("\n"));
      setCopied(true);
      setHasCopiedCurrent(true);
      setConfirmWipe(false);
      showToast("Themes copied — safe to wipe anytime");
      window.setTimeout(() => setCopied(false), 1800);
    } catch (err) {
      setErrorMsg(`Clipboard notice: ${String(err)}`);
    }
  }, [viewMode, snapshot?.tokens, snapshot?.fillers, snapshot?.total_fillers, elapsedSec, showToast]);

  const handleWipe = async () => {
    setErrorMsg(null);
    const hasContent =
      (snapshot?.tokens.length ?? 0) > 0 || (snapshot?.total_fillers ?? 0) > 0;

    if (hasContent && !hasCopiedCurrent && !confirmWipe) {
      setConfirmWipe(true);
      showToast("Click Confirm to wipe uncopied session data");
      return;
    }

    try {
      await invoke("wipe_session_ram");
      setConfirmWipe(false);
      setHasCopiedCurrent(false);
      setElapsedSec(0);
      const updated = await invoke<SessionSnapshot>("get_session_snapshot");
      setSnapshot(updated);
      showToast("Session cleared — nothing left behind");
    } catch (err) {
      setErrorMsg(String(err));
    }
  };

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      const tag = (e.target as HTMLElement | null)?.tagName;
      const inControl = tag === "SELECT" || tag === "INPUT" || tag === "TEXTAREA";

      const mod = e.metaKey || e.ctrlKey;
      if (mod && e.shiftKey && e.key.toLowerCase() === "k") {
        e.preventDefault();
        setCalmMode((v) => !v);
        return;
      }

      if (mod && !e.shiftKey && e.key.toLowerCase() === "p") {
        e.preventDefault();
        toggleListening();
        return;
      }

      if (
        mod &&
        !e.shiftKey &&
        e.key.toLowerCase() === "c" &&
        !window.getSelection()?.toString() &&
        !inControl
      ) {
        e.preventDefault();
        handleCopy();
        return;
      }

      if (
        !e.metaKey &&
        !e.ctrlKey &&
        !e.altKey &&
        e.code === "Space" &&
        !inControl &&
        tag !== "BUTTON"
      ) {
        e.preventDefault();
        toggleListening();
      }
    };

    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [toggleListening, handleCopy]);

  const vadOpen = snapshot?.vad_open ?? false;
  const tokens = snapshot?.tokens ?? [];
  const fillers = snapshot?.fillers ?? [];
  const totalFillers = snapshot?.total_fillers ?? 0;
  const maxFillerCount = fillers[0]?.count ?? 1;
  const meterPct = Math.min(100, Math.round((snapshot?.rms_level ?? 0) * 900));
  const canCopy = viewMode === "mirror" ? tokens.length > 0 : fillers.length > 0;

  return (
    <main className="echo-shell">
      <header className={`titlebar ${IS_MAC ? "" : "win"}`} data-tauri-drag-region>
        <div className="brand-cluster">
          <span
            className={`status-dot ${
              vadOpen ? "speaking" : isListening ? "listening" : ""
            }`}
            style={{
              transform: vadOpen ? "scale(1.28)" : "scale(1)",
            }}
          />
          <span className="brand-title">RavenEcho</span>
        </div>

        <div className="header-actions">
          <button
            className={`icon-btn ${calmMode ? "active" : ""}`}
            onClick={() => setCalmMode((v) => !v)}
            title={calmMode ? "Exit Calm Mode (⌘⇧K)" : "Calm Mode (⌘⇧K)"}
          >
            {calmMode ? <Eye size={15} /> : <EyeOff size={15} />}
          </button>
          <button
            className={`icon-btn ${showPrivacy ? "active" : ""}`}
            onClick={() => setShowPrivacy((v) => !v)}
            title="Privacy, Mic Sensitivity & Ignored Words"
          >
            <ShieldCheck size={15} />
          </button>
          <button
            className={`icon-btn ${pinnedWindow ? "active" : ""}`}
            onClick={togglePinWindow}
            title={pinnedWindow ? "Pinned above calls" : "Pin above calls"}
          >
            <Pin size={15} />
          </button>
        </div>
      </header>

      {!calmMode && (
        <div className="top-controls">
          <div className="mode-tabs">
            <button
              className={`mode-tab ${viewMode === "mirror" ? "active" : ""}`}
              onClick={() => setViewMode("mirror")}
            >
              <span>Mirror</span>
              {tokens.length > 0 && <span className="tab-badge">{tokens.length}</span>}
            </button>
            <button
              className={`mode-tab ${viewMode === "fillers" ? "active" : ""}`}
              onClick={() => setViewMode("fillers")}
              title="View your coaching filler words during or after the session"
            >
              <span>Fillers</span>
              {totalFillers > 0 && <span className="tab-badge">{totalFillers}</span>}
            </button>
          </div>

          <div className="mic-bar">
            <div className="mic-select-wrap">
              <select
                className="mic-select"
                value={selectedMic}
                onChange={(e) => handleMicChange(e.target.value)}
                title="Select coach microphone (switches live)"
              >
                {mics.length === 0 && <option value="">No Hardware Mic Found</option>}
                {mics.map((m) => (
                  <option key={m.name} value={m.name}>
                    {m.name} {m.is_default ? "(Default)" : ""}
                  </option>
                ))}
              </select>
              <ChevronDown size={13} className="mic-chevron" />
            </div>
            <button
              className="icon-btn"
              onClick={refreshMics}
              title="Refresh connected microphones"
            >
              <RefreshCw size={13} />
            </button>
          </div>
        </div>
      )}

      {showPrivacy && snapshot && (
        <section className="privacy-drawer">
          <div className="privacy-row">
            <span>Microphone</span>
            <span className="privacy-val ok">Your Mic Only</span>
          </div>
          <div className="privacy-row">
            <span>Recording & Storage</span>
            <span className="privacy-val ok">
              Nothing Saved (Temporary)
            </span>
          </div>
          <div className="privacy-row">
            <span>Internet Connection</span>
            <span className="privacy-val ok">
              None (100% Offline)
            </span>
          </div>
          <div className="privacy-row">
            <span>Voice Engine</span>
            <span
              className={`privacy-val ${
                snapshot.privacy.model_loaded ? "ok" : "warn"
              }`}
            >
              {snapshot.privacy.engine_status}
            </span>
          </div>
          <div className="privacy-row">
            <span>Mic Sensitivity</span>
            <div className="gate-pills">
              {VAD_PRESETS.map((p) => (
                <button
                  key={p.id}
                  className={`gate-pill ${
                    snapshot.vad_preset === p.id ? "active" : ""
                  }`}
                  onClick={() => handleVadPreset(p.id)}
                >
                  {p.label}
                </button>
              ))}
            </div>
          </div>

          <div className="privacy-row">
            <span>Word Capture</span>
            <div className="gate-pills">
              <button
                className={`gate-pill ${snapshot.broad_capture ? "active" : ""}`}
                onClick={() => handleBroadCapture(true)}
                title="Surface vivid and notable words right away"
              >
                Broad
              </button>
              <button
                className={`gate-pill ${!snapshot.broad_capture ? "active" : ""}`}
                onClick={() => handleBroadCapture(false)}
                title="Only surface unlisted words once repeated"
              >
                Focused
              </button>
            </div>
          </div>

          <div className="blocklist-section">
            <div className="privacy-row">
              <span>Always-Ignore Words</span>
              <span className="privacy-val">
                {snapshot.global_blocked.length} saved locally
              </span>
            </div>
            <form className="blocklist-form" onSubmit={handleAddBlockInput}>
              <input
                className="blocklist-input"
                type="text"
                value={blockInput}
                onChange={(e) => setBlockInput(e.target.value)}
                placeholder="Add word/phrase to always ignore..."
              />
              <button className="blocklist-add-btn" type="submit" title="Add to blocklist">
                <Plus size={12} />
              </button>
            </form>
            {snapshot.global_blocked.length > 0 && (
              <div className="blocklist-tags">
                {snapshot.global_blocked.map((word) => (
                  <span key={word} className="blocklist-tag">
                    <span>{word}</span>
                    <button
                      type="button"
                      onClick={() => handleUnblockAlways(word)}
                      title={`Unblock "${word}"`}
                    >
                      <X size={10} />
                    </button>
                  </span>
                ))}
              </div>
            )}
          </div>
        </section>
      )}

      <section className={`cloud-stage ${calmMode ? "calm" : ""}`}>
        {viewMode === "mirror" ? (
          <div className="cloud-canvas">
            {tokens.length === 0 ? (
              <div className="empty-state">
                <div className="stage-heading">
                  {isListening
                    ? snapshot?.is_transcribing
                      ? "Listening for Metaphors & Themes..."
                      : vadOpen
                      ? "Hearing Coach Voice..."
                      : "Quietly Listening Beside Your Call"
                    : "Ambient Metaphor Mirror Ready"}
                </div>
                <p className="stage-sub">
                  {isListening
                    ? "Speak naturally — metaphors, observations, and reflections will drift here. Hover any word to mute for this session or always ignore."
                    : "Listens only to your microphone — nothing is recorded or saved. Fillers are counted quietly in the background until you switch tabs."}
                </p>
              </div>
            ) : (
              tokens.map((tok, idx) => {
                const fontSize = Math.min(
                  25,
                  Math.round(13 + tok.warmth * 7 + Math.min(tok.count - 1, 4) * 1.4)
                );
                const opacity = tok.pinned ? 1 : Math.max(0.55, tok.warmth);
                const delay = `${(idx % 7) * -0.85}s`;
                return (
                  <span
                    key={tok.phrase}
                    className={`cloud-word ${tok.category} ${
                      tok.pinned ? "pinned" : ""
                    }`}
                    style={{
                      fontSize: `${fontSize}px`,
                      opacity,
                      animationDelay: `0s, ${delay}`,
                    }}
                    onClick={() => handleToggleTokenPin(tok.phrase)}
                    title="Click to pin for post-session notes"
                  >
                    <span>{tok.phrase}</span>
                    {tok.count > 1 && <span className="word-count">{tok.count}</span>}
                    <span className="word-actions">
                      <span
                        className="word-action-icon"
                        onClick={(e) => handleMuteForSession(e, tok.phrase)}
                        title="Mute for this session"
                      >
                        <X size={11} />
                      </span>
                      <span
                        className="word-action-icon"
                        onClick={(e) => handleBlockAlways(e, tok.phrase)}
                        title="Always ignore (save to Coach Blocklist)"
                      >
                        <Ban size={10} />
                      </span>
                    </span>
                  </span>
                );
              })
            )}
          </div>
        ) : (
          <div className="filler-canvas">
            {fillers.length === 0 ? (
              <div className="empty-state">
                <div className="stage-heading">Filler Self-Check Ready</div>
                <p className="stage-sub">
                  Quietly counts your verbal fillers during the call without saving a thing. Check in anytime during or after your session before clearing.
                </p>
              </div>
            ) : (
              <>
                <div className="filler-summary-head">
                  <span>Your Verbal Fillers (Temporary)</span>
                  <span className="filler-total">{totalFillers} total</span>
                </div>
                {fillers.map((f) => {
                  const pct = Math.max(8, Math.round((f.count / maxFillerCount) * 100));
                  return (
                    <div key={f.phrase} className="filler-row">
                      <div className="filler-row-top">
                        <span>{f.phrase}</span>
                        <span className="filler-count">{f.count}</span>
                      </div>
                      <div className="filler-bar-track">
                        <div className="filler-bar-fill" style={{ width: `${pct}%` }} />
                      </div>
                    </div>
                  );
                })}
              </>
            )}
          </div>
        )}

        {!calmMode && (
          <div className="stage-telemetry">
            <div className="vad-meter-track">
              <div className="vad-meter-fill" style={{ width: `${meterPct}%` }} />
            </div>
            <span className="telemetry-label">
              {snapshot?.is_transcribing
                ? "Catching themes..."
                : snapshot?.privacy.engine_status ?? "Initializing..."}
            </span>
            <span className="session-clock">{formatClock(elapsedSec)}</span>
            
          </div>
        )}
      </section>

      {!calmMode && viewMode === "mirror" && (
        <div className="legend-dots">
          <span className="legend-item">
            <span className="dot amber" /> Metaphor
          </span>
          <span className="legend-item">
            <span className="dot rose" /> Observation
          </span>
          <span className="legend-item">
            <span className="dot sage" /> Reflection
          </span>
          <span className="legend-item">
            <span className="dot cream" /> Theme
          </span>
        </div>
      )}

      {toastMsg && <div className="toast-banner">{toastMsg}</div>}
      {errorMsg && <div className="error-banner">{errorMsg}</div>}

      <footer className="footer-controls">
        <button
          className={`btn btn-primary ${isListening ? "active" : ""}`}
          onClick={toggleListening}
          title="Start or Pause Mirror (⌘P or Space)"
        >
          {isListening ? <MicOff size={14} /> : <Mic size={14} />}
          {isListening ? "Pause" : "Start Mirror"}
        </button>

        <button
          className="btn btn-secondary"
          onClick={handleCopy}
          disabled={!canCopy}
          title="Copy current view to clipboard (⌘C)"
        >
          {copied ? <Check size={14} /> : <Copy size={14} />}
          Copy
        </button>

        <button
          className={`btn btn-wipe ${confirmWipe ? "confirming" : ""}`}
          onClick={handleWipe}
          title="Clear this session completely"
        >
          <Trash2 size={14} />
          {confirmWipe ? "Confirm?" : "Wipe"}
        </button>
      </footer>
    </main>
  );
}
