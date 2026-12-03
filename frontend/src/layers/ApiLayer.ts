import { Effect, Layer, Schema } from "effect"
import * as HttpClient from "@effect/platform/HttpClient"
import * as HttpClientRequest from "@effect/platform/HttpClientRequest"
import { CoreApi } from "@/services/CoreApi"
import type { Webhook, CreateWebhookRequest, UpdateWebhookRequest } from "@/schemas/webhook"
import {
  AggregatedSearchResponseSchema,
  DetailResponseSchema,
} from "@/schemas/search"
import { AnimeWork, Anime, Season, SubtitleGroup, AnimeLink, AnimeRich, AnimeLinkRich, AnimeCoverImage, ConflictingLink, type ChooseLinkVersionResult, SubscriptionSeasonEpisodes } from "@/schemas/anime"
import { FilterRule, FilterPreviewResponse } from "@/schemas/filter"
import { TitleParser, ParserPreviewResponse, ParserWithReparseResponse, DeleteWithReparseResponse } from "@/schemas/parser"
import { Subscription } from "@/schemas/subscription"
import { ServiceModule } from "@/schemas/service-module"
import { RawAnimeItem, DownloadRow, RetryOneResponse, RetryResultResponse, type DownloadOrphansResponse } from "@/schemas/download"
import { DashboardStats } from "@/schemas/dashboard"
import type {
  AiProvider,
  CreateAiProviderRequest,
  TestAiProviderConfigRequest,
  UpdateAiProviderRequest,
  TestAiProviderResult,
  PromptTestResult,
  AiPromptSettings,
  PendingAiResult,
  ConfirmPendingRequest,
  RegenerateRequest,
} from "@/schemas/ai"

