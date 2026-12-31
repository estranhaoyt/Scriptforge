/** Timecode HH:MM:SS:FF (frames) ⇄ milissegundos. fps é inteiro (24, 25, 30…). */

export const MAX_TC_MS = 100 * 3_600_000;

export function fmtTc(ms: number, fps: number): string {
  const f = Math.max(1, Math.round(fps));
  const totalFrames = Math.round((ms / 1000) * f);
  const frames = totalFrames % f;
  const totalSec = Math.floor(totalFrames / f);
  const p = (n: number) => String(n).padStart(2, '0');
  return `${p(Math.floor(totalSec / 3600))}:${p(Math.floor(totalSec / 60) % 60)}:${p(totalSec % 60)}:${p(frames)}`;
}

/** Aceita HH:MM:SS:FF, MM:SS:FF, SS:FF, ou separadores . ; ou espaços. Devolve null se inválido. */
export function parseTc(text: string, fps: number): number | null {
  const f = Math.max(1, Math.round(fps));
  const parts = text.trim().split(/[:;.\s]+/);
  if (parts.length < 1 || parts.length > 4 || parts.some((p) => !/^\d{1,3}$/.test(p))) return null;
  const n = parts.map(Number);
  while (n.length < 4) n.unshift(0);
  const [h, m, s, fr] = n;
  if (m > 59 || s > 59 || fr >= f) return null;
  const ms = Math.round(((h * 3600 + m * 60 + s) * f + fr) * (1000 / f));
  return ms <= MAX_TC_MS ? ms : null;
}
