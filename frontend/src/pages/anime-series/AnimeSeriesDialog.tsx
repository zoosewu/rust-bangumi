import { useState } from "react"
import { useTranslation } from "react-i18next"
import { Effect } from "effect"
import { CoreApi } from "@/services/CoreApi"
import { useEffectQuery } from "@/hooks/useEffectQuery"
import { useEffectMutation } from "@/hooks/useEffectMutation"
import { EntityLink } from "@/components/shared/EntityLink"
import { FullScreenDialog } from "@/components/shared/FullScreenDialog"
import { FilterRuleEditor } from "@/components/shared/FilterRuleEditor"
import { ParserEditor } from "@/components/shared/ParserEditor"
import { InfoSection } from "@/components/shared/InfoSection"
import { InfoItem } from "@/components/shared/InfoItem"
import { DownloadBadge } from "@/components/shared/DownloadBadge"
import { CopyButton } from "@/components/shared/CopyButton"
import { TagBadge } from "@/components/shared/TagBadge"
import { ConfirmDialog } from "@/components/shared/ConfirmDialog"
import { Button } from "@/components/ui/button"
import { Input } from "@/components/ui/input"
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select"
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs"
import { SubtitleGroupDialog } from "@/pages/subtitle-groups/SubtitleGroupDialog"
import { AnimeLinkDetailDialog } from "@/pages/anime-series/AnimeLinkDetailDialog"
import { linkUsage, type LinkUsage } from "@/pages/anime-series/linkUsage"
import { sortByTitle } from "@/lib/sort"
import { cn } from "@/lib/utils"
import { Save, X, AlertTriangle, ArrowRightLeft } from "lucide-react"
import { toast } from "sonner"
import type { AnimeRich, AnimeLinkRich } from "@/schemas/anime"

interface AnimeDialogProps {
  series: AnimeRich
  open: boolean
  onOpenChange: (open: boolean) => void
}