const makeCoreApi = Effect.gen(function* () {
  const client = yield* HttpClient.HttpClient

  const fetchJson = <A, I>(
    request: HttpClientRequest.HttpClientRequest,
    schema: Schema.Schema<A, I>,
  ) =>
    client.execute(request).pipe(
      Effect.flatMap((response) => response.json),
      Effect.flatMap(Schema.decodeUnknown(schema)),
      Effect.scoped,
      Effect.orDie,
    )

  const postJson = <A, I>(url: string, body: unknown, schema: Schema.Schema<A, I>) =>
    client
      .execute(
        HttpClientRequest.post(url).pipe(HttpClientRequest.bodyUnsafeJson(body)),
      )
      .pipe(
        Effect.flatMap((response) => response.json),
        Effect.flatMap(Schema.decodeUnknown(schema)),
        Effect.scoped,
        Effect.orDie,
      )

  return CoreApi.of({
    getAnimeWorks: fetchJson(
      HttpClientRequest.get("/api/core/anime-works"),
      Schema.Struct({ animes: Schema.Array(AnimeWork) }),
    ).pipe(Effect.map((r) => r.animes)),

    createAnimeWork: (title) => postJson("/api/core/anime-works", { title }, AnimeWork),

    deleteAnimeWork: (id) =>
      client
        .execute(HttpClientRequest.del(`/api/core/anime-works/${id}`))
        .pipe(Effect.asVoid, Effect.scoped, Effect.orDie),

    renameAnimeWork: (id, title) =>
      client
        .execute(
          HttpClientRequest.put(`/api/core/anime-works/${id}`).pipe(
            HttpClientRequest.bodyUnsafeJson({ title }),
          ),
        )
        .pipe(
          Effect.flatMap((response) => response.json),
          Effect.flatMap(Schema.decodeUnknown(AnimeWork)),
          Effect.scoped,
          Effect.orDie,
        ),

    getSubscriptions: fetchJson(
      HttpClientRequest.get("/api/core/subscriptions"),
      Schema.Struct({ subscriptions: Schema.Array(Subscription) }),
    ).pipe(Effect.map((r) => r.subscriptions)),

    getFilterRules: (targetType, targetId) => {
      const qs = new URLSearchParams()
      if (targetType) qs.set("target_type", targetType)
      if (targetId != null) qs.set("target_id", String(targetId))
      const q = qs.toString()
      return fetchJson(
        HttpClientRequest.get(`/api/core/filters${q ? `?${q}` : ""}`),
        Schema.Struct({ rules: Schema.Array(FilterRule) }),
      ).pipe(Effect.map((r) => r.rules))
    },

    createFilterRule: (req) =>
      postJson("/api/core/filters", req, Schema.Any).pipe(
        Effect.map((r) => r as typeof FilterRule.Type),
      ),

    deleteFilterRule: (ruleId) =>
      client
        .execute(HttpClientRequest.del(`/api/core/filters/${ruleId}`))
        .pipe(Effect.asVoid, Effect.scoped, Effect.orDie),

    previewFilter: (req) =>
      postJson("/api/core/filters/preview", req, FilterPreviewResponse),

    getParsers: (params) => {
      const qs = new URLSearchParams()
      if (params?.created_from_type) qs.set("created_from_type", params.created_from_type)
      if (params?.created_from_id != null) qs.set("created_from_id", String(params.created_from_id))
      const query = qs.toString()
      return fetchJson(
        HttpClientRequest.get(`/api/core/parsers${query ? `?${query}` : ""}`),
        Schema.Array(TitleParser),
      )
    },

    createParser: (req) =>
      postJson("/api/core/parsers", req, ParserWithReparseResponse),

    updateParser: (id, req) =>
      client
        .execute(
          HttpClientRequest.put(`/api/core/parsers/${id}`).pipe(
            HttpClientRequest.bodyUnsafeJson(req),
          ),
        )
        .pipe(
          Effect.flatMap((response) => response.json),
          Effect.flatMap(Schema.decodeUnknown(ParserWithReparseResponse)),
          Effect.scoped,
          Effect.orDie,
        ),

    deleteParser: (id) =>
      client
        .execute(HttpClientRequest.del(`/api/core/parsers/${id}`))
        .pipe(
          Effect.flatMap((response) => response.json),
          Effect.flatMap(Schema.decodeUnknown(DeleteWithReparseResponse)),
          Effect.scoped,
          Effect.orDie,
        ),

    previewParser: (req) =>
      postJson("/api/core/parsers/preview", req, ParserPreviewResponse),

    getRawItems: (params) => {
      const qs = new URLSearchParams()
      if (params.status) qs.set("status", params.status)
      if (params.subscription_id != null)
        qs.set("subscription_id", String(params.subscription_id))
      if (params.limit != null) qs.set("limit", String(params.limit))
      if (params.offset != null) qs.set("offset", String(params.offset))
      if (params.search) qs.set("search", params.search)
      return fetchJson(
        HttpClientRequest.get(`/api/core/raw-items?${qs.toString()}`),
        Schema.Array(RawAnimeItem),
      )
    },

    getDownloads: (params) => {
      const qs = new URLSearchParams()
      if (params.status) qs.set("status", params.status)
      if (params.limit != null) qs.set("limit", String(params.limit))
      if (params.offset != null) qs.set("offset", String(params.offset))
      return fetchJson(
        HttpClientRequest.get(`/api/core/downloads?${qs.toString()}`),
        Schema.Array(DownloadRow),
      )
    },

    retryDownload: (downloadId) =>
      postJson(`/api/core/downloads/${downloadId}/retry`, {}, RetryOneResponse),

    retryBulkDownloads: (req) =>
      postJson("/api/core/downloads/retry", req, RetryResultResponse),

    getHealth: fetchJson(
      HttpClientRequest.get("/api/core/health"),
      Schema.Struct({ status: Schema.String, service: Schema.String }),
    ),

    getSubtitleGroups: fetchJson(
      HttpClientRequest.get("/api/core/subtitle-groups"),
      Schema.Struct({ groups: Schema.Array(SubtitleGroup) }),
    ).pipe(Effect.map((r) => r.groups)),

    createSubtitleGroup: (name) =>
      postJson("/api/core/subtitle-groups", { group_name: name }, SubtitleGroup),

    deleteSubtitleGroup: (groupId) =>
      client
        .execute(HttpClientRequest.del(`/api/core/subtitle-groups/${groupId}`))
        .pipe(Effect.asVoid, Effect.scoped, Effect.orDie),

    getAnime: (animeWorkId) =>
      fetchJson(
        HttpClientRequest.get(`/api/core/anime-works/${animeWorkId}/anime`),
        Schema.Struct({ series: Schema.Array(Anime) }),
      ).pipe(Effect.map((r) => r.series)),

    getOneAnime: (animeId) =>
      fetchJson(
        HttpClientRequest.get(`/api/core/anime/${animeId}`),
        Anime,
      ),

    createAnime: (req) =>
      postJson("/api/core/anime", req, Anime),

    getSeasons: fetchJson(
      HttpClientRequest.get("/api/core/seasons"),
      Schema.Struct({ seasons: Schema.Array(Season) }),
    ).pipe(Effect.map((r) => r.seasons)),

    createSeason: (req) =>
      postJson("/api/core/seasons", req, Season),

    getAnimeLinks: (animeId) =>
      fetchJson(
        HttpClientRequest.get(`/api/core/links/${animeId}`),
        Schema.Struct({ links: Schema.Array(AnimeLink) }),
      ).pipe(Effect.map((r) => r.links)),

    getAllAnime: (params) => {
      const qs = new URLSearchParams()
      if (params?.excludeEmpty) qs.set("exclude_empty", "true")
      const query = qs.toString()
      return fetchJson(
        HttpClientRequest.get(`/api/core/anime${query ? `?${query}` : ""}`),
        Schema.Struct({ series: Schema.Array(AnimeRich) }),
      ).pipe(Effect.map((r) => r.series))
    },

    getDashboardStats: fetchJson(
      HttpClientRequest.get("/api/core/dashboard/stats"),
      DashboardStats,
    ),

    getAnimeLinksRich: (animeId) =>
      fetchJson(
        HttpClientRequest.get(`/api/core/links/${animeId}`),
        Schema.Struct({ links: Schema.Array(AnimeLinkRich) }),
      ).pipe(Effect.map((r) => r.links)),

    getSubscriptionEpisodes: (subscriptionId) =>
      fetchJson(
        HttpClientRequest.get(`/api/core/subscriptions/${subscriptionId}/episodes`),
        Schema.Struct({ seasons: Schema.Array(SubscriptionSeasonEpisodes) }),
      ).pipe(Effect.map((r) => r.seasons)),

    chooseLinkVersion: (linkId) =>
      client
        .execute(HttpClientRequest.post(`/api/core/links/${linkId}/choose`))
        .pipe(
          Effect.flatMap((r) =>
            r.status >= 400
              ? Effect.flatMap(r.json, (body) =>
                  Effect.fail(
                    new Error((body as { message?: string }).message ?? `HTTP ${r.status}`),
                  ),
                )
              : r.json,
          ),
          Effect.map((r) => r as ChooseLinkVersionResult),
          Effect.scoped,
          Effect.orDie,
        ),

    updateAnime: (animeId, req) =>
      client
        .execute(
          HttpClientRequest.put(`/api/core/anime/${animeId}`).pipe(
            HttpClientRequest.bodyUnsafeJson(req),
          ),
        )
        .pipe(
          Effect.flatMap((response) => response.json),
          Effect.flatMap(Schema.decodeUnknown(Anime)),
          Effect.scoped,
          Effect.orDie,
        ),

    getRawItem: (itemId) =>
      fetchJson(
        HttpClientRequest.get(`/api/core/raw-items/${itemId}`),
        RawAnimeItem,
      ),

    getDownloaderModules: fetchJson(
      HttpClientRequest.get("/api/core/services/downloader-modules"),
      Schema.Struct({ modules: Schema.Array(ServiceModule) }),
    ).pipe(Effect.map((r) => r.modules)),

    getFetcherModules: fetchJson(
      HttpClientRequest.get("/api/core/fetcher-modules"),
      Schema.Struct({ modules: Schema.Array(ServiceModule) }),
    ).pipe(Effect.map((r) => r.modules)),

    updateServiceModule: (id, req) =>
      client
        .execute(
          HttpClientRequest.patch(`/api/core/services/${id}/update`).pipe(
            HttpClientRequest.bodyUnsafeJson(req),
          ),
        )
        .pipe(
          Effect.flatMap((r) => r.json),
          Effect.flatMap(Schema.decodeUnknown(ServiceModule)),
          Effect.scoped,
          Effect.orDie,
        ),

    createSubscription: (req) =>
      postJson("/api/core/subscriptions", req, Subscription),

    updateSubscription: (id, req) =>
      client
        .execute(
          HttpClientRequest.patch(`/api/core/subscriptions/${id}`).pipe(
            HttpClientRequest.bodyUnsafeJson(req),
          ),
        )
        .pipe(
          Effect.flatMap((r) => r.json),
          Effect.flatMap(Schema.decodeUnknown(Subscription)),
          Effect.scoped,
          Effect.orDie,
        ),

    deleteSubscription: (id, purge) =>
      client
        .execute(HttpClientRequest.del(`/api/core/subscriptions/${id}${purge ? '?purge=true' : ''}`))
        .pipe(Effect.asVoid, Effect.scoped, Effect.orDie),

    triggerFetch: (subscriptionId) =>
      client
        .execute(HttpClientRequest.post(`/api/core/subscriptions/${subscriptionId}/fetch`))
        .pipe(Effect.asVoid, Effect.scoped, Effect.orDie),

    detectConflicts: (subscriptionId) =>
      client
        .execute(HttpClientRequest.post(`/api/core/subscriptions/${subscriptionId}/detect-conflicts`))
        .pipe(Effect.asVoid, Effect.scoped, Effect.orDie),

    getRawItemsCount: (subscriptionId, status) =>
      fetchJson(
        HttpClientRequest.get(
          `/api/core/raw-items/count?subscription_id=${subscriptionId}&status=${status}`,
        ),
        Schema.Struct({ count: Schema.Number }),
      ).pipe(Effect.map((r) => r.count)),

    getAnimeCoverImages: (animeWorkId) =>
      fetchJson(
        HttpClientRequest.get(`/api/core/anime-works/${animeWorkId}/covers`),
        Schema.Array(AnimeCoverImage),
      ),

    setDefaultCoverImage: (animeWorkId, coverId) =>
      client
        .execute(
          HttpClientRequest.post(`/api/core/anime-works/${animeWorkId}/covers/${coverId}/set-default`).pipe(
            HttpClientRequest.bodyUnsafeJson({}),
          ),
        )
        .pipe(Effect.asVoid, Effect.scoped, Effect.orDie),

    getConflictingLinks: fetchJson(
      HttpClientRequest.get("/api/core/links/conflicts"),
      Schema.Struct({ conflicts: Schema.Array(ConflictingLink) }),
    ).pipe(Effect.map((r) => r.conflicts)),

    getAnimeWorksFiltered: (params) => {
      const url = params?.hasLinks
        ? "/api/core/anime-works?has_links=true"
        : "/api/core/anime-works"
      return fetchJson(
        HttpClientRequest.get(url),
        Schema.Struct({ animes: Schema.Array(AnimeWork) }),
      ).pipe(Effect.map((r) => r.animes))
    },

    search: (query) => {
      const qs = new URLSearchParams()
      qs.set("q", query)
      return fetchJson(
        HttpClientRequest.get(`/api/core/search?${qs.toString()}`),
        AggregatedSearchResponseSchema,
      )
    },

    getDetail: (detail_key, source) =>
      fetchJson(
        HttpClientRequest.post("/api/core/detail").pipe(
          HttpClientRequest.bodyUnsafeJson({ detail_key, source }),
        ),
        DetailResponseSchema,
      ),

    // AI Providers（多 provider + fallback chain）
    listAiProviders: client
      .execute(HttpClientRequest.get("/api/core/ai-providers"))
      .pipe(
        Effect.flatMap((r) => r.json),
        Effect.map((r) => r as readonly AiProvider[]),
        Effect.scoped,
        Effect.orDie,
      ),

    createAiProvider: (req: CreateAiProviderRequest) =>
      client
        .execute(
          HttpClientRequest.post("/api/core/ai-providers").pipe(
            HttpClientRequest.bodyUnsafeJson(req),
          ),
        )
        .pipe(
          Effect.flatMap((r) => r.json),
          Effect.map((r) => r as AiProvider),
          Effect.scoped,
          Effect.orDie,
        ),

    updateAiProvider: (id: number, req: UpdateAiProviderRequest) =>
      client
        .execute(
          HttpClientRequest.put(`/api/core/ai-providers/${id}`).pipe(
            HttpClientRequest.bodyUnsafeJson(req),
          ),
        )
        .pipe(
          Effect.flatMap((r) => r.json),
          Effect.map((r) => r as AiProvider),
          Effect.scoped,
          Effect.orDie,
        ),

    deleteAiProvider: (id: number) =>
      client
        .execute(HttpClientRequest.del(`/api/core/ai-providers/${id}`))
        .pipe(Effect.asVoid, Effect.scoped, Effect.orDie),

    reorderAiProviders: (ordered_ids: readonly number[]) =>
      client
        .execute(
          HttpClientRequest.post("/api/core/ai-providers/reorder").pipe(
            HttpClientRequest.bodyUnsafeJson({ ordered_ids }),
          ),
        )
        .pipe(Effect.asVoid, Effect.scoped, Effect.orDie),

    testAiProvider: (id: number) =>
      client
        .execute(
          HttpClientRequest.post(`/api/core/ai-providers/${id}/test`).pipe(
            HttpClientRequest.bodyUnsafeJson({}),
          ),
        )
        .pipe(
          Effect.flatMap((r) => r.json),
          Effect.map((r) => r as TestAiProviderResult),
          Effect.scoped,
          Effect.orDie,
        ),

    testAiProviderConfig: (req: TestAiProviderConfigRequest) =>
      client
        .execute(
          HttpClientRequest.post("/api/core/ai-providers/test").pipe(
            HttpClientRequest.bodyUnsafeJson(req),
          ),
        )
        .pipe(
          Effect.flatMap((r) => r.json),
          Effect.map((r) => r as TestAiProviderResult),
          Effect.scoped,
          Effect.orDie,
        ),

    duplicateAiProvider: (id) =>
      client
        .execute(
          HttpClientRequest.post(`/api/core/ai-providers/${id}/duplicate`).pipe(
            HttpClientRequest.bodyUnsafeJson({}),
          ),
        )
        .pipe(
          Effect.flatMap((r) => r.json),
          Effect.map((r) => r as AiProvider),
          Effect.scoped,
          Effect.orDie,
        ),

    listAiProviderModels: (req) =>
      client
        .execute(
          HttpClientRequest.post("/api/core/ai-providers/models").pipe(
            HttpClientRequest.bodyUnsafeJson(req),
          ),
        )
        .pipe(
          // 失敗時後端回傳說明文字（例如 provider 的錯誤），原樣帶給畫面
          Effect.flatMap((r) =>
            r.status >= 400
              ? Effect.flatMap(r.text, (text) =>
                  Effect.fail(new Error(text || `HTTP ${r.status}`)),
                )
              : r.json,
          ),
          Effect.map((r) => (r as { models: string[] }).models),
          Effect.scoped,
          Effect.orDie,
        ),

    testAiProviderPrompt: (req) =>
      client
        .execute(
          HttpClientRequest.post("/api/core/ai-providers/test-prompt").pipe(
            HttpClientRequest.bodyUnsafeJson(req),
          ),
        )
        .pipe(
          // 取樣失敗（例如訂閱沒有標題）時後端回傳說明文字
          Effect.flatMap((r) =>
            r.status >= 400
              ? Effect.flatMap(r.text, (text) =>
                  Effect.fail(new Error(text || `HTTP ${r.status}`)),
                )
              : r.json,
          ),
          Effect.map((r) => r as PromptTestResult),
          Effect.scoped,
          Effect.orDie,
        ),

    downloadOrphans: (req) =>
      client
        .execute(
          HttpClientRequest.post("/api/core/admin/download-orphans").pipe(
            HttpClientRequest.bodyUnsafeJson(req),
          ),
        )
        .pipe(
          // 掃描失敗（例如 downloader 連不上）時後端回傳 { error, message }
          Effect.flatMap((r) =>
            r.status >= 400
              ? Effect.flatMap(r.json, (body) =>
                  Effect.fail(
                    new Error((body as { message?: string }).message ?? `HTTP ${r.status}`),
                  ),
                )
              : r.json,
          ),
          Effect.map((r) => r as DownloadOrphansResponse),
          Effect.scoped,
          Effect.orDie,
        ),

    getAiPromptSettings: client
      .execute(HttpClientRequest.get("/api/core/ai-prompt-settings"))
      .pipe(
        Effect.flatMap((r) => r.json),
        Effect.map((r) => r as AiPromptSettings),
        Effect.scoped,
        Effect.orDie,
      ),

    updateAiPromptSettings: (req) =>
      client
        .execute(
          HttpClientRequest.put("/api/core/ai-prompt-settings").pipe(
            HttpClientRequest.bodyUnsafeJson(req),
          ),
        )
        .pipe(Effect.asVoid, Effect.scoped, Effect.orDie),

    revertParserPrompt: client
      .execute(
        HttpClientRequest.post("/api/core/ai-prompt-settings/revert-parser").pipe(
          HttpClientRequest.bodyUnsafeJson({}),
        ),
      )
      .pipe(
        Effect.flatMap((r) => r.json),
        Effect.map((r) => r as { value: string }),
        Effect.scoped,
        Effect.orDie,
      ),

    revertFilterPrompt: client
      .execute(
        HttpClientRequest.post("/api/core/ai-prompt-settings/revert-filter").pipe(
          HttpClientRequest.bodyUnsafeJson({}),
        ),
      )
      .pipe(
        Effect.flatMap((r) => r.json),
        Effect.map((r) => r as { value: string }),
        Effect.scoped,
        Effect.orDie,
      ),

    // 待確認管理
    getPendingAiResults: (params) => {
      const qs = new URLSearchParams()
      if (params?.result_type) qs.set("result_type", params.result_type)
      if (params?.status) qs.set("status", params.status)
      if (params?.subscription_id != null) qs.set("subscription_id", String(params.subscription_id))
      const q = qs.toString()
      return client
        .execute(HttpClientRequest.get(`/api/core/pending-ai-results${q ? `?${q}` : ""}`))
        .pipe(
          Effect.flatMap((r) => r.json),
          Effect.map((r) => r as readonly PendingAiResult[]),
          Effect.scoped,
          Effect.orDie,
        )
    },

    getPendingAiResult: (id) =>
      client
        .execute(HttpClientRequest.get(`/api/core/pending-ai-results/${id}`))
        .pipe(
          Effect.flatMap((r) => r.json),
          Effect.map((r) => r as PendingAiResult),
          Effect.scoped,
          Effect.orDie,
        ),

    updatePendingAiResult: (id, req) =>
      client
        .execute(
          HttpClientRequest.put(`/api/core/pending-ai-results/${id}`).pipe(
            HttpClientRequest.bodyUnsafeJson(req),
          ),
        )
        .pipe(
          Effect.flatMap((r) => r.json),
          Effect.map((r) => r as PendingAiResult),
          Effect.scoped,
          Effect.orDie,
        ),

    confirmPendingAiResult: (id, req: ConfirmPendingRequest) =>
      client
        .execute(
          HttpClientRequest.post(`/api/core/pending-ai-results/${id}/confirm`).pipe(
            HttpClientRequest.bodyUnsafeJson(req),
          ),
        )
        .pipe(Effect.asVoid, Effect.scoped, Effect.orDie),

    rejectPendingAiResult: (id) =>
      client
        .execute(
          HttpClientRequest.post(`/api/core/pending-ai-results/${id}/reject`).pipe(
            HttpClientRequest.bodyUnsafeJson({}),
          ),
        )
        .pipe(Effect.asVoid, Effect.scoped, Effect.orDie),

    regeneratePendingAiResult: (id, req: RegenerateRequest) =>
      client
        .execute(
          HttpClientRequest.post(`/api/core/pending-ai-results/${id}/regenerate`).pipe(
            HttpClientRequest.bodyUnsafeJson(req),
          ),
        )
        .pipe(
          Effect.flatMap((r) => r.json),
          Effect.map((r) => r as PendingAiResult),
          Effect.scoped,
          Effect.orDie,
        ),

    // Webhook
    getWebhooks: client
      .execute(HttpClientRequest.get("/api/core/webhooks"))
      .pipe(
        Effect.flatMap((r) => r.json),
        Effect.map((r) => r as readonly Webhook[]),
        Effect.scoped,
        Effect.orDie,
      ),

    createWebhook: (req: CreateWebhookRequest) =>
      client
        .execute(
          HttpClientRequest.post("/api/core/webhooks").pipe(
            HttpClientRequest.bodyUnsafeJson(req),
          ),
        )
        .pipe(
          Effect.flatMap((r) => r.json),
          Effect.map((r) => r as Webhook),
          Effect.scoped,
          Effect.orDie,
        ),

    updateWebhook: (id: number, req: UpdateWebhookRequest) =>
      client
        .execute(
          HttpClientRequest.put(`/api/core/webhooks/${id}`).pipe(
            HttpClientRequest.bodyUnsafeJson(req),
          ),
        )
        .pipe(
          Effect.flatMap((r) => r.json),
          Effect.map((r) => r as Webhook),
          Effect.scoped,
          Effect.orDie,
        ),

    deleteWebhook: (id: number) =>
      client
        .execute(HttpClientRequest.del(`/api/core/webhooks/${id}`))
        .pipe(Effect.asVoid, Effect.scoped, Effect.orDie),

    testWebhook: (req) =>
      client
        .execute(
          HttpClientRequest.post("/api/core/webhooks/test").pipe(
            HttpClientRequest.bodyUnsafeJson(req),
          ),
        )
        .pipe(
          Effect.flatMap((r) => r.json),
          Effect.map((r) => r as { ok: boolean; status_code?: number; error?: string; rendered_payload: string }),
          Effect.scoped,
          Effect.orDie,
        ),

  })
})

export const CoreApiLive = Layer.effect(CoreApi, makeCoreApi)
