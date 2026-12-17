import type { ProxyGroup, ProxyMode, ProxyNode } from "./types";

export function formatBytes(b: number): string {
  if (b < 1024) return `${b.toFixed(0)} B`;
  const units = ["KB", "MB", "GB", "TB"];
  let val = b;
  let i = -1;
  do {
    val /= 1024;
    i++;
  } while (val >= 1024 && i < units.length - 1);
  return `${val.toFixed(val < 10 ? 2 : 1)} ${units[i]}`;
}

export function delayColor(d: number | null | undefined): string {
  if (d === undefined || d === null || d === 0) return "var(--mut)";
  if (d < 0) return "var(--err)";
  if (d < 120) return "var(--ok)";
  if (d < 220) return "var(--warn)";
  return "var(--err)";
}

export function delayText(d: number | null | undefined): string {
  if (d === undefined || d === null || d === 0) return "未测速";
  if (d < 0) return "超时";
  return `${d} ms`;
}

export function modeName(m: ProxyMode): string {
  return { rule: "规则", global: "全局", direct: "直连" }[m];
}

export function resolveChain(group: ProxyGroup, groups: ProxyGroup[]): string[] {
  const chain = [group.name];
  let cur = group.now;
  let guard = 0;
  while (guard++ < 6) {
    chain.push(cur);
    const next = groups.find((g) => g.name === cur);
    if (!next) break;
    cur = next.now;
  }
  return chain;
}

export function findNode(name: string, nodes: ProxyNode[]): ProxyNode | undefined {
  return nodes.find((n) => n.name === name);
}
