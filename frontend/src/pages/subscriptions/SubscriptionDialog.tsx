import { useState } from "react"
import { useTranslation } from "react-i18next"
import { formatDateTime } from "@/lib/datetime"
import { Effect } from "effect"
import { CoreApi } from "@/services/CoreApi"
import { useEffectMutation } from "@/hooks/useEffectMutation"
import { useEffectQuery } from "@/hooks/useEffectQuery"
import { FullScreenDialog } from "@/components/shared/FullScreenDialog"
import { FilterRuleEditor } from "@/components/shared/FilterRuleEditor"
import { ParserEditor } from "@/components/shared/ParserEditor"
import { MonospaceBlock } from "@/components/shared/MonospaceBlock"
import { InfoSection } from "@/components/shared/InfoSection"
import { InfoItem } from "@/components/shared/InfoItem"
import { EntityLink } from "@/components/shared/EntityLink"
import { EpisodeList } from "@/pages/anime-series/EpisodeList"
import { Input } from "@/components/ui/input"
import { Switch } from "@/components/ui/switch"
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select"
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs"
import { toast } from "sonner"
import type { Subscription, OverlapPolicy } from "@/schemas/subscription"
import { OverlapPolicySelect } from "./OverlapPolicySelect"
import type { ServiceModule } from "@/schemas/service-module"

interface SubscriptionDialogProps {
  subscription: Subscription
  open: boolean
  onOpenChange: (open: boolean) => void
  onSubscriptionChange?: () => void
}

