import { useCallback, useMemo } from "react"
import { useSearchParams } from "react-router-dom"

/**
 * 列表頁打開的那一筆記在網址的 `?id=`：其他頁面可以直接連到某一筆（`/subscriptions?id=33`），
 * 關閉時從網址移除。列表還沒載入或找不到這個 id 時視為沒有選取。
 */
export function useSelectedFromQuery<T>(
  items: readonly T[] | undefined,
  idOf: (item: T) => number,
): [T | null, (item: T | null) => void] {
  const [params, setParams] = useSearchParams()
  const id = params.get("id")

  const selected = useMemo(
    () => (id == null ? null : (items?.find((item) => String(idOf(item)) === id) ?? null)),
    // idOf 通常是行內函式，只取決於 id 與列表
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [id, items],
  )

  const select = useCallback(
    (item: T | null) => {
      setParams(
        (prev) => {
          const next = new URLSearchParams(prev)
          if (item == null) next.delete("id")
          else next.set("id", String(idOf(item)))
          return next
        },
        { replace: item == null },
      )
    },
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [setParams],
  )

  return [selected, select]
}
