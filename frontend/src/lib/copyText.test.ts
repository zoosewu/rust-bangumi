import { afterEach, describe, expect, it, vi } from "vitest"
import { copyText } from "./copyText"

describe("copyText", () => {
  afterEach(() => {
    vi.unstubAllGlobals()
    document.body.innerHTML = ""
  })

  it("uses the clipboard API when the page may", async () => {
    const writeText = vi.fn().mockResolvedValue(undefined)
    vi.stubGlobal("navigator", { clipboard: { writeText } })
    expect(await copyText("magnet:?xt=1", document.body)).toBe(true)
    expect(writeText).toHaveBeenCalledWith("magnet:?xt=1")
  })

  it("copies through a text field inside the given element when there is no clipboard API", async () => {
    // 用 http:// 開的頁面沒有 navigator.clipboard；對話框會把焦點鎖在裡面，所以文字框要放在按鈕旁邊
    vi.stubGlobal("navigator", {})
    const dialog = document.createElement("div")
    document.body.appendChild(dialog)
    let copiedFrom: Element | null = null
    let copiedText = ""
    document.execCommand = vi.fn(() => {
      const field = document.activeElement as HTMLTextAreaElement
      copiedFrom = field.parentElement
      copiedText = field.value
      return true
    })

    expect(await copyText("https://mikanani.me/RSS/Bangumi?bangumiId=3548", dialog)).toBe(true)
    expect(copiedFrom).toBe(dialog)
    expect(copiedText).toBe("https://mikanani.me/RSS/Bangumi?bangumiId=3548")
    expect(dialog.querySelector("textarea")).toBeNull()
  })

  it("reports a failure instead of pretending to succeed", async () => {
    vi.stubGlobal("navigator", {})
    document.execCommand = vi.fn(() => false)
    expect(await copyText("x", document.body)).toBe(false)
  })
})
