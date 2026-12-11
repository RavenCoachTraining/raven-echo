import React, { useRef, useState } from "react";
import "./MirrorCloud.css";

export interface EchoToken {
  phrase: string;
  count: number;
  category: string;
  warmth: number;
  pinned: boolean;
  last_seen_seq: number;
}

interface MirrorCloudProps {
  tokens: EchoToken[];
  hiddenTokens: EchoToken[];
  onPromoteCore: (phrase: string) => Promise<boolean>;
  onDemoteCore: (phrase: string) => Promise<void>;
  onHideToken: (phrase: string) => Promise<void>;
  onRestoreHidden: (phrase: string) => Promise<void>;
  onBlockForever: (phrase: string) => Promise<void>;
}

const HOLD_CLOUD_MS = 700;
const HOLD_CORE_DOWN_MS = 450;
const MAX_CORE = 8;

type HoldState = {
  phrase: string;
  dir: "up" | "down";
  durationMs: number;
} | null;

export const MirrorCloud: React.FC<MirrorCloudProps> = ({
  tokens,
  hiddenTokens,
  onPromoteCore,
  onDemoteCore,
  onHideToken,
  onRestoreHidden,
  onBlockForever,
}) => {
  const [hold, setHold] = useState<HoldState>(null);
  const [coreFullFlash, setCoreFullFlash] = useState(false);
  const [showHidden, setShowHidden] = useState(false);
  const timerRef = useRef<number | null>(null);

  const coreTokens = tokens.filter((t) => t.pinned);
  const cloudTokens = tokens.filter((t) => !t.pinned);

  const cancelHold = () => {
    if (timerRef.current !== null) {
      window.clearTimeout(timerRef.current);
      timerRef.current = null;
    }
    setHold(null);
  };

  const startHold = (
    e: React.PointerEvent<HTMLButtonElement>,
    token: EchoToken
  ) => {
    if (e.button !== 0) return;
    cancelHold();

    const rect = e.currentTarget.getBoundingClientRect();
    const clickedLeft = e.clientX - rect.left < rect.width / 2;

    if (token.pinned) {
      if (!clickedLeft) return; // Core pills only move down (left hold)
      setHold({ phrase: token.phrase, dir: "down", durationMs: HOLD_CORE_DOWN_MS });
      timerRef.current = window.setTimeout(async () => {
        setHold(null);
        await onDemoteCore(token.phrase);
      }, HOLD_CORE_DOWN_MS);
      return;
    }

    const dir = clickedLeft ? "down" : "up";
    setHold({ phrase: token.phrase, dir, durationMs: HOLD_CLOUD_MS });
    timerRef.current = window.setTimeout(async () => {
      setHold(null);
      if (dir === "down") {
        await onHideToken(token.phrase);
      } else {
        const ok = await onPromoteCore(token.phrase);
        if (!ok) {
          setCoreFullFlash(true);
          window.setTimeout(() => setCoreFullFlash(false), 2600);
        }
      }
    }, HOLD_CLOUD_MS);
  };

  const renderPill = (token: EchoToken) => {
    const isHolding = hold?.phrase === token.phrase;
    return (
      <button
        key={token.phrase}
        type="button"
        className={`sort-pill ${token.pinned ? "core" : ""} cat-${token.category} ${isHolding ? "is-holding" : ""}`}
        style={isHolding ? { ["--hold-ms" as string]: `${hold.durationMs}ms` } : undefined}
        onPointerDown={(e) => startHold(e, token)}
        onPointerUp={cancelHold}
        onPointerLeave={cancelHold}
        onPointerCancel={cancelHold}
        title={
          token.pinned
            ? "Hold left to move back down"
            : "Hold right to pin as Core · Hold left to hide"
        }
      >
        {isHolding && (
          <>
            <span
              className={`hold-fill dir-${hold.dir}`}
              style={{ ["--hold-ms" as string]: `${hold.durationMs}ms` }}
            />
            <span
              className={`hold-arrow ${hold.dir === "up" ? "on-left" : "on-right"}`}
            >
              {hold.dir === "up" ? "↑" : "↓"}
            </span>
          </>
        )}
        <span className="pill-label">
          {token.phrase}
          {token.count > 1 && <span className="pill-count">{token.count}</span>}
        </span>
      </button>
    );
  };

  return (
    <div className="mirror-viewport">
      {(coreTokens.length > 0 || coreFullFlash) && (
        <div className={`core-shelf ${coreFullFlash ? "full-pulse" : ""}`}>
          <div className="core-header">
            <span>Core Language</span>
            <span>
              {coreTokens.length}/{MAX_CORE}
            </span>
          </div>
          <div className="pill-grid">{coreTokens.map(renderPill)}</div>
          {coreFullFlash && (
            <div className="core-hint">
              Core is full — hold left on a Core word to move it back down
            </div>
          )}
        </div>
      )}

      <div className="cloud-area">
        <div className="pill-grid">{cloudTokens.map(renderPill)}</div>
      </div>

      {hiddenTokens.length > 0 && (
        <div className="hidden-bar">
          <button
            type="button"
            className="hidden-toggle"
            onClick={() => setShowHidden((s) => !s)}
          >
            {showHidden
              ? `Hide review (${hiddenTokens.length})`
              : `Hidden (${hiddenTokens.length})`}
          </button>

          {showHidden && (
            <div className="hidden-drawer">
              {hiddenTokens.map((tok) => (
                <div key={tok.phrase} className="hidden-row">
                  <span>{tok.phrase}</span>
                  <div className="hidden-actions">
                    <button
                      type="button"
                      className="hidden-btn"
                      onClick={() => onRestoreHidden(tok.phrase)}
                    >
                      Restore
                    </button>
                    <button
                      type="button"
                      className="hidden-btn danger"
                      onClick={() => onBlockForever(tok.phrase)}
                    >
                      Ignore Forever
                    </button>
                  </div>
                </div>
              ))}
            </div>
          )}
        </div>
      )}
    </div>
  );
};