export function AnimeDialog({ series, open, onOpenChange }: AnimeDialogProps) {
  const { t } = useTranslation()
  const [groupDialog, setGroupDialog] = useState<{ id: number; name: string } | null>(null)
  const [detailLink, setDetailLink] = useState<AnimeLinkRich | null>(null)
  const [chooseTarget, setChooseTarget] = useState<AnimeLinkRich | null>(null)
  const [editing, setEditing] = useState(false)
  const [editForm, setEditForm] = useState({
    season_id: "",
    description: series.description ?? "",
    aired_date: series.aired_date?.slice(0, 10) ?? "",
    end_date: series.end_date?.slice(0, 10) ?? "",
  })
  const [addingNewSeason, setAddingNewSeason] = useState(false)
  const [newSeasonYear, setNewSeasonYear] = useState(String(new Date().getFullYear()))
  const [newSeasonName, setNewSeasonName] = useState("")
  // Local override for values saved but not yet reflected in parent's series prop
  const [savedOverride, setSavedOverride] = useState<{
    season: { year: number; season: string } | null
    description: string | null
    aired_date: string | null
    end_date: string | null
  } | null>(null)

  const displaySeason = savedOverride?.season ?? series.season
  const displayDescription = savedOverride !== null ? savedOverride.description : series.description
  const displayAiredDate = savedOverride !== null ? savedOverride.aired_date : series.aired_date
  const displayEndDate = savedOverride !== null ? savedOverride.end_date : series.end_date

  const { data: links, refetch: refetchLinks } = useEffectQuery(
    () =>
      Effect.gen(function* () {
        const api = yield* CoreApi
        return yield* api.getAnimeLinksRich(series.series_id)
      }),
    [series.series_id],
  )

  const { data: seasons, refetch: refetchSeasons } = useEffectQuery(
    () =>
      Effect.gen(function* () {
        const api = yield* CoreApi
        return yield* api.getSeasons
      }),
    [],
  )

  const { mutate: doUpdate, isLoading: saving } = useEffectMutation(
    (req: { season_id?: number | null; description?: string | null; aired_date?: string | null; end_date?: string | null }) =>
      Effect.gen(function* () {
        const api = yield* CoreApi
        return yield* api.updateAnime(series.series_id, req)
      }),
  )

  const { mutate: doCreateSeason } = useEffectMutation(
    (req: { year: number; season: string }) =>
      Effect.gen(function* () {
        const api = yield* CoreApi
        return yield* api.createSeason(req)
      }),
  )

  const handleSave = () => {
    const savedSeasonId = editForm.season_id ? Number(editForm.season_id) : null
    doUpdate({
      season_id: savedSeasonId,
      description: editForm.description || null,
      aired_date: editForm.aired_date || null,
      end_date: editForm.end_date || null,
    }).then(() => {
      toast.success(t("common.saved", "Saved"))
      const savedSeason = savedSeasonId
        ? (seasons ?? []).find((s) => s.season_id === savedSeasonId)
        : null
      setSavedOverride({
        season: savedSeason ? { year: savedSeason.year, season: savedSeason.season } : null,
        description: editForm.description || null,
        aired_date: editForm.aired_date || null,
        end_date: editForm.end_date || null,
      })
      setEditing(false)
    }).catch(() => {
      toast.error(t("common.saveFailed", "Save failed"))
    })
  }

  const handleCreateSeason = () => {
    const year = Number(newSeasonYear)
    if (!year || !newSeasonName.trim()) return
    doCreateSeason({ year, season: newSeasonName.trim() }).then((created) => {
      setEditForm((f) => ({ ...f, season_id: String(created.season_id) }))
      setAddingNewSeason(false)
      setNewSeasonYear(String(new Date().getFullYear()))
      setNewSeasonName("")
      refetchSeasons()
      toast.success(t("common.saved", "Saved"))
    }).catch(() => {
      toast.error(t("common.saveFailed", "Save failed"))
    })
  }

  const { mutate: chooseVersion, isLoading: choosing } = useEffectMutation((linkId: number) =>
    Effect.flatMap(CoreApi, (api) => api.chooseLinkVersion(linkId)),
  )

  const confirmChoose = () => {
    if (!chooseTarget) return
    chooseVersion(chooseTarget.link_id).then(
      (r) => {
        setChooseTarget(null)
        toast.success(t("animeLink.chosen", { episode: chooseTarget.episode_no }), {
          description: [
            chooseTarget.title,
            t("animeLink.chosenCancelled", { count: r.cancelled_downloads }),
            r.dispatched > 0 ? t("animeLink.chosenDispatched") : null,
            r.kept_in_library.length > 0 ? t("animeLink.chosenKeptInLibrary") : null,
          ]
            .filter(Boolean)
            .join("\n"),
        })
        refetchLinks()
      },
      (e) => {
        setChooseTarget(null)
        toast.error(t("animeLink.chooseFailed"), {
          description: e instanceof Error ? e.message : String(e),
        })
      },
    )
  }

  const sortedLinks = sortByTitle(links ?? [])

  return (
    <>
      <FullScreenDialog
        open={open}
        onOpenChange={onOpenChange}
        title={`${series.anime_title} - S${series.series_no}`}
      >
        <div className="space-y-6">
          {/* Info section */}
          <InfoSection
            editing={editing}
            saving={saving}
            onEdit={() => {
              setEditForm({
                season_id: "",
                description: displayDescription ?? "",
                aired_date: displayAiredDate?.slice(0, 10) ?? "",
                end_date: displayEndDate?.slice(0, 10) ?? "",
              })
              setEditing(true)
            }}
            onSave={handleSave}
            onCancel={() => { setEditing(false); setAddingNewSeason(false) }}
          >
              <InfoItem label={t("animeSeries.animeTitle", "Anime")} value={series.anime_title} />
              {editing ? (
                <div>
                  <p className="text-xs text-muted-foreground mb-1">{t("animeSeries.season", "Aired Season")}</p>
                  {!addingNewSeason ? (
                    <div className="flex gap-1">
                      <Select
                        value={editForm.season_id}
                        onValueChange={(v) => setEditForm((f) => ({ ...f, season_id: v }))}
                      >
                        <SelectTrigger className="h-8 text-sm flex-1">
                          <SelectValue placeholder={`${series.season.year} ${series.season.season}`} />
                        </SelectTrigger>
                        <SelectContent>
                          {(seasons ?? []).map((s) => (
                            <SelectItem key={s.season_id} value={String(s.season_id)}>
                              {s.year} {s.season}
                            </SelectItem>
                          ))}
                        </SelectContent>
                      </Select>
                      <Button variant="outline" size="sm" className="h-8 px-2 shrink-0" onClick={() => setAddingNewSeason(true)}>+</Button>
                    </div>
                  ) : (
                    <div className="flex gap-1">
                      <Input
                        type="number"
                        placeholder={t("parsers.year", "Year")}
                        value={newSeasonYear}
                        onChange={(e) => setNewSeasonYear(e.target.value)}
                        className="h-8 text-sm flex-1"
                      />
                      <Input
                        placeholder={t("parsers.season", "Season")}
                        value={newSeasonName}
                        onChange={(e) => setNewSeasonName(e.target.value)}
                        className="h-8 text-sm flex-1"
                      />
                      <Button size="sm" className="h-8 px-2 shrink-0" onClick={handleCreateSeason}>
                        <Save className="h-3.5 w-3.5" />
                      </Button>
                      <Button variant="ghost" size="sm" className="h-8 px-2 shrink-0" onClick={() => setAddingNewSeason(false)}>
                        <X className="h-3.5 w-3.5" />
                      </Button>
                    </div>
                  )}
                </div>
              ) : (
                <InfoItem
                  label={t("animeSeries.season", "Aired Season")}
                  value={`${displaySeason.year} ${displaySeason.season}`}
                />
              )}
              <InfoItem
                label={t("animeSeries.episodes", "Episodes")}
                value={`${series.episode_downloaded} / ${series.episode_found}`}
              />
              <InfoItem label={t("animeSeries.subscriptions", "Subscriptions")}>
                {series.subscriptions.length > 0 ? (
                  <ul className="space-y-0.5">
                    {series.subscriptions.map((s) => (
                      <li key={s.subscription_id}>
                        <EntityLink
                          type="subscription"
                          id={s.subscription_id}
                          name={s.name}
                          className="text-sm"
                        />
                      </li>
                    ))}
                  </ul>
                ) : (
                  <p className="text-sm font-medium">-</p>
                )}
              </InfoItem>
              {editing ? (
                <>
                  <EditItem
                    label={t("animeSeries.airedDate", "Aired")}
                    type="date"
                    value={editForm.aired_date}
                    onChange={(v) => setEditForm((f) => ({ ...f, aired_date: v }))}
                  />
                  <EditItem
                    label={t("animeSeries.endDate", "Ended")}
                    type="date"
                    value={editForm.end_date}
                    onChange={(v) => setEditForm((f) => ({ ...f, end_date: v }))}
                  />
                  <div className="col-span-full">
                    <EditItem
                      label={t("animeSeries.description", "Description")}
                      value={editForm.description}
                      onChange={(v) => setEditForm((f) => ({ ...f, description: v }))}
                    />
                  </div>
                </>
              ) : (
                <>
                  {displayAiredDate && (
                    <InfoItem label={t("animeSeries.airedDate", "Aired")} value={displayAiredDate.slice(0, 10)} />
                  )}
                  {displayEndDate && (
                    <InfoItem label={t("animeSeries.endDate", "Ended")} value={displayEndDate.slice(0, 10)} />
                  )}
                  {displayDescription && (
                    <div className="col-span-full">
                      <InfoItem label={t("animeSeries.description", "Description")} value={displayDescription} />
                    </div>
                  )}
                </>
              )}
          </InfoSection>

          {/* Main tabs */}
          <Tabs defaultValue="details">
            <TabsList>
              <TabsTrigger value="details">{t("dialog.details", "Details")}</TabsTrigger>
              <TabsTrigger value="links">{t("dialog.animeLinks", "Anime Links")}</TabsTrigger>
            </TabsList>

            <TabsContent value="details" className="mt-4">
              {/* Sub-tabs for filter rules and parsers */}
              <Tabs defaultValue="filters">
                <TabsList variant="line">
                  <TabsTrigger value="filters">{t("dialog.filterRules", "Filter Rules")}</TabsTrigger>
                  <TabsTrigger value="parsers">{t("dialog.parsers", "Parsers")}</TabsTrigger>
                </TabsList>
                <TabsContent value="filters" className="mt-4">
                  <div className="space-y-6">
                    <FilterRuleEditor
                      targetType="anime"
                      targetId={series.series_id}
                      onRulesChange={refetchLinks}
                    />
                    {series.subscriptions.map((sub) => (
                      <div key={sub.subscription_id}>
                        <p className="text-xs text-muted-foreground mb-2">
                          {t("dialog.fromSubscription")}: <EntityLink type="subscription" id={sub.subscription_id} name={sub.name} />
                        </p>
                        <FilterRuleEditor
                          targetType="fetcher"
                          targetId={sub.subscription_id}
                          readOnly
                        />
                      </div>
                    ))}
                  </div>
                </TabsContent>
                <TabsContent value="parsers" className="mt-4">
                  <div className="space-y-6">
                    <ParserEditor
                      createdFromType="anime"
                      createdFromId={series.series_id}
                      onParsersChange={refetchLinks}
                    />
                    {series.subscriptions.map((sub) => (
                      <div key={sub.subscription_id}>
                        <p className="text-xs text-muted-foreground mb-2">
                          {t("dialog.fromSubscription")}: <EntityLink type="subscription" id={sub.subscription_id} name={sub.name} />
                        </p>
                        <ParserEditor
                          createdFromType="subscription"
                          createdFromId={sub.subscription_id}
                          readOnly
                        />
                      </div>
                    ))}
                  </div>
                </TabsContent>
              </Tabs>
            </TabsContent>

            <TabsContent value="links" className="mt-4">
              <div className="rounded-md border divide-y text-sm font-mono">
                {sortedLinks.map((link) => (
                  <LinkRow key={link.link_id} link={link} onGroupClick={setGroupDialog} onConflictClick={setDetailLink} onChoose={setChooseTarget} />
                ))}
                {(links ?? []).length === 0 && (
                  <div className="px-3 py-4 text-center text-muted-foreground font-sans">
                    {t("animeSeries.noLinks", "No links for this season.")}
                  </div>
                )}
              </div>
            </TabsContent>
          </Tabs>
        </div>
      </FullScreenDialog>

      {/* Stacked dialog for subtitle group */}
      {groupDialog && (
        <SubtitleGroupDialog
          groupId={groupDialog.id}
          groupName={groupDialog.name}
          open={!!groupDialog}
          onOpenChange={(open) => {
            if (!open) setGroupDialog(null)
          }}
        />
      )}

      <ConfirmDialog
        open={!!chooseTarget}
        onOpenChange={(open) => {
          if (!open) setChooseTarget(null)
        }}
        title={t("animeLink.chooseTitle", { episode: chooseTarget?.episode_no })}
        description={t("animeLink.chooseDescription")}
        loading={choosing}
        confirmVariant="default"
        confirmLabel={t("animeLink.chooseConfirm")}
        onConfirm={confirmChoose}
      >
        <p className="break-all font-mono text-xs">{chooseTarget?.title}</p>
      </ConfirmDialog>

      {/* Detail dialog for conflicted links */}
      {detailLink && (
        <AnimeLinkDetailDialog
          link={detailLink}
          allLinks={links ?? []}
          open={!!detailLink}
          onOpenChange={(open) => {
            if (!open) setDetailLink(null)
          }}
        />
      )}
    </>
  )
}

