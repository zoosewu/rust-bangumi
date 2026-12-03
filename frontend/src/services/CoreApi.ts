import { Effect, Context } from "effect"
import type { Webhook, CreateWebhookRequest, UpdateWebhookRequest } from "@/schemas/webhook"
import type { AggregatedSearchResponse, DetailResponse } from "@/schemas/search"
import type { AnimeWork, Anime, Season, SubtitleGroup, AnimeLink, AnimeRich, AnimeLinkRich, AnimeCoverImage, ConflictingLink, ChooseLinkVersionResult, SubscriptionSeasonEpisodes } from "@/schemas/anime"
import type { FilterRule, FilterPreviewResponse } from "@/schemas/filter"
import type { TitleParser, ParserPreviewResponse, ParserWithReparseResponse, DeleteWithReparseResponse } from "@/schemas/parser"
import type { Subscription, OverlapPolicy } from "@/schemas/subscription"
import type { ServiceModule } from "@/schemas/service-module"
import type { RawAnimeItem, DownloadRow, RetryOneResponse, RetryResultResponse, RetryBulkRequest, DownloadOrphansResponse } from "@/schemas/download"
import type { DashboardStats } from "@/schemas/dashboard"
import type {
  AiProvider,
  CreateAiProviderRequest,
  UpdateAiProviderRequest,
  TestAiProviderResult,
  ListAiModelsRequest,
  PromptTestRequest,
  PromptTestResult,
  AiPromptSettings,
  PendingAiResult,
  ConfirmPendingRequest,
  RegenerateRequest,
} from "@/schemas/ai"

