import { describe, expect, it } from "vitest"
import { groupEpisodes } from "./episodes"

type L = Parameters<typeof groupEpisodes>[0][number]

const link = (
  link_id: number,
  episode_no: number,
  over: Partial<L> = {},
): L => ({
  link_id,
  episode_no,
  title: `t${link_id}`,
  filtered_flag: false,
  link_status: "active",
  manual_choice: false,
  conflict_flag: false,
  ...over,
})

describe("groupEpisodes", () => {
  it("lists each episode once, in order, with the version in use", () => {
    const eps = groupEpisodes([
      link(3, 2),
      link(1, 1, { link_status: "resolved" }),
      link(2, 1, { manual_choice: true }),
      link(4, 1, { filtered_flag: true }),
    ])
    expect(eps.map((e) => e.episode_no)).toEqual([1, 2])
    expect(eps[0].state).toEqual({ kind: "adopted", link: expect.objectContaining({ link_id: 2 }) })
    // 採用中的排最前面，接著不採用、被過濾
    expect(eps[0].versions.map((v) => v.link_id)).toEqual([2, 1, 4])
  })

  it("marks an episode whose versions wait for a choice", () => {
    const [ep] = groupEpisodes([
      link(1, 3, { conflict_flag: true }),
      link(2, 3, { conflict_flag: true }),
    ])
    expect(ep.state).toEqual({ kind: "conflict", count: 2 })
  })

  it("marks an episode with no version in use", () => {
    const [ep] = groupEpisodes([link(1, 5, { filtered_flag: true })])
    expect(ep.state).toEqual({ kind: "none" })
  })

  it("keeps only the given episodes", () => {
    const eps = groupEpisodes([link(1, 1), link(2, 2), link(3, 3)], [1, 3])
    expect(eps.map((e) => e.episode_no)).toEqual([1, 3])
  })
})