export function SubscriptionDialog({ subscription, open, onOpenChange, onSubscriptionChange }: SubscriptionDialogProps) {
  const { t } = useTranslation()
  const [editing, setEditing] = useState(false)
  // Track saved values locally so the UI reflects changes before the parent refetches
  const [savedValues, setSavedValues] = useState({
    name: subscription.name ?? "",
    fetch_interval_minutes: subscription.fetch_interval_minutes,
    is_active: subscription.is_active,
    preferred_downloader_id: subscription.preferred_downloader_id ?? null,
    overlap_policy: subscription.overlap_policy,
  })
  const [editForm, setEditForm] = useState({
    name: subscription.name ?? "",
    fetch_interval_minutes: subscription.fetch_interval_minutes,
    is_active: subscription.is_active,
    preferred_downloader_id: subscription.preferred_downloader_id ?? null,
    overlap_policy: subscription.overlap_policy,
  })

  const { data: downloaderModules } = useEffectQuery(
    () =>
      Effect.gen(function* () {
        const api = yield* CoreApi
        return yield* api.getDownloaderModules
      }),
    [],
  )

  const { data: seasons, isLoading: loadingSeasons } = useEffectQuery(
    () =>
      Effect.gen(function* () {
        const api = yield* CoreApi
        return yield* api.getSubscriptionEpisodes(subscription.subscription_id)
      }),
    [subscription.subscription_id],
  )
  // 過濾規則、解析器變更後重新載入集數
  const [episodesVersion, setEpisodesVersion] = useState(0)
  const reloadEpisodes = () => setEpisodesVersion((v) => v + 1)

  const { mutate: doUpdate, isLoading: saving } = useEffectMutation(
    (req: { name?: string; fetch_interval_minutes?: number; is_active?: boolean; preferred_downloader_id?: number | null; overlap_policy?: OverlapPolicy }) =>
      Effect.gen(function* () {
        const api = yield* CoreApi
        return yield* api.updateSubscription(subscription.subscription_id, req)
      }),
  )

  const handleSave = () => {
    doUpdate({
      name: editForm.name || undefined,
      fetch_interval_minutes: editForm.fetch_interval_minutes,
      is_active: editForm.is_active,
      preferred_downloader_id: editForm.preferred_downloader_id,
      // 只在改變時送出：改設定會讓 core 重新判斷各集要用哪個版本
      overlap_policy:
        editForm.overlap_policy !== savedValues.overlap_policy ? editForm.overlap_policy : undefined,
    }).then(() => {
      toast.success(t("common.saved", "Saved"))
      setSavedValues({ ...editForm })
      setEditing(false)
      onSubscriptionChange?.()
    }).catch(() => {
      toast.error(t("common.saveFailed", "Save failed"))
    })
  }

  const preferredDownloaderName = savedValues.preferred_downloader_id && downloaderModules
    ? ((downloaderModules as ServiceModule[]).find(
        (m) => m.module_id === savedValues.preferred_downloader_id,
      )?.name ?? `ID: ${savedValues.preferred_downloader_id}`)
    : "-"

  return (
    <FullScreenDialog
      open={open}
      onOpenChange={onOpenChange}
      title={subscription.name ?? String(subscription.source_url)}
    >
      <div className="space-y-6">
        {/* Source URL — standalone at top */}
        <MonospaceBlock
          label={t("subscriptions.sourceUrl", "Source URL")}
          text={String(subscription.source_url)}
        />

        {/* Info section with edit mode */}
        <InfoSection
          editing={editing}
          saving={saving}
          onEdit={() => {
            setEditForm({ ...savedValues })
            setEditing(true)
          }}
          onSave={handleSave}
          onCancel={() => setEditing(false)}
        >
          <InfoItem label={t("common.id")} value={String(subscription.subscription_id)} />
          {editing ? (
            <>
              <div>
                <p className="text-xs text-muted-foreground mb-1">{t("common.name")}</p>
                <Input
                  value={editForm.name}
                  onChange={(e) => setEditForm((f) => ({ ...f, name: e.target.value }))}
                  placeholder={t("subscriptions.name")}
                  className="h-8 text-sm"
                />
              </div>
              <div>
                <p className="text-xs text-muted-foreground mb-1">{t("subscriptions.interval", "Interval")}</p>
                <div className="flex items-center gap-1">
                  <Input
                    type="number"
                    min={0}
                    value={editForm.fetch_interval_minutes}
                    onChange={(e) => setEditForm((f) => ({ ...f, fetch_interval_minutes: Number(e.target.value) }))}
                    className="h-8 text-sm w-20"
                  />
                  <span className="text-xs text-muted-foreground">min</span>
                </div>
              </div>
              <div>
                <p className="text-xs text-muted-foreground mb-1">{t("common.status")}</p>
                <div className="flex items-center gap-2 h-8">
                  <Switch
                    checked={editForm.is_active}
                    onCheckedChange={(checked) => setEditForm((f) => ({ ...f, is_active: checked }))}
                  />
                  <span className="text-sm">{editForm.is_active ? "Active" : "Inactive"}</span>
                </div>
              </div>
              {downloaderModules && downloaderModules.length > 0 && (
                <div>
                  <p className="text-xs text-muted-foreground mb-1">{t("subscriptions.preferredDownloader")}</p>
                  <Select
                    value={editForm.preferred_downloader_id ? String(editForm.preferred_downloader_id) : "none"}
                    onValueChange={(v) =>
                      setEditForm((f) => ({
                        ...f,
                        preferred_downloader_id: v === "none" ? null : Number(v),
                      }))
                    }
                  >
                    <SelectTrigger size="sm">
                      <SelectValue />
                    </SelectTrigger>
                    <SelectContent>
                      <SelectItem value="none">{t("subscriptions.useGlobalPriority")}</SelectItem>
                      {(downloaderModules as ServiceModule[]).map((m) => (
                        <SelectItem key={m.module_id} value={String(m.module_id)}>
                          {m.name}
                        </SelectItem>
                      ))}
                    </SelectContent>
                  </Select>
                </div>
              )}
              <div>
                <p className="text-xs text-muted-foreground mb-1">{t("subscriptions.overlapPolicy")}</p>
                <OverlapPolicySelect
                  value={editForm.overlap_policy}
                  onChange={(overlap_policy) => setEditForm((f) => ({ ...f, overlap_policy }))}
                />
              </div>
            </>
          ) : (
            <>
              <InfoItem label={t("common.name")} value={savedValues.name || "-"} />
              <InfoItem label={t("subscriptions.interval", "Interval")} value={savedValues.fetch_interval_minutes === 0 ? t("subscriptions.fetchOnce", "Once") : `${savedValues.fetch_interval_minutes} min`} />
              <InfoItem
                label={t("common.status")}
                value={savedValues.is_active ? "Active" : "Inactive"}
              />
              <InfoItem
                label={t("subscriptions.preferredDownloader")}
                value={preferredDownloaderName}
              />
              <InfoItem
                label={t("subscriptions.overlapPolicy")}
                value={t(`subscriptions.overlap.${savedValues.overlap_policy}`)}
              />
            </>
          )}
          <InfoItem
            label={t("subscriptions.lastFetched", "Last Fetched")}
            value={subscription.last_fetched_at ? formatDateTime(String(subscription.last_fetched_at)) : t("common.never")}
          />
        </InfoSection>

        <Tabs defaultValue="episodes">
          <TabsList variant="line">
            <TabsTrigger value="episodes">{t("subscriptions.episodes")}</TabsTrigger>
            <TabsTrigger value="filters">{t("dialog.filterRules", "Filter Rules")}</TabsTrigger>
            <TabsTrigger value="parsers">{t("dialog.parsers", "Parsers")}</TabsTrigger>
          </TabsList>
          <TabsContent value="episodes" className="mt-4 space-y-6">
            {(seasons ?? []).map((season) => (
              <div key={season.series_id} className="space-y-2">
                <EntityLink
                  type="anime"
                  id={season.series_id}
                  name={`${season.anime_title} S${season.series_no}`}
                  className="text-sm font-medium"
                />
                <EpisodeList
                  seriesId={season.series_id}
                  episodes={season.episodes}
                  reloadKey={episodesVersion}
                />
              </div>
            ))}
            {!loadingSeasons && (seasons ?? []).length === 0 && (
              <p className="text-sm text-muted-foreground">{t("animeSeries.noLinks", "No links for this season.")}</p>
            )}
          </TabsContent>
          <TabsContent value="filters" className="mt-4">
            <FilterRuleEditor
              targetType="fetcher"
              targetId={subscription.subscription_id}
              onRulesChange={reloadEpisodes}
            />
          </TabsContent>
          <TabsContent value="parsers" className="mt-4">
            <ParserEditor
              createdFromType="subscription"
              createdFromId={subscription.subscription_id}
              onParsersChange={reloadEpisodes}
            />
          </TabsContent>
        </Tabs>
      </div>
    </FullScreenDialog>
  )
}