export class CoreApi extends Context.Tag("CoreApi")<
  CoreApi,
  {
    readonly getAnimeWorks: Effect.Effect<readonly AnimeWork[]>
    readonly createAnimeWork: (title: string) => Effect.Effect<AnimeWork>
    readonly deleteAnimeWork: (id: number) => Effect.Effect<void>
    readonly renameAnimeWork: (id: number, title: string) => Effect.Effect<AnimeWork>
    readonly getSubscriptions: Effect.Effect<readonly Subscription[]>
    readonly getFilterRules: (targetType?: string, targetId?: number) => Effect.Effect<readonly FilterRule[]>
    readonly createFilterRule: (req: {
      target_type: string
      target_id?: number
      rule_order: number
      is_positive: boolean
      regex_pattern: string
    }) => Effect.Effect<FilterRule>
    readonly deleteFilterRule: (ruleId: number) => Effect.Effect<void>
    readonly previewFilter: (req: {
      target_type: string
      target_id?: number | null
      regex_pattern: string
      is_positive: boolean
      exclude_filter_id?: number
    }) => Effect.Effect<FilterPreviewResponse>
    readonly getParsers: (params?: {
      created_from_type?: string
      created_from_id?: number
    }) => Effect.Effect<readonly TitleParser[]>
    readonly createParser: (req: Record<string, unknown>) => Effect.Effect<ParserWithReparseResponse>
    readonly updateParser: (id: number, req: Record<string, unknown>) => Effect.Effect<ParserWithReparseResponse>
    readonly deleteParser: (id: number) => Effect.Effect<DeleteWithReparseResponse>
    readonly previewParser: (req: Record<string, unknown>) => Effect.Effect<ParserPreviewResponse>
    readonly getRawItems: (params: {
      status?: string
      subscription_id?: number
      limit?: number
      offset?: number
      search?: string
    }) => Effect.Effect<readonly RawAnimeItem[]>
    readonly getDownloads: (params: {
      status?: string
      limit?: number
      offset?: number
    }) => Effect.Effect<readonly DownloadRow[]>
    readonly retryDownload: (downloadId: number) => Effect.Effect<RetryOneResponse>
    readonly retryBulkDownloads: (req: RetryBulkRequest) => Effect.Effect<RetryResultResponse>
    readonly getHealth: Effect.Effect<{ status: string; service: string }>
    readonly getSubtitleGroups: Effect.Effect<readonly SubtitleGroup[]>
    readonly createSubtitleGroup: (name: string) => Effect.Effect<SubtitleGroup>
    readonly deleteSubtitleGroup: (groupId: number) => Effect.Effect<void>
    readonly getAnime: (animeWorkId: number) => Effect.Effect<readonly Anime[]>
    readonly getOneAnime: (animeId: number) => Effect.Effect<Anime>
    readonly createAnime: (req: {
      anime_id: number; series_no: number; season_id: number;
      description?: string; aired_date?: string; end_date?: string;
    }) => Effect.Effect<Anime>
    readonly getSeasons: Effect.Effect<readonly Season[]>
    readonly createSeason: (req: { year: number; season: string }) => Effect.Effect<Season>
    readonly getAnimeLinks: (animeId: number) => Effect.Effect<readonly AnimeLink[]>
    readonly getAllAnime: (params?: { excludeEmpty?: boolean }) => Effect.Effect<readonly AnimeRich[]>
    readonly getDashboardStats: Effect.Effect<DashboardStats>
    readonly getAnimeLinksRich: (animeId: number) => Effect.Effect<readonly AnimeLinkRich[]>
    /** 訂閱提供的季與集數 */
    readonly getSubscriptionEpisodes: (subscriptionId: number) => Effect.Effect<readonly SubscriptionSeasonEpisodes[]>
    /** 這一集改用指定的版本（不受過濾規則影響，同集其他版本不採用） */
    readonly chooseLinkVersion: (linkId: number) => Effect.Effect<ChooseLinkVersionResult>
    readonly updateAnime: (animeId: number, req: {
      season_id?: number | null
      description?: string | null
      aired_date?: string | null
      end_date?: string | null
    }) => Effect.Effect<Anime>
    readonly getRawItem: (itemId: number) => Effect.Effect<RawAnimeItem>
    readonly getDownloaderModules: Effect.Effect<readonly ServiceModule[]>
    readonly getFetcherModules: Effect.Effect<readonly ServiceModule[]>
    readonly updateServiceModule: (id: number, req: { priority?: number; is_enabled?: boolean }) => Effect.Effect<ServiceModule>
    readonly createSubscription: (req: {
      source_url: string
      name?: string
      fetch_interval_minutes?: number
      preferred_downloader_id?: number | null
      fetcher_id?: number
      overlap_policy?: OverlapPolicy
    }) => Effect.Effect<Subscription>
    readonly updateSubscription: (id: number, req: { name?: string; fetch_interval_minutes?: number; is_active?: boolean; preferred_downloader_id?: number | null; overlap_policy?: OverlapPolicy }) => Effect.Effect<Subscription>
    readonly deleteSubscription: (id: number, purge?: boolean) => Effect.Effect<void>
    readonly triggerFetch: (subscriptionId: number) => Effect.Effect<void>
    readonly detectConflicts: (subscriptionId: number) => Effect.Effect<void>
    readonly getRawItemsCount: (subscriptionId: number, status: string) => Effect.Effect<number>
    readonly getAnimeCoverImages: (
      animeWorkId: number,
    ) => Effect.Effect<readonly AnimeCoverImage[]>
    readonly setDefaultCoverImage: (
      animeWorkId: number,
      coverId: number,
    ) => Effect.Effect<void>
    readonly getConflictingLinks: Effect.Effect<readonly ConflictingLink[]>
    readonly getAnimeWorksFiltered: (params?: { hasLinks?: boolean }) => Effect.Effect<readonly AnimeWork[]>
    readonly search: (query: string) => Effect.Effect<AggregatedSearchResponse>
    readonly getDetail: (detail_key: string, source: string) => Effect.Effect<DetailResponse>
    // AI Providers（多 provider + fallback chain）
    readonly listAiProviders: Effect.Effect<readonly AiProvider[]>
    readonly createAiProvider: (req: CreateAiProviderRequest) => Effect.Effect<AiProvider>
    readonly updateAiProvider: (id: number, req: UpdateAiProviderRequest) => Effect.Effect<AiProvider>
    readonly deleteAiProvider: (id: number) => Effect.Effect<void>
    readonly reorderAiProviders: (ordered_ids: readonly number[]) => Effect.Effect<void>
    readonly testAiProvider: (id: number) => Effect.Effect<TestAiProviderResult>
    readonly testAiProviderConfig: (req: CreateAiProviderRequest) => Effect.Effect<TestAiProviderResult>
    readonly duplicateAiProvider: (id: number) => Effect.Effect<AiProvider>
    readonly listAiProviderModels: (req: ListAiModelsRequest) => Effect.Effect<readonly string[]>
    readonly testAiProviderPrompt: (req: PromptTestRequest) => Effect.Effect<PromptTestResult>
    /** apply=false 只列出下載目錄的孤兒項目；apply=true 刪除 names（沒給時全部） */
    readonly downloadOrphans: (req: { apply: boolean; names?: string[] }) => Effect.Effect<DownloadOrphansResponse>
    readonly getAiPromptSettings: Effect.Effect<AiPromptSettings>
    readonly updateAiPromptSettings: (req: Partial<Omit<AiPromptSettings, "id" | "created_at" | "updated_at">>) => Effect.Effect<void>
    readonly revertParserPrompt: Effect.Effect<{ value: string }>
    readonly revertFilterPrompt: Effect.Effect<{ value: string }>
    // 待確認管理
    readonly getPendingAiResults: (params?: { result_type?: string; status?: string; subscription_id?: number }) => Effect.Effect<readonly PendingAiResult[]>
    readonly getPendingAiResult: (id: number) => Effect.Effect<PendingAiResult>
    readonly updatePendingAiResult: (id: number, req: {
      generated_data?: Record<string, unknown>
      confirm_level?: string | null
      confirm_target_id?: number | null
    }) => Effect.Effect<PendingAiResult>
    readonly confirmPendingAiResult: (id: number, req: ConfirmPendingRequest) => Effect.Effect<void>
    readonly rejectPendingAiResult: (id: number) => Effect.Effect<void>
    readonly regeneratePendingAiResult: (id: number, req: RegenerateRequest) => Effect.Effect<PendingAiResult>
    // Webhook
    readonly getWebhooks: Effect.Effect<readonly Webhook[]>
    readonly createWebhook: (req: CreateWebhookRequest) => Effect.Effect<Webhook>
    readonly updateWebhook: (id: number, req: UpdateWebhookRequest) => Effect.Effect<Webhook>
    readonly deleteWebhook: (id: number) => Effect.Effect<void>
    readonly testWebhook: (req: { url: string; payload_template: string; alert_template?: string }) => Effect.Effect<{ ok: boolean; status_code?: number; error?: string; rendered_payload: string }>
  }
>() {}
