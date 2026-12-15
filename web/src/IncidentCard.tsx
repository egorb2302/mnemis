import React, { useEffect, useRef, useState } from "react";
import {
  buildCardLayout,
  cardDimensions,
  formatDuration,
  type CardCommand,
  type CardFormat,
  type CardLayout,
  type CardPalette,
  type CardProjection,
} from "./incidentCardLayout";
import { formatNumber, translate, unit, type Lang } from "./i18n";

export type CardOptions = { range: "selection" | "full"; names: boolean };
type Encoded = {
  bytes: Uint8Array;
  bitmap: ImageBitmap;
  width: number;
  height: number;
};

function drawLayout(ctx: CanvasRenderingContext2D, layout: CardLayout) {
  ctx.fillStyle = layout.background;
  ctx.fillRect(0, 0, layout.width, layout.height);
  ctx.lineJoin = "round";
  ctx.lineCap = "round";
  for (const command of layout.commands) {
    if (command.kind === "rect") {
      ctx.beginPath();
      if (command.radius && "roundRect" in ctx) {
        ctx.roundRect(command.x, command.y, command.w, command.h, command.radius);
      } else {
        ctx.rect(command.x, command.y, command.w, command.h);
      }
      if (command.fill && command.fill !== "transparent") {
        ctx.fillStyle = command.fill;
        ctx.fill();
      }
      if (command.stroke) {
        ctx.strokeStyle = command.stroke;
        ctx.lineWidth = command.lineWidth ?? 1;
        ctx.stroke();
      }
    } else if (command.kind === "line") {
      ctx.beginPath();
      ctx.setLineDash(command.dash ?? []);
      ctx.strokeStyle = command.stroke;
      ctx.lineWidth = command.lineWidth;
      ctx.moveTo(command.x1, command.y1);
      ctx.lineTo(command.x2, command.y2);
      ctx.stroke();
      ctx.setLineDash([]);
    } else if (command.kind === "polyline") {
      ctx.beginPath();
      command.points.forEach(([x, y], i) =>
        i === 0 ? ctx.moveTo(x, y) : ctx.lineTo(x, y),
      );
      if (command.fill && command.fill !== "transparent") {
        ctx.closePath();
        ctx.fillStyle = command.fill;
        ctx.fill();
      }
      if (command.stroke !== "transparent") {
        ctx.strokeStyle = command.stroke;
        ctx.lineWidth = command.lineWidth;
        ctx.stroke();
      }
    } else if (command.kind === "text") {
      ctx.font = command.font;
      ctx.fillStyle = command.color;
      ctx.textAlign = command.align ?? "left";
      ctx.textBaseline = "alphabetic";
      if (command.maxWidth) ctx.fillText(command.text, command.x, command.y, command.maxWidth);
      else ctx.fillText(command.text, command.x, command.y);
    }
  }
}

export async function renderIncidentCard(
  projection: CardProjection,
  format: CardFormat,
  palette: CardPalette,
  lang: Lang,
): Promise<{ blob: Blob; width: number; height: number }> {
  if (document.fonts?.ready) await document.fonts.ready;
  if (document.fonts?.load) {
    await Promise.all([
      document.fonts.load('500 16px "Schibsted"'),
      document.fonts.load('700 16px "Schibsted"'),
      document.fonts.load('700 16px "Martian"'),
    ]).catch(() => undefined);
  }
  const { width, height } = cardDimensions(format);
  const canvas = document.createElement("canvas");
  canvas.width = width;
  canvas.height = height;
  const ctx = canvas.getContext("2d", { alpha: false });
  if (!ctx) throw new Error("Canvas is unavailable");
  const measure = (text: string, font: string) => {
    ctx.font = font;
    return ctx.measureText(text).width;
  };
  const layout = buildCardLayout(projection, format, palette, lang, measure);
  drawLayout(ctx, layout);
  const blob = await new Promise<Blob | null>((resolve) =>
    canvas.toBlob(resolve, "image/png"),
  );
  if (!blob) throw new Error("Could not encode the PNG preview");
  return { blob, width, height };
}

function resolvePalette(): CardPalette {
  return document.documentElement.dataset.theme === "dark" ? "dark" : "light";
}

