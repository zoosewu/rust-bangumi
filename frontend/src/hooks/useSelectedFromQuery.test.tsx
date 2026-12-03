import { describe, expect, it } from "vitest"
import { act, renderHook } from "@testing-library/react"
import { MemoryRouter, useLocation } from "react-router-dom"
import type { ReactNode } from "react"
import { useSelectedFromQuery } from "./useSelectedFromQuery"

type Sub = { subscription_id: number; name: string }
const subs: Sub[] = [
  { subscription_id: 33, name: "城下町" },
  { subscription_id: 40, name: "生肉" },
]

function setup(url: string, items: Sub[] | undefined) {
  const wrapper = ({ children }: { children: ReactNode }) => (
    <MemoryRouter initialEntries={[url]}>{children}</MemoryRouter>
  )
  return renderHook(
    ({ list }) => ({
      selection: useSelectedFromQuery(list, (s) => s.subscription_id),
      location: useLocation(),
    }),
    { wrapper, initialProps: { list: items } },
  )
}

describe("useSelectedFromQuery", () => {
  it("opens the item named in the address once the list has loaded", () => {
    const { result, rerender } = setup("/subscriptions?id=40", undefined)
    expect(result.current.selection[0]).toBeNull()
    rerender({ list: subs })
    expect(result.current.selection[0]?.name).toBe("生肉")
  })

  it("puts the opened item in the address and removes it when closed", () => {
    const { result } = setup("/subscriptions", subs)
    act(() => result.current.selection[1](subs[0]))
    expect(result.current.selection[0]?.subscription_id).toBe(33)
    expect(result.current.location.search).toBe("?id=33")
    act(() => result.current.selection[1](null))
    expect(result.current.selection[0]).toBeNull()
    expect(result.current.location.search).toBe("")
  })

  it("ignores an id that is not in the list", () => {
    const { result } = setup("/subscriptions?id=999", subs)
    expect(result.current.selection[0]).toBeNull()
  })
})
