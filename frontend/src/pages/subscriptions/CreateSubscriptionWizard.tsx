import { useState, useRef, useEffect, useCallback } from "react"
import { useTranslation } from "react-i18next"
import { Effect } from "effect"
import { CoreApi } from "@/services/CoreApi"
import { AppRuntime } from "@/runtime/AppRuntime"
import { useEffectMutation } from "@/hooks/useEffectMutation"
import { useEffectQuery } from "@/hooks/useEffectQuery"
import { WizardPendingList } from "@/components/shared/WizardPendingList"
import { FullScreenDialog } from "@/components/shared/FullScreenDialog"
import { Button } from "@/components/ui/button"
import { Input } from "@/components/ui/input"
import { Label } from "@/components/ui/label"
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select"
import { CheckCircle2, Loader2 } from "lucide-react"
import type { RawAnimeItem } from "@/schemas/download"
import type { PendingAiResult } from "@/schemas/ai"
import type { OverlapPolicy } from "@/schemas/subscription"
import { OverlapPolicySelect } from "./OverlapPolicySelect"

interface CreateSubscriptionWizardProps {
  open: boolean
  onOpenChange: (open: boolean) => void
  onCreated?: () => void
  initialUrl?: string
  initialName?: string
  initialInterval?: string
}

type WizardStep = 1 | 2 | 3