export function IncidentCard({
  open,
  sourceKey,
  projection,
  busy,
  error,
  hasSelection,
  selectionDuration,
  fullDuration,
  lang,
  defaultPalette,
  request,
  onClose,
  savePng,
}: {
  open: boolean;
  sourceKey: string;
  projection?: CardProjection;
  busy: boolean;
  error: string;
  hasSelection: boolean;
  selectionDuration: string;
  fullDuration: string;
  lang: Lang;
  defaultPalette?: CardPalette;
  request: (options: CardOptions) => void;
  onClose: () => void;
  savePng: (
    bytes: Uint8Array,
  ) => Promise<{
    saved?: boolean;
    cancelled?: boolean;
    code?: string;
    error?: string;
  }>;
}) {
  const t = (text: string, vars?: Record<string, string | number>) =>
    translate(lang, text, vars);
  const dialog = useRef<HTMLDialogElement>(null);
  const preview = useRef<HTMLCanvasElement>(null);
  const [format, setFormat] = useState<CardFormat>("landscape");
  const [palette, setPalette] = useState<CardPalette>(
    defaultPalette ?? resolvePalette(),
  );
  const [names, setNames] = useState(false);
  const [range, setRange] = useState<"selection" | "full">(
    hasSelection ? "selection" : "full",
  );
  const [encoded, setEncoded] = useState<Encoded>();
  const [rendering, setRendering] = useState(false);
  const [renderError, setRenderError] = useState("");
  const [saving, setSaving] = useState(false);
  const [confirming, setConfirming] = useState(false);
  const [saved, setSaved] = useState(false);
  const [saveError, setSaveError] = useState("");
  const bitmapRef = useRef<ImageBitmap | undefined>(undefined);
  const renderToken = useRef(0);
  const savingRef = useRef(false);
  const lastRequestKey = useRef("");
  const requestRef = useRef(request);
  requestRef.current = request;

  useEffect(() => {
    if (!open) return;
    const panel = dialog.current;
    if (!panel) return;
    const origin = document.activeElement;
    if (!panel.open) panel.showModal();
    panel.querySelector<HTMLElement>("[data-card-close]")?.focus();
    return () => {
      if (panel.open) panel.close();
      if (origin instanceof HTMLElement && origin.isConnected) origin.focus();
    };
  }, [open]);

  useEffect(() => {
    if (!open) {
      renderToken.current++;
      return;
    }
    const initialRange: "selection" | "full" = hasSelection ? "selection" : "full";
    setFormat("landscape");
    setPalette(defaultPalette ?? resolvePalette());
    setNames(false);
    setRange(initialRange);
    setConfirming(false);
    setSaved(false);
    setSaveError("");
    setRenderError("");
    lastRequestKey.current = sourceKey + "|" + initialRange + "|false";
    renderToken.current++;
    requestRef.current({ range: initialRange, names: false });
    return () => {
      renderToken.current++;
    };
  }, [open, sourceKey]);

  useEffect(() => {
    if (!open) return;
    const key = sourceKey + "|" + range + "|" + names;
    if (key === lastRequestKey.current) return;
    lastRequestKey.current = key;
    setConfirming(false);
    setSaved(false);
    setSaveError("");
    requestRef.current({ range, names });
  }, [open, sourceKey, range, names]);

  useEffect(() => {
    if (!open) return;
    renderToken.current++;
    const token = renderToken.current;
    if (!projection) {
      setEncoded(undefined);
      setRendering(false);
      return;
    }
    setRendering(true);
    setRenderError("");
    setSaved(false);
    renderIncidentCard(projection, format, palette, lang)
      .then(async ({ blob, width, height }) => {
        if (token !== renderToken.current) return;
        if (blob.size > 8 * 1024 * 1024) {
          throw new Error("PNG file size is out of bounds");
        }
        const bitmap = await createImageBitmap(blob);
        if (token !== renderToken.current) {
          bitmap.close();
          return;
        }
        const bytes = new Uint8Array(await blob.arrayBuffer());
        if (token !== renderToken.current) {
          bitmap.close();
          return;
        }
        bitmapRef.current?.close();
        bitmapRef.current = bitmap;
        setEncoded({ bytes, bitmap, width, height });
        setRendering(false);
      })
      .catch((e) => {
        if (token !== renderToken.current) return;
        setRendering(false);
        setRenderError(e instanceof Error ? e.message : String(e));
      });
    return () => {
      if (token === renderToken.current) renderToken.current++;
    };
  }, [open, projection, format, palette, lang]);

  useEffect(() => {
    const canvas = preview.current;
    if (!canvas || !encoded) return;
    canvas.width = encoded.width;
    canvas.height = encoded.height;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;
    ctx.imageSmoothingEnabled = true;
    ctx.imageSmoothingQuality = "high";
    ctx.drawImage(encoded.bitmap, 0, 0);
  }, [encoded, open]);

  useEffect(
    () => () => {
      bitmapRef.current?.close();
      bitmapRef.current = undefined;
    },
    [],
  );

  const shownError = error
    ? error.includes("Refresh the snapshot")
      ? t("The snapshot changed. Reopen the card to refresh.")
      : error.includes("Save the selection first")
        ? t("Save the selection first to export an image card.")
        : error.includes("CARD_UNSUPPORTED")
          ? t("Choose a range with at least two samples.")
          : error.includes("CARD_EMPTY")
            ? t("No samples fall inside this range.")
            : translate(lang, error)
    : "";
  const durationMs = projection?.durationMs ?? 0;
  const accessibleSummary = projection
    ? [
        t("Incident card") + (projection.synthetic ? " · " + t("Synthetic example") : ""),
        projection.scope === "selection" ? t("Selected range") : t("Whole snapshot"),
        formatDuration(durationMs, lang),
        t(
          "Peak sampled CPU: {cpu}. Lowest available RAM: {ram}. Peak observed read + write I/O: {io}.",
          {
            cpu:
              projection.stats.cpuPeak == null
                ? "—"
                : formatNumber(lang, projection.stats.cpuPeak, 1) + "%",
            ram:
              projection.stats.ramMinMiB == null
                ? "—"
                : formatNumber(lang, projection.stats.ramMinMiB, 0) +
                  " " +
                  unit(lang, "MiB"),
            io:
              projection.stats.ioPeakMiBps == null
                ? "—"
                : formatNumber(lang, projection.stats.ioPeakMiBps, 1) +
                  " " +
                  unit(lang, "MiB") +
                  "/" +
                  unit(lang, "s"),
          },
        ),
        projection.processes
          .map(
            (p) =>
              (p.alias + (p.name ? " · " + p.name : "")) +
              (p.cpuContributionPp == null
                ? ""
                : " " +
                  formatNumber(lang, p.cpuContributionPp, 1) +
                  " " +
                  unit(lang, "pp")) +
              (p.partial ? " (" + t("partial") + ")" : ""),
          )
          .join("; "),
        projection.namesHidden
          ? t("Executable names are hidden")
          : t("Executable names are shown in this preview only"),
        projection.warnings.lowCoverage
          ? t("Coverage warning: some readings are incomplete.")
          : "",
      ]
        .filter(Boolean)
        .join(" · ")
    : "";

  const doSave = async () => {
    if (!encoded || savingRef.current) return;
    savingRef.current = true;
    setSaving(true);
    setConfirming(false);
    setSaveError("");
    try {
      const result = await savePng(encoded.bytes);
      if (result.cancelled) return;
      if (result.saved) {
        setSaved(true);
        return;
      }
      const code = result.code;
      if (code === "PNG_INVALID")
        setSaveError(t("The PNG could not be validated. Try again."));
      else if (code === "PNG_WRITE_FAILED")
        setSaveError(t("Could not write the PNG file. Choose a new file name or free space."));
      else if (code === "DIALOG_FAILED")
        setSaveError(t("Could not open the file dialog. Try again."));
      else if (result.error === "The window is closed. Reopen it from the tray.")
        setSaveError(t("The window is closed. Reopen it from the tray."));
      else setSaveError(translate(lang, result.error || t("Could not save the PNG.")));
    } catch (e) {
      setSaveError(
        translate(lang, e instanceof Error ? e.message : String(e)),
      );
    } finally {
      savingRef.current = false;
      setSaving(false);
    }
  };

  if (!open) return null;
  const disabled = busy || rendering || !projection || !encoded || saving;
  return (
    <dialog
      ref={dialog}
      className="cardSheet"
      aria-label={t("Incident card")}
      onCancel={(event) => {
        event.preventDefault();
        if (!saving && !savingRef.current) onClose();
      }}
    >
      <div className="cardSheetInner">
        <header className="cardSheetHead">
          <div>
            <h2>{t("Incident card")}</h2>
            <p>{t("Preview the exact PNG before saving it locally.")}</p>
          </div>
          <button
            data-card-close
            disabled={saving}
            onClick={() => !saving && onClose()}
          >
            {t("Close")}
          </button>
        </header>
        {hasSelection && (
          <div className="cardControls">
            <strong>{t("Range")}</strong>
            <div className="segmented" role="group" aria-label={t("Range")}>
              <button
                type="button"
                aria-pressed={range === "selection"}
                disabled={saving}
                onClick={() => setRange("selection")}
              >
                {t("Selection")} · {selectionDuration}
              </button>
              <button
                type="button"
                aria-pressed={range === "full"}
                disabled={saving}
                onClick={() => setRange("full")}
              >
                {t("Whole snapshot")} · {fullDuration}
              </button>
            </div>
          </div>
        )}
        <div className="cardControls">
          <strong>{t("Format")}</strong>
          <div className="segmented" role="group" aria-label={t("Format")}>
            <button
              type="button"
              aria-pressed={format === "landscape"}
              disabled={saving}
              onClick={() => setFormat("landscape")}
            >
              {t("Landscape")} 1200×630
            </button>
            <button
              type="button"
              aria-pressed={format === "square"}
              disabled={saving}
              onClick={() => setFormat("square")}
            >
              {t("Square")} 1080×1080
            </button>
          </div>
          <strong>{t("Palette")}</strong>
          <div className="segmented" role="group" aria-label={t("Palette")}>
            <button
              type="button"
              aria-pressed={palette === "light"}
              disabled={saving}
              onClick={() => setPalette("light")}
            >
              {t("Light")}
            </button>
            <button
              type="button"
              aria-pressed={palette === "dark"}
              disabled={saving}
              onClick={() => setPalette("dark")}
            >
              {t("Dark")}
            </button>
          </div>
        </div>
        <label className="cardPrivacy">
          <input
            type="checkbox"
            checked={names}
            disabled={saving}
            onChange={(e) => setNames(e.target.checked)}
          />
          <span>
            <strong>{t("Show executable names")}</strong>
            <small>
              {t("Names may reveal private activity and apply to this preview only. They are hidden again when the card closes.")}
            </small>
          </span>
        </label>
        {shownError && (
          <p role="alert" className="cardError">
            {shownError}
          </p>
        )}
        {renderError && (
          <p role="alert" className="cardError">
            {translate(lang, renderError)}
          </p>
        )}
        <div className="cardBody">
          <div className="cardPreview">
            <canvas
              ref={preview}
              role="img"
              aria-label={accessibleSummary || t("Incident card preview")}
            />
            {(busy || rendering) && (
              <p role="status">{t("Rendering preview…")}</p>
            )}
          </div>
          <aside className="cardFacts" aria-live="polite">
            <h3>{t("What the card shows")}</h3>
            <p>{accessibleSummary || t("Loading card…")}</p>
            <p className="cardTiming">
              {t("Timing and resource patterns can still disclose activity even without names.")}
            </p>
          </aside>
        </div>
        {confirming && (
          <div className="cardConfirm" role="alertdialog" aria-label={t("Save identified PNG")}>
            <p>
              {t("Executable names will be visible in the saved image. This may reveal private activity. Continue?")}
            </p>
            <button disabled={saving} onClick={() => void doSave()}>
              {t("Save identified PNG")}
            </button>
            <button disabled={saving} onClick={() => setConfirming(false)}>
              {t("Cancel")}
            </button>
          </div>
        )}
        {saveError && (
          <p role="alert" className="cardError">
            {saveError}
          </p>
        )}
        {saved && (
          <p role="status" className="cardSaved">
            {t("The PNG was saved on this computer.")}
          </p>
        )}
        <footer className="cardActions">
          <span>
            {projection && !projection.namesHidden
              ? t("Identified preview · names visible")
              : t("Anonymous preview · names hidden")}
          </span>
          <button disabled={saving} onClick={() => !saving && onClose()}>
            {t("Cancel")}
          </button>
          <button
            className="primary"
            disabled={disabled || confirming}
            onClick={() => {
              if (projection && !projection.namesHidden) setConfirming(true);
              else void doSave();
            }}
          >
            {saving ? t("Saving…") : t("Save PNG")}
          </button>
        </footer>
      </div>
    </dialog>
  );
}
