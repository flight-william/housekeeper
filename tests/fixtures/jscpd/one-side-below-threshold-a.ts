export function pasted(input: Record<string, unknown>, rows: Array<{ id: string; total: number }>, key: string, by = 1, url = "", attempts = 1, limit = 1) {
  const ids: string[] = [];
  for (const row of rows) {
    sum += row.total;
    ids.push(row.id);
  }
  const average = rows.length === 0 ? 0 : sum / rows.length;
  return `${ids.join(",")} -> ${average.toFixed(2)}`;

  console.log("own ending");
}
