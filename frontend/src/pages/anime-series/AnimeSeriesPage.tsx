import { useState } from "react"
import { useTranslation } from "react-i18next"
import { Effect } from "effect"
import { LayoutGrid, List } from "lucide-react"
import { CoreApi } from "@/services/CoreApi"
import { useEffectQuery } from "@/hooks/useEffectQuery"
import { useSelectedFromQuery } from "@/hooks/useSelectedFromQuery"
import { DataTable } from "@/components/shared/DataTable"
import type { Column } from "@/components/shared/DataTable"
import { TagBadge } from "@/components/shared/TagBadge"
import { Button } from "@/components/ui/button"
import { PageHeader } from "@/components/shared/PageHeader"
import { TitleCell } from "@/components/shared/TitleCell"
import { AnimeDialog } from "./AnimeSeriesDialog"
import { AnimeCard } from "@/components/AnimeSeriesCard"
import type { AnimeRich } from "@/schemas/anime"
import { SearchBar } from "@/components/shared/SearchBar"
import { useTableSearch } from "@/hooks/useTableSearch"

export default function AnimePage() {
  const { t } = useTranslation()
  const [searchQuery, setSearchQuery] = useState("")
  const [viewMode, setViewMode] = useState<"grid" | "list">(() => {
    return (localStorage.getItem("anime-series-view") as "grid" | "list") ?? "grid"
  })

  const handleViewMode = (mode: "grid" | "list") => {
    setViewMode(mode)
    localStorage.setItem("anime-series-view", mode)
  }

  const { data: seriesList, isLoading, refetch } = useEffectQuery(
    () =>
      Effect.gen(function* () {
        const api = yield* CoreApi
        return yield* api.getAllAnime({ excludeEmpty: true })
      }),
    [],
  )
  const [selected, setSelected] = useSelectedFromQuery<AnimeRich>(
    seriesList ?? undefined,
    (s) => s.series_id,
  )

  const filteredList = useTableSearch(seriesList ?? [], searchQuery)

  const columns: Column<Record<string, unknown>>[] = [
    {
      key: "anime_title",
      header: t("animeSeries.animeTitle", "Anime"),
      headClassName: "min-w-[420px]",
      cellClassName: "min-w-[420px]",
      render: (item) => <TitleCell value={String(item.anime_title)} />,
    },
    {
      key: "series_no",
      header: t("animeSeries.seriesNo", "Season #"),
      render: (item) => (
        <span className="tabular-nums">S{String(item.series_no)}</span>
      ),
    },
    {
      key: "season",
      header: t("animeSeries.season", "Aired Season"),
      render: (item) => {
        const s = item.season as { year: number; season: string }
        return (
          <TagBadge>
            {s.year} {s.season}
          </TagBadge>
        )
      },
    },
    {
      key: "episodes",
      header: t("animeSeries.episodes", "Episodes"),
      render: (item) => (
        <span className="tabular-nums">
          {String(item.episode_downloaded)} / {String(item.episode_found)}
        </span>
      ),
    },
    {
      key: "subscriptions",
      header: t("animeSeries.subscriptions", "Subscriptions"),
      render: (item) => {
        const subs = item.subscriptions as Array<{ subscription_id: number; name: string | null }>
        if (!subs || subs.length === 0) return <span className="text-muted-foreground">-</span>
        return (
          <div className="flex flex-wrap gap-1">
            {subs.map((sub) => (
              <TagBadge key={sub.subscription_id} tone="info">
                {sub.name ?? `#${sub.subscription_id}`}
              </TagBadge>
            ))}
          </div>
        )
      },
    },
  ]

  return (
    <div className="space-y-6">
      <PageHeader
        title={t("animeSeries.title", "Anime Seasons")}
        actions={
          <div className="flex items-center gap-1">
            <Button
              variant={viewMode === "list" ? "secondary" : "ghost"}
              size="icon"
              onClick={() => handleViewMode("list")}
            >
              <List className="h-4 w-4" />
            </Button>
            <Button
              variant={viewMode === "grid" ? "secondary" : "ghost"}
              size="icon"
              onClick={() => handleViewMode("grid")}
            >
              <LayoutGrid className="h-4 w-4" />
            </Button>
          </div>
        }
      />

      <SearchBar value={searchQuery} onChange={setSearchQuery} />

      {isLoading ? (
        <p className="text-muted-foreground">{t("common.loading")}</p>
      ) : viewMode === "grid" ? (
        filteredList.length === 0 ? (
          <p className="text-sm text-muted-foreground">{t("common.noResults")}</p>
        ) : (
          <div className="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 gap-4">
            {filteredList.map((series) => (
              <AnimeCard
                key={series.series_id}
                series={series}
                onClick={() => setSelected(series)}
              />
            ))}
          </div>
        )
      ) : (
        <DataTable
          columns={columns}
          data={filteredList as unknown as Record<string, unknown>[]}
          keyField="series_id"
          onRowClick={(row) => {
            const rich = (seriesList ?? []).find((s) => s.series_id === row.series_id)
            if (rich) setSelected(rich)
          }}
        />
      )}

      {selected && (
        <AnimeDialog
          series={selected}
          open={!!selected}
          onOpenChange={(open) => {
            if (!open) {
              setSelected(null)
              refetch()
            }
          }}
        />
      )}
    </div>
  )
}