export function CreateSubscriptionWizard({
  open,
  onOpenChange,
  onCreated,
  initialUrl = "",
  initialName = "",
  initialInterval = "",
}: CreateSubscriptionWizardProps) {
  const { t } = useTranslation()
  const [step, setStep] = useState<WizardStep>(1)
  const [url, setUrl] = useState(initialUrl)
  const [name, setName] = useState(initialName)
  const [interval, setIntervalVal] = useState(initialInterval || "60")
  const [fetcherId, setFetcherId] = useState<number | undefined>(undefined)
  const [overlapPolicy, setOverlapPolicy] = useState<OverlapPolicy>("first_started")
  const [subscriptionId, setSubscriptionId] = useState<number | undefined>(undefined)

  // Step 2 state
  const [rawItems, setRawItems] = useState<RawAnimeItem[]>([])
  const [parserPendings, setParserPendings] = useState<PendingAiResult[]>([])
  const [step2Polling, setStep2Polling] = useState(false)
  const step2PollRef = useRef<ReturnType<typeof setTimeout> | null>(null)

  // Step 3 state
  const [filterPendings, setFilterPendings] = useState<PendingAiResult[]>([])
  const [step3Polling, setStep3Polling] = useState(false)
  const step3PollRef = useRef<ReturnType<typeof setTimeout> | null>(null)
  const [detecting, setDetecting] = useState(false)
  const [confirmingAll, setConfirmingAll] = useState(false)

  const { data: fetcherModules } = useEffectQuery(
    () => Effect.flatMap(CoreApi, (api) => api.getFetcherModules),
    [],
  )

  const stopStep2Polling = useCallback(() => {
    if (step2PollRef.current) {
      clearTimeout(step2PollRef.current)
      step2PollRef.current = null
    }
  }, [])

  const stopStep3Polling = useCallback(() => {
    if (step3PollRef.current) {
      clearTimeout(step3PollRef.current)
      step3PollRef.current = null
    }
  }, [])

  const pollStep2 = useCallback(
    async (subId: number) => {
      try {
        const [items, pendings] = await Promise.all([
          AppRuntime.runPromise(
            Effect.flatMap(CoreApi, (api) =>
              api.getRawItems({ subscription_id: subId, limit: 200 }),
            ),
          ),
          AppRuntime.runPromise(
            Effect.flatMap(CoreApi, (api) =>
              api.getPendingAiResults({ subscription_id: subId, result_type: "parser" }),
            ),
          ),
        ])

        setRawItems(items as RawAnimeItem[])
        setParserPendings(pendings as PendingAiResult[])

        const rawList = items as RawAnimeItem[]
        const allRawSettled = rawList.length > 0 && rawList.every((item) => item.status !== "pending")
        const hasGeneratingPendings = (pendings as PendingAiResult[]).some(
          (p) => p.status === "generating",
        )
        if (!allRawSettled || hasGeneratingPendings) {
          step2PollRef.current = setTimeout(() => pollStep2(subId), 1000)
        } else {
          setStep2Polling(false)
        }
      } catch {
        setStep2Polling(false)
      }
    },
    [],
  )

  const pollStep3 = useCallback(
    async (subId: number) => {
      try {
        const pendings = await AppRuntime.runPromise(
          Effect.flatMap(CoreApi, (api) =>
            api.getPendingAiResults({ subscription_id: subId, result_type: "filter" }),
          ),
        )

        setFilterPendings(pendings as PendingAiResult[])

        const hasGenerating = (pendings as PendingAiResult[]).some(
          (p) => p.status === "generating",
        )
        if (hasGenerating) {
          step3PollRef.current = setTimeout(() => pollStep3(subId), 1000)
        } else {
          setStep3Polling(false)
        }
      } catch {
        setStep3Polling(false)
      }
    },
    [],
  )

  // Re-initialize form from props whenever wizard opens
  useEffect(() => {
    if (open) {
      setStep(1)
      setUrl(initialUrl)
      setName(initialName)
      setIntervalVal(initialInterval || "60")
      setFetcherId(undefined)
      setOverlapPolicy("first_started")
      setSubscriptionId(undefined)
      setRawItems([])
      setParserPendings([])
      setFilterPendings([])
      setStep2Polling(false)
      setStep3Polling(false)
    }
  }, [open, initialUrl, initialName, initialInterval])

  // Start step 2 polling when entering step 2
  useEffect(() => {
    if (step === 2 && subscriptionId !== undefined) {
      setStep2Polling(true)
      pollStep2(subscriptionId)
      return () => stopStep2Polling()
    }
  }, [step, subscriptionId, pollStep2, stopStep2Polling])

  // Start step 3 polling when entering step 3
  useEffect(() => {
    if (step === 3 && subscriptionId !== undefined) {
      setStep3Polling(true)
      pollStep3(subscriptionId)
      return () => stopStep3Polling()
    }
  }, [step, subscriptionId, pollStep3, stopStep3Polling])

  const reset = () => {
    stopStep2Polling()
    stopStep3Polling()
    setStep(1)
    setUrl("")
    setName("")
    setIntervalVal("60")
    setFetcherId(undefined)
    setOverlapPolicy("first_started")
    setSubscriptionId(undefined)
    setRawItems([])
    setParserPendings([])
    setFilterPendings([])
    setStep2Polling(false)
    setStep3Polling(false)
  }

  // Step 2 返回 Step 1：刪除訂閱，保留表單內容
  const goBackToStep1 = async () => {
    stopStep2Polling()
    if (subscriptionId !== undefined) {
      await AppRuntime.runPromise(
        Effect.flatMap(CoreApi, (api) => api.deleteSubscription(subscriptionId, true)),
      ).catch(() => {})
    }
    setSubscriptionId(undefined)
    setRawItems([])
    setParserPendings([])
    setFilterPendings([])
    setStep2Polling(false)
    setStep(1)
  }

  // Step 2/3 取消：刪除訂閱，關閉 wizard
  const closeAndCleanup = async () => {
    stopStep2Polling()
    stopStep3Polling()
    if (subscriptionId !== undefined) {
      await AppRuntime.runPromise(
        Effect.flatMap(CoreApi, (api) => api.deleteSubscription(subscriptionId, true)),
      ).catch(() => {})
    }
    reset()
    onOpenChange(false)
  }

  // 確認全部待決項目（使用各自已設定的 confirm_level，否則預設 subscription）
  const confirmAllPending = useCallback(async (items: PendingAiResult[]) => {
    const pending = items.filter((p) => p.status === "pending")
    await Promise.all(
      pending.map((p) => {
        const level = (p.confirm_level ?? "subscription") as "global" | "subscription" | "anime_work"
        const targetId =
          level === "global" ? undefined : (p.confirm_target_id ?? subscriptionId)
        return AppRuntime.runPromise(
          Effect.flatMap(CoreApi, (api) =>
            api.confirmPendingAiResult(p.id, { level, target_id: targetId }),
          ),
        ).catch(() => {})
      }),
    )
  }, [subscriptionId])

  const { mutate: createSub, isLoading: creating } = useEffectMutation(() =>
    Effect.flatMap(CoreApi, (api) =>
      api.createSubscription({
        source_url: url.trim(),
        name: name.trim() || undefined,
        fetch_interval_minutes: interval === "" ? 30 : parseInt(interval),
        fetcher_id: fetcherId,
        overlap_policy: overlapPolicy,
      }),
    ),
  )

  const handleCreate = () => {
    createSub().then((sub) => {
      if (sub) {
        setSubscriptionId(sub.subscription_id)
        setStep(2)
      }
    })
  }

  // Step 2 computed values
  const failed = rawItems.filter((i) => i.status === "no_match" || i.status === "failed").length
  // 顯示所有待確認項目（含失敗的，讓使用者可以重試）
  const displayParserPendings = parserPendings
  const hasPendingParsers = displayParserPendings.some((p) => p.status === "pending")
  const step2NextEnabled = !step2Polling && !confirmingAll

  // Step 3 computed values
  const hasPendingFilters = filterPendings.some((p) => p.status === "pending")
  const allFilterSettled =
    filterPendings.length === 0 ||
    filterPendings.every((p) => p.status === "confirmed" || p.status === "failed")
  const step3DoneEnabled = !step3Polling && allFilterSettled && !confirmingAll

  const stepLabels: Record<WizardStep, string> = {
    1: t("subscriptions.wizardStep1"),
    2: t("subscriptions.wizardStep2"),
    3: t("subscriptions.wizardStep3"),
  }

  const handleClose = (v: boolean) => {
    if (!v) {
      if (subscriptionId !== undefined) {
        AppRuntime.runPromise(
          Effect.flatMap(CoreApi, (api) => api.deleteSubscription(subscriptionId, true)),
        ).catch(() => {})
      }
      reset()
      onOpenChange(false)
    } else {
      onOpenChange(true)
    }
  }

  const stepFooter = (() => {
    if (step === 1) return (
      <>
        <Button variant="outline" onClick={() => onOpenChange(false)}>{t("common.cancel")}</Button>
        <Button onClick={handleCreate} disabled={!url.trim() || creating}>
          {creating && <Loader2 className="mr-1 size-4 animate-spin" />}
          {t("subscriptions.createSubscription")}
        </Button>
      </>
    )
    if (step === 2) return (
      <>
        <Button variant="outline" onClick={closeAndCleanup}>{t("common.cancel")}</Button>
        <Button variant="outline" onClick={goBackToStep1}>{t("common.back")}</Button>
        <Button
          onClick={async () => {
            if (hasPendingParsers) {
              setConfirmingAll(true)
              await confirmAllPending(displayParserPendings)
              setConfirmingAll(false)
            }
            if (subscriptionId !== undefined) {
              setDetecting(true)
              await AppRuntime.runPromise(
                Effect.flatMap(CoreApi, (api) => api.detectConflicts(subscriptionId)),
              ).catch(() => {})
              setDetecting(false)
            }
            setStep(3)
          }}
          disabled={!step2NextEnabled || detecting}
        >
          {(confirmingAll || detecting) && <Loader2 className="mr-1 size-4 animate-spin" />}
          {hasPendingParsers ? t("subscriptions.confirmAllNext") : t("subscriptions.wizardNext")}
        </Button>
      </>
    )
    return (
      <>
        <Button variant="outline" onClick={closeAndCleanup}>{t("common.cancel")}</Button>
        <Button variant="outline" onClick={() => { stopStep3Polling(); setStep(2) }}>{t("common.back")}</Button>
        <Button
          onClick={async () => {
            if (hasPendingFilters) {
              setConfirmingAll(true)
              await confirmAllPending(filterPendings)
              setConfirmingAll(false)
            }
            onCreated?.()
            onOpenChange(false)
            reset()
          }}
          disabled={!step3DoneEnabled && !hasPendingFilters || confirmingAll}
        >
          {confirmingAll && <Loader2 className="mr-1 size-4 animate-spin" />}
          {hasPendingFilters ? t("subscriptions.confirmAllDone") : t("subscriptions.wizardDone")}
        </Button>
      </>
    )
  })()

  return (
    <FullScreenDialog
      open={open}
      onOpenChange={handleClose}
      title={t("subscriptions.wizardTitle", { step: stepLabels[step] })}
      size="full"
      subHeader={
        <div className="flex gap-2">
          {([1, 2, 3] as WizardStep[]).map((s) => (
            <div
              key={s}
              className={`flex-1 h-1 rounded-full transition-colors ${s <= step ? "bg-primary" : "bg-muted"}`}
            />
          ))}
        </div>
      }
      footer={stepFooter}
    >
      {/* Step 1: 基本設定 */}
      {step === 1 && (
        <div className="space-y-4">
          <div className="space-y-2">
            <Label>RSS URL *</Label>
            <Input
              value={url}
              onChange={(e) => setUrl(e.target.value)}
              placeholder="https://mikanani.me/RSS/..."
            />
          </div>
          <div className="space-y-2">
            <Label>{t("common.name")}</Label>
            <Input value={name} onChange={(e) => setName(e.target.value)} />
          </div>
          <div className="space-y-2">
            <Label>{t("subscriptions.fetchIntervalMinutes")}</Label>
            <Input
              type="number"
              min="0"
              value={interval}
              onChange={(e) => setIntervalVal(e.target.value)}
            />
          </div>
          <div className="space-y-2">
            <Label>Fetcher</Label>
            <Select
              value={fetcherId !== undefined ? String(fetcherId) : "auto"}
              onValueChange={(v) => setFetcherId(v === "auto" ? undefined : Number(v))}
            >
              <SelectTrigger>
                <SelectValue placeholder={t("subscriptions.autoSelect")} />
              </SelectTrigger>
              <SelectContent>
                <SelectItem value="auto">{t("subscriptions.autoSelect")}</SelectItem>
                {(fetcherModules ?? []).map((m) => (
                  <SelectItem key={m.module_id} value={String(m.module_id)}>
                    {m.name}
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
          </div>
          <div className="space-y-2">
            <Label>{t("subscriptions.overlapPolicy")}</Label>
            <OverlapPolicySelect value={overlapPolicy} onChange={setOverlapPolicy} />
          </div>
        </div>
      )}

      {/* Step 2: 解析確認 */}
      {step === 2 && (
        <div className="space-y-4">
          <div className="flex items-center gap-2 text-sm text-muted-foreground">
            {step2Polling && <Loader2 className="size-4 animate-spin" />}
            {failed > 0 && <span>{t("subscriptions.parseStats", { failed })}</span>}
          </div>
          {!step2Polling && displayParserPendings.length === 0 && failed === 0 ? (
            <div className="flex items-center gap-2 text-green-600 py-4">
              <CheckCircle2 className="size-5" />
              <span className="text-sm font-medium">{t("subscriptions.allParsed")}</span>
            </div>
          ) : (
            <WizardPendingList
              results={displayParserPendings}
              onAnyChange={() => {
                if (subscriptionId !== undefined) {
                  AppRuntime.runPromise(
                    Effect.flatMap(CoreApi, (api) =>
                      api.getPendingAiResults({ subscription_id: subscriptionId, result_type: "parser" }),
                    ),
                  ).then((pendings) => setParserPendings(pendings as PendingAiResult[]))
                }
              }}
            />
          )}
        </div>
      )}

      {/* Step 3: Conflict Filter */}
      {step === 3 && (
        <div className="space-y-4">
          {step3Polling && (
            <div className="flex items-center gap-2 text-sm text-muted-foreground">
              <Loader2 className="size-4 animate-spin" />
              <span>{t("subscriptions.detectingConflicts")}</span>
            </div>
          )}
          {!step3Polling && filterPendings.length === 0 ? (
            <div className="flex items-center gap-2 text-green-600 py-4">
              <CheckCircle2 className="size-5" />
              <span className="text-sm font-medium">{t("subscriptions.noConflicts")}</span>
            </div>
          ) : (
            <WizardPendingList
              results={filterPendings}
              onAnyChange={() => {
                if (subscriptionId !== undefined) {
                  AppRuntime.runPromise(
                    Effect.flatMap(CoreApi, (api) =>
                      api.getPendingAiResults({ subscription_id: subscriptionId, result_type: "filter" }),
                    ),
                  ).then((pendings) => setFilterPendings(pendings as PendingAiResult[]))
                }
              }}
            />
          )}
        </div>
      )}
    </FullScreenDialog>
  )
}
