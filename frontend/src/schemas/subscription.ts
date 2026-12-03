import { Schema } from "effect"

/** 重疊集數：先開始先贏 / 取代 / 每集問我 */
export const OVERLAP_POLICIES = ["first_started", "replace", "ask"] as const
export type OverlapPolicy = (typeof OVERLAP_POLICIES)[number]

export const Subscription = Schema.Struct({
  subscription_id: Schema.Number,
  fetcher_id: Schema.Number,
  source_url: Schema.String,
  name: Schema.NullOr(Schema.String),
  description: Schema.NullOr(Schema.String),
  last_fetched_at: Schema.NullOr(Schema.String),
  next_fetch_at: Schema.NullOr(Schema.String),
  fetch_interval_minutes: Schema.Number,
  is_active: Schema.Boolean,
  preferred_downloader_id: Schema.NullOr(Schema.Number),
  overlap_policy: Schema.Literal(...OVERLAP_POLICIES),
  created_at: Schema.String,
  updated_at: Schema.String,
})
export type Subscription = typeof Subscription.Type
