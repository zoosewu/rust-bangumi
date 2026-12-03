import type { AnimeLinkRich } from "@/schemas/anime"
import { linkUsage, type LinkUsage } from "./linkUsage"

type EpisodeFields = Pick<
  AnimeLinkRich,
  "link_id" | "episode_no" | "title" | "filtered_flag" | "link_status" | "manual_choice" | "conflict_flag"
>

/** 這一集目前的狀態：採用中的版本 / 多個版本等待選擇 / 沒有採用的版本 */
export type EpisodeState<T> =
  | { kind: "adopted"; link: T }
  | { kind: "conflict"; count: number }
  | { kind: "none" }

export interface Episode<T> {
  episode_no: number
  state: EpisodeState<T>
  /** 這一集所有版本：採用中、不採用、被過濾，各自依標題排序 */
  versions: T[]
}

const USAGE_ORDER: Record<LinkUsage, number> = { used: 0, unused: 1, filtered: 2 }

/** 把一季的所有版本依集數分組；`only` 有值時只留這些集數（訂閱頁用） */
export function groupEpisodes<T extends EpisodeFields>(
  links: readonly T[],
  only?: readonly number[],
): Episode<T>[] {
  const keep = only ? new Set(only) : null
  const byEpisode = new Map<number, T[]>()
  for (const link of links) {
    if (keep && !keep.has(link.episode_no)) continue
    byEpisode.set(link.episode_no, [...(byEpisode.get(link.episode_no) ?? []), link])
  }

  return [...byEpisode.entries()]
    .sort(([a], [b]) => a - b)
    .map(([episode_no, all]) => {
      const versions = [...all].sort(
        (a, b) =>
          USAGE_ORDER[linkUsage(a)] - USAGE_ORDER[linkUsage(b)] ||
          (a.title ?? "").localeCompare(b.title ?? ""),
      )
      const used = versions.filter((v) => linkUsage(v) === "used")
      const state: EpisodeState<T> =
        used.length === 1
          ? { kind: "adopted", link: used[0] }
          : used.length > 1
            ? { kind: "conflict", count: used.length }
            : { kind: "none" }
      return { episode_no, state, versions }
    })
}