function EditItem({
  label,
  value,
  onChange,
  type = "text",
}: {
  label: string
  value: string
  onChange: (v: string) => void
  type?: string
}) {
  return (
    <div>
      <p className="text-xs text-muted-foreground mb-1">{label}</p>
      <Input
        type={type}
        value={value}
        onChange={(e) => onChange(e.target.value)}
        className="h-8 text-sm"
      />
    </div>
  )
}

const USAGE_STYLE: Record<LinkUsage, { row: string; sign: string }> = {
  used: {
    row: "bg-green-50 text-green-900 dark:bg-green-950/30 dark:text-green-300",
    sign: "+",
  },
  unused: { row: "bg-muted/40 text-muted-foreground", sign: "·" },
  filtered: {
    row: "bg-red-50 text-red-900 dark:bg-red-950/30 dark:text-red-300",
    sign: "-",
  },
}

function LinkRow({
  link,
  onGroupClick,
  onConflictClick,
  onChoose,
}: {
  link: AnimeLinkRich
  onGroupClick: (g: { id: number; name: string }) => void
  onConflictClick: (link: AnimeLinkRich) => void
  onChoose: (link: AnimeLinkRich) => void
}) {
  const { t } = useTranslation()
  const dl = link.download
  const usage = linkUsage(link)
  return (
    <div className={cn("flex items-center gap-2 px-3 py-2", USAGE_STYLE[usage].row)}>
      <span className="shrink-0 w-4 text-center font-bold">{USAGE_STYLE[usage].sign}</span>
      <span className="w-12 shrink-0">Ep{link.episode_no}</span>
      <EntityLink
        type="subtitle_group"
        id={link.group_id}
        name={link.group_name}
        onClick={() => onGroupClick({ id: link.group_id, name: link.group_name })}
        className="shrink-0"
      />
      <span className="flex-1 truncate text-xs opacity-70">{link.title ?? ""}</span>
      {link.conflict_flag && (
        <button
          type="button"
          title="This link has a conflict"
          className="shrink-0 text-amber-500 hover:text-amber-600"
          onClick={() => onConflictClick(link)}
        >
          <AlertTriangle className="h-3.5 w-3.5" />
        </button>
      )}
      {link.manual_choice ? (
        <TagBadge tone="success">{t("animeLink.manualChoice")}</TagBadge>
      ) : (
        <Button
          variant="outline"
          size="sm"
          className="h-6 shrink-0 gap-1 px-2 font-sans text-xs"
          onClick={() => onChoose(link)}
        >
          <ArrowRightLeft className="h-3 w-3" />
          {t("animeLink.chooseVersion")}
        </Button>
      )}
      <CopyButton text={link.url} />
      <span className="shrink-0">
        {usage === "used" && dl ? (
          <DownloadBadge status={dl.status} progress={dl.progress} />
        ) : usage === "used" ? (
          <TagBadge tone="warning">{t("tags.download.pending")}</TagBadge>
        ) : usage === "unused" ? (
          <TagBadge tone="muted">{t("animeLink.notUsed")}</TagBadge>
        ) : (
          <TagBadge tone="muted">{t("tags.status.eliminated")}</TagBadge>
        )}
      </span>
    </div>
  )
}
