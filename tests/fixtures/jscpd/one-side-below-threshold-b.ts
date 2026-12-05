import { readFile, writeFile } from "node:fs/promises";
import { join, dirname } from "node:path";
import { createHash } from "node:crypto";

export function summarizeRows(rows: Array<{ id: string; total: number }>): string {
  let sum = 0;
  const ids: string[] = [];
  for (const row of rows) {
    sum += row.total;
    ids.push(row.id);
  }
  const average = rows.length === 0 ? 0 : sum / rows.length;
  return `${ids.join(",")} -> ${average.toFixed(2)}`; }

export function only_o_0(value_o: number): number {
  const scaled_o = value_o * 3 + 7;
  return scaled_o - 0;
}
