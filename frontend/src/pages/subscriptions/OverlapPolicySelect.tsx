import { useTranslation } from "react-i18next"
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select"
import { OVERLAP_POLICIES, type OverlapPolicy } from "@/schemas/subscription"

/** 訂閱的版本遇到其他訂閱已有的集數時怎麼處理 */
export function OverlapPolicySelect({
  value,
  onChange,
}: {
  value: OverlapPolicy
  onChange: (policy: OverlapPolicy) => void
}) {
  const { t } = useTranslation()
  return (
    <Select value={value} onValueChange={(v) => onChange(v as OverlapPolicy)}>
      <SelectTrigger className="h-8 text-sm">
        <SelectValue />
      </SelectTrigger>
      <SelectContent>
        {OVERLAP_POLICIES.map((p) => (
          <SelectItem key={p} value={p}>
            {t(`subscriptions.overlap.${p}`)}
          </SelectItem>
        ))}
      </SelectContent>
    </Select>
  )
}
