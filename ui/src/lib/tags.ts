/** Um item passa o filtro se tiver TODAS as etiquetas escolhidas (sem distinguir maiúsculas). */
export function hasAllTags(tags: string[] | undefined, selected: string[]): boolean {
  if (!selected.length) return true;
  const mine = new Set((tags ?? []).map((t) => t.toLowerCase()));
  return selected.every((t) => mine.has(t.toLowerCase()));
}
