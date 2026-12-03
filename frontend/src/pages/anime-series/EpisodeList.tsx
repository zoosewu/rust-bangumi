import { useState } from "react"
import { useTranslation } from "react-i18next"
import { Effect } from "effect"
import { toast } from "sonner"
import { AlertTriangle, ArrowRightLeft, ChevronDown, ChevronRight } from "lucide-react"
import { CoreApi } from "@/services/CoreApi"
import { useEffectQuery } from "@/hooks/useEffectQuery"
import { useEffectMutation } from "@/hooks/useEffectMutation"
import { EntityLink } from "@/components/shared/EntityLink"
import { DownloadBadge } from "@/components/shared/DownloadBadge"
import { CopyButton } from "@/components/shared/CopyButton"
import { TagBadge } from "@/components/shared/TagBadge"
import { ConfirmDialog } from "@/components/shared/ConfirmDialog"
import { Button } from "@/components/ui/button"
import { SubtitleGroupDialog } from "@/pages/subtitle-groups/SubtitleGroupDialog"
import { AnimeLinkDetailDialog } from "@/pages/anime-series/AnimeLinkDetailDialog"
import { linkUsage, type LinkUsage } from "@/pages/anime-series/linkUsage"
import { groupEpisodes, type Episode } from "@/pages/anime-series/episodes"
import { cn } from "@/lib/utils"
import type { AnimeLinkRich } from "@/schemas/anime"

interface EpisodeListProps {
  seriesId: number
  /** 只顯示這些集數（訂閱頁：這個訂閱提供的集數） */
  episodes?: readonly number[]
  /** 改變時重新載入（例如過濾規則、解析器變更後） */
  reloadKey?: number
}

/** 一季的集數：每集一行顯示採用中的版本，點開看到這一集所有版本並可改用 */
export function EpisodeList({ seriesId, episodes, reloadKey = 0 }: EpisodeListProps) {
  const { t } = useTranslation()
  const [expanded, setExpanded] = useState<Set<number>>(new Set())
  const [groupDialog, setGroupDialog] = useState<{ id: number; name: string } | null>(null)
  const [detailLink, setDetailLink] = useState<AnimeLinkRich | null>(null)
  const [chooseTarget, setChooseTarget] = useState<AnimeLinkRich | null>(null)

  const { data: links, isLoading, refetch } = useEffectQuery(
    () =>
      Effect.gen(function* () {
        const api = yield* CoreApi
        return yield* api.getAnimeLinksRich(seriesId)
      }),
    [seriesId, reloadKey],
  )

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
        refetch()
      },
      (e) => {
        setChooseTarget(null)
        toast.error(t("animeLink.chooseFailed"), {
          description: e instanceof Error ? e.message : String(e),
        })
      },
    )
  }

  const toggle = (ep: number) =>
    setExpanded((prev) => {
      const next = new Set(prev)
      if (next.has(ep)) next.delete(ep)
      else next.add(ep)
      return next
    })

  const list = groupEpisodes(links ?? [], episodes)

  return (
    <>
      <div className="rounded-md border divide-y text-sm">
        {list.map((ep) => (
          <div key={ep.episode_no}>
            <EpisodeRow episode={ep} open={expanded.has(ep.episode_no)} onToggle={() => toggle(ep.episode_no)} />
            {expanded.has(ep.episode_no) && (
              <div className="divide-y border-t font-mono">
                {ep.versions.map((link) => (
                  <LinkRow
                    key={link.link_id}
                    link={link}
                    onGroupClick={setGroupDialog}
                    onConflictClick={setDetailLink}
                    onChoose={setChooseTarget}
                  />
                ))}
              </div>
            )}
          </div>
        ))}
        {!isLoading && list.length === 0 && (
          <div className="px-3 py-4 text-center text-muted-foreground">
            {t("animeSeries.noLinks", "No links for this season.")}
          </div>
        )}
      </div>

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

function EpisodeRow({
  episode,
  open,
  onToggle,
}: {
  episode: Episode<AnimeLinkRich>
  open: boolean
  onToggle: () => void
}) {
  const { t } = useTranslation()
  const { state } = episode
  const Chevron = open ? ChevronDown : ChevronRight
  return (
    <button
      type="button"
      onClick={onToggle}
      className="flex w-full items-center gap-2 px-3 py-2 text-left hover:bg-muted/40 transition-colors"
    >
      <Chevron className="h-3.5 w-3.5 shrink-0 text-muted-foreground" />
      <span className="w-12 shrink-0 font-mono">Ep{episode.episode_no}</span>
      {state.kind === "adopted" ? (
        <>
          <span className="flex-1 truncate">{state.link.group_name}</span>
          <span className="shrink-0">
            {state.link.download ? (
              <DownloadBadge status={state.link.download.status} progress={state.link.download.progress} />
            ) : (
              <TagBadge tone="warning">{t("tags.download.pending")}</TagBadge>
            )}
          </span>
        </>
      ) : state.kind === "conflict" ? (
        <span className="flex flex-1 items-center gap-1 text-amber-600 dark:text-amber-400">
          <AlertTriangle className="h-3.5 w-3.5" />
          {t("animeLink.versionsToChoose", { count: state.count })}
        </span>
      ) : (
        <span className="flex-1 text-muted-foreground">{t("animeLink.noVersionInUse")}</span>
      )}
    </button>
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
    <div className={cn("flex items-center gap-2 py-2 pl-9 pr-3", USAGE_STYLE[usage].row)}>
      <span className="shrink-0 w-4 text-center font-bold">{USAGE_STYLE[usage].sign}</span>
      <EntityLink
        type="subtitle_group"
        id={link.group_id}
        name={link.group_name}
        onClick={() => onGroupClick({ id: link.group_id, name: link.group_name })}
        className="shrink-0"
      />
      {link.subscription_id != null && (
        <EntityLink
          type="subscription"
          id={link.subscription_id}
          name={link.subscription_name}
          className="max-w-48 shrink-0 truncate font-sans"
        />
      )}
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
