/**
 * 複製文字到剪貼簿，回傳是否成功。
 *
 * 用 http:// 開的頁面（非安全來源）沒有 `navigator.clipboard`，只能用暫時的文字框 + `execCommand`。
 * 文字框要放在 `container`（按鈕所在的元素）裡：對話框會把焦點鎖在自己裡面，
 * 放在 body 時選不到文字，什麼都沒複製到。
 */
export async function copyText(text: string, container: Element): Promise<boolean> {
  if (navigator.clipboard?.writeText) {
    try {
      await navigator.clipboard.writeText(text)
      return true
    } catch {
      // 權限被拒時改用文字框
    }
  }
  const field = document.createElement("textarea")
  field.value = text
  field.setAttribute("readonly", "")
  field.style.cssText = "position:fixed;top:0;left:0;opacity:0;pointer-events:none;"
  container.appendChild(field)
  try {
    field.focus()
    field.select()
    return document.execCommand("copy")
  } catch {
    return false
  } finally {
    field.remove()
  }
}
