import { useEffect, useMemo, useRef } from "react";
import type { Lyrics } from "../../types/lyrics";

interface Props {
  lyrics: Lyrics;
  positionMs: number;
  fontSize?: number;
  compact?: boolean;
}

export default function LyricsView({
  lyrics,
  positionMs,
  fontSize = 20,
  compact = false,
}: Props) {
  const containerRef = useRef<HTMLDivElement>(null);
  const lineRefs = useRef<(HTMLDivElement | null)[]>([]);

  const currentLine = useMemo(() => {
    if (lyrics.syncType === "none") return -1;
    for (let i = lyrics.lines.length - 1; i >= 0; i--) {
      const line = lyrics.lines[i];
      if (line.startMs !== null && line.startMs <= positionMs) return i;
    }
    return -1;
  }, [lyrics, positionMs]);

  useEffect(() => {
    if (currentLine < 0) return;
    const el = lineRefs.current[currentLine];
    if (el) el.scrollIntoView({ behavior: "smooth", block: "center" });
  }, [currentLine]);

  return (
    <div ref={containerRef} className="lyrics-view" style={{ fontSize }}>
      {lyrics.lines.map((line, i) => {
        const isCurrent = i === currentLine;
        return (
          <div
            key={i}
            ref={(el) => {
              lineRefs.current[i] = el;
            }}
            className={`lyric-line${isCurrent ? " active" : ""}${compact ? " compact" : ""}`}
          >
            {line.words.length > 0 ? (
              <span>
                {line.words.map((w, wi) => {
                  const wordActive =
                    isCurrent &&
                    w.startMs <= positionMs &&
                    (w.endMs === null || positionMs < w.endMs);
                  return (
                    <span key={wi} className={wordActive ? "word-active" : ""}>
                      {w.text}
                    </span>
                  );
                })}
              </span>
            ) : (
              line.text || "♪"
            )}
            {line.translation && (
              <div className="lyric-translation">{line.translation}</div>
            )}
          </div>
        );
      })}
      <style>{`
        .lyrics-view {
          flex: 1;
          min-height: 0;
          line-height: 1.5;
          overflow-y: auto;
          padding: var(--md-space-4);
          scrollbar-width: thin;
          text-align: left;
        }
        .lyric-line {
          padding: var(--md-space-2) 0;
          color: var(--md-on-surface-variant);
          opacity: 0.7;
          text-align: left;
          transition: opacity var(--md-dur-medium) var(--md-ease-standard),
                      color var(--md-dur-medium) var(--md-ease-standard),
                      transform var(--md-dur-medium) var(--md-ease-standard);
          transform-origin: left;
        }
        .lyric-line.compact { padding: 4px 0; }
        .lyric-line.active {
          color: var(--md-primary);
          opacity: 1;
          font-weight: 600;
          transform: scale(1.02);
        }
        .word-active {
          color: var(--md-primary);
          text-decoration: underline;
          text-decoration-color: var(--md-primary);
        }
        .lyric-translation {
          font-size: 0.75em;
          opacity: 0.7;
          margin-top: 2px;
        }
      `}</style>
    </div>
  );
}
