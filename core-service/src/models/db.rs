use chrono::{NaiveDate, NaiveDateTime};
use diesel::prelude::*;
use serde_json::Value as JsonValue;
use std::io::Write;

// ============ FilterTargetType ENUM ============
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    diesel::deserialize::FromSqlRow,
    diesel::expression::AsExpression,
)]
#[diesel(sql_type = crate::schema::sql_types::FilterTargetType)]
pub enum FilterTargetType {
    Global,
    AnimeWork,
    SubtitleGroup,
    Anime,
    Fetcher,
    Subscription,
}

impl diesel::deserialize::FromSql<crate::schema::sql_types::FilterTargetType, diesel::pg::Pg>
    for FilterTargetType
{
    fn from_sql(bytes: diesel::pg::PgValue<'_>) -> diesel::deserialize::Result<Self> {
        match bytes.as_bytes() {
            b"global" => Ok(FilterTargetType::Global),
            b"anime_work" => Ok(FilterTargetType::AnimeWork),
            b"subtitle_group" => Ok(FilterTargetType::SubtitleGroup),
            b"anime" => Ok(FilterTargetType::Anime),
            b"fetcher" => Ok(FilterTargetType::Fetcher),
            b"subscription" => Ok(FilterTargetType::Subscription),
            _ => Err("Unrecognized filter_target_type variant".into()),
        }
    }
}

impl diesel::serialize::ToSql<crate::schema::sql_types::FilterTargetType, diesel::pg::Pg>
    for FilterTargetType
{
    fn to_sql<'b>(
        &'b self,
        out: &mut diesel::serialize::Output<'b, '_, diesel::pg::Pg>,
    ) -> diesel::serialize::Result {
        match *self {
            FilterTargetType::Global => out.write_all(b"global")?,
            FilterTargetType::AnimeWork => out.write_all(b"anime_work")?,
            FilterTargetType::SubtitleGroup => out.write_all(b"subtitle_group")?,
            FilterTargetType::Anime => out.write_all(b"anime")?,
            FilterTargetType::Fetcher => out.write_all(b"fetcher")?,
            FilterTargetType::Subscription => out.write_all(b"subscription")?,
        }
        Ok(diesel::serialize::IsNull::No)
    }
}

impl std::fmt::Display for FilterTargetType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FilterTargetType::Global => write!(f, "global"),
            FilterTargetType::AnimeWork => write!(f, "anime_work"),
            FilterTargetType::SubtitleGroup => write!(f, "subtitle_group"),
            FilterTargetType::Anime => write!(f, "anime"),
            FilterTargetType::Fetcher => write!(f, "fetcher"),
            FilterTargetType::Subscription => write!(f, "subscription"),
        }
    }
}

impl std::str::FromStr for FilterTargetType {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "global" => Ok(FilterTargetType::Global),
            "anime_work" => Ok(FilterTargetType::AnimeWork),
            "subtitle_group" => Ok(FilterTargetType::SubtitleGroup),
            "anime" => Ok(FilterTargetType::Anime),
            "fetcher" => Ok(FilterTargetType::Fetcher),
            "subscription" => Ok(FilterTargetType::Subscription),
            _ => Err(format!("Unknown filter target type: {}", s)),
        }
    }
}

// ============ ModuleType ENUM ============
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    diesel::deserialize::FromSqlRow,
    diesel::expression::AsExpression,
)]
#[diesel(sql_type = crate::schema::sql_types::ModuleType)]
pub enum ModuleTypeEnum {
    Fetcher,
    Downloader,
    Viewer,
    Metadata,
}

impl diesel::deserialize::FromSql<crate::schema::sql_types::ModuleType, diesel::pg::Pg>
    for ModuleTypeEnum
{
    fn from_sql(bytes: diesel::pg::PgValue<'_>) -> diesel::deserialize::Result<Self> {
        match bytes.as_bytes() {
            b"fetcher" => Ok(ModuleTypeEnum::Fetcher),
            b"downloader" => Ok(ModuleTypeEnum::Downloader),
            b"viewer" => Ok(ModuleTypeEnum::Viewer),
            b"metadata" => Ok(ModuleTypeEnum::Metadata),
            _ => Err("Unrecognized enum variant".into()),
        }
    }
}

impl diesel::serialize::ToSql<crate::schema::sql_types::ModuleType, diesel::pg::Pg>
    for ModuleTypeEnum
{
    fn to_sql<'b>(
        &'b self,
        out: &mut diesel::serialize::Output<'b, '_, diesel::pg::Pg>,
    ) -> diesel::serialize::Result {
        match *self {
            ModuleTypeEnum::Fetcher => out.write_all(b"fetcher")?,
            ModuleTypeEnum::Downloader => out.write_all(b"downloader")?,
            ModuleTypeEnum::Viewer => out.write_all(b"viewer")?,
            ModuleTypeEnum::Metadata => out.write_all(b"metadata")?,
        }
        Ok(diesel::serialize::IsNull::No)
    }
}

impl std::fmt::Display for ModuleTypeEnum {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ModuleTypeEnum::Fetcher => write!(f, "fetcher"),
            ModuleTypeEnum::Downloader => write!(f, "downloader"),
            ModuleTypeEnum::Viewer => write!(f, "viewer"),
            ModuleTypeEnum::Metadata => write!(f, "metadata"),
        }
    }
}

impl From<&shared::ServiceType> for ModuleTypeEnum {
    fn from(service_type: &shared::ServiceType) -> Self {
        match service_type {
            shared::ServiceType::Fetcher => ModuleTypeEnum::Fetcher,
            shared::ServiceType::Downloader => ModuleTypeEnum::Downloader,
            shared::ServiceType::Viewer => ModuleTypeEnum::Viewer,
            shared::ServiceType::Metadata => ModuleTypeEnum::Metadata,
        }
    }
}

// ============ Seasons ============
#[derive(Queryable, Selectable, Debug, Clone)]
#[diesel(table_name = super::super::schema::seasons)]
pub struct Season {
    pub season_id: i32,
    pub year: i32,
    pub season: String,
    pub created_at: NaiveDateTime,
}

#[derive(Insertable)]
#[diesel(table_name = super::super::schema::seasons)]
pub struct NewSeason {
    pub year: i32,
    pub season: String,
    pub created_at: NaiveDateTime,
}

// ============ AnimeWorks (formerly Animes) ============
#[derive(Queryable, Selectable, Debug, Clone)]
#[diesel(table_name = super::super::schema::anime_works)]
pub struct AnimeWork {
    pub work_id: i32,
    pub title: String,
    pub created_at: NaiveDateTime,
    pub updated_at: NaiveDateTime,
    /// 系列身分：第一季的 external id（例如 `bgm` / `430699`）
    pub series_namespace: Option<String>,
    pub series_external_id: Option<String>,
    /// 名稱來源：`parser` | `bgm` | `manual`（manual 永不被自動覆寫）
    pub title_source: String,
    pub description: Option<String>,
    pub premiered: Option<NaiveDate>,
    pub is_active: bool,
    pub soft_deleted_at: Option<NaiveDateTime>,
}

#[derive(Insertable)]
#[diesel(table_name = super::super::schema::anime_works)]
pub struct NewAnimeWork {
    pub title: String,
    pub created_at: NaiveDateTime,
    pub updated_at: NaiveDateTime,
}

// ============ Animes (formerly AnimeSeries) ============
#[derive(Queryable, Selectable, Debug, Clone)]
#[diesel(table_name = super::super::schema::animes)]
pub struct Anime {
    pub anime_id: i32,
    pub work_id: i32,
    pub series_no: i32,
    pub season_id: i32,
    pub description: Option<String>,
    pub aired_date: Option<NaiveDate>,
    pub end_date: Option<NaiveDate>,
    pub created_at: NaiveDateTime,
    pub updated_at: NaiveDateTime,
    /// 季名（bgm 中文名，沒有則原名）
    pub title: Option<String>,
    pub original_title: Option<String>,
}

#[derive(Insertable)]
#[diesel(table_name = super::super::schema::animes)]
pub struct NewAnime {
    pub work_id: i32,
    pub series_no: i32,
    pub season_id: i32,
    pub description: Option<String>,
    pub aired_date: Option<NaiveDate>,
    pub end_date: Option<NaiveDate>,
    pub created_at: NaiveDateTime,
    pub updated_at: NaiveDateTime,
}

// ============ SubtitleGroups ============
#[derive(Queryable, Selectable, Debug, Clone)]
#[diesel(table_name = super::super::schema::subtitle_groups)]
pub struct SubtitleGroup {
    pub group_id: i32,
    pub group_name: String,
    pub created_at: NaiveDateTime,
}

#[derive(Insertable)]
#[diesel(table_name = super::super::schema::subtitle_groups)]
pub struct NewSubtitleGroup {
    pub group_name: String,
    pub created_at: NaiveDateTime,
}

// ============ AnimeLinks ============
#[derive(Queryable, Selectable, Debug, Clone)]
#[diesel(table_name = super::super::schema::anime_links)]
pub struct AnimeLink {
    pub link_id: i32,
    pub anime_id: i32,
    pub group_id: i32,
    pub episode_no: i32,
    pub title: Option<String>,
    pub url: String,
    pub source_hash: String,
    pub filtered_flag: bool,
    pub created_at: NaiveDateTime,
    pub raw_item_id: Option<i32>,
    pub download_type: Option<String>,
    pub conflict_flag: bool,
    pub link_status: String,
    /// 使用者手動指定的版本（不受過濾規則影響，同集其他版本不採用）
    pub manual_choice: bool,
}

#[derive(Insertable)]
#[diesel(table_name = super::super::schema::anime_links)]
pub struct NewAnimeLink {
    pub anime_id: i32,
    pub group_id: i32,
    pub episode_no: i32,
    pub title: Option<String>,
    pub url: String,
    pub source_hash: String,
    pub filtered_flag: bool,
    pub created_at: NaiveDateTime,
    pub raw_item_id: Option<i32>,
    pub download_type: Option<String>,
    pub conflict_flag: bool,
    pub link_status: String,
}

// ============ AnimeLinkConflicts ============
#[derive(Queryable, Selectable, Debug, Clone)]
#[diesel(table_name = super::super::schema::anime_link_conflicts)]
pub struct AnimeLinkConflict {
    pub conflict_id: i32,
    pub anime_id: i32,
    pub episode_no: i32,
    pub resolution_status: String,
    pub chosen_link_id: Option<i32>,
    pub created_at: NaiveDateTime,
    pub resolved_at: Option<NaiveDateTime>,
}

#[derive(Insertable)]
#[diesel(table_name = super::super::schema::anime_link_conflicts)]
pub struct NewAnimeLinkConflict {
    pub anime_id: i32,
    pub episode_no: i32,
    pub resolution_status: String,
    pub created_at: NaiveDateTime,
}

// ============ FilterRules ============
#[derive(Queryable, Selectable, Debug, Clone)]
#[diesel(table_name = super::super::schema::filter_rules)]
pub struct FilterRule {
    pub rule_id: i32,
    pub rule_order: i32,
    pub regex_pattern: String,
    pub created_at: NaiveDateTime,
    pub updated_at: NaiveDateTime,
    pub is_positive: bool,
    pub target_type: FilterTargetType,
    pub target_id: Option<i32>,
}

#[derive(Insertable)]
#[diesel(table_name = super::super::schema::filter_rules)]
pub struct NewFilterRule {
    pub rule_order: i32,
    pub regex_pattern: String,
    pub created_at: NaiveDateTime,
    pub updated_at: NaiveDateTime,
    pub is_positive: bool,
    pub target_type: FilterTargetType,
    pub target_id: Option<i32>,
}

// ============ Downloads ============
#[derive(Queryable, Selectable, Debug, Clone)]
#[diesel(table_name = super::super::schema::downloads)]
pub struct Download {
    pub download_id: i32,
    pub link_id: i32,
    pub downloader_type: String,
    pub status: String,
    pub progress: Option<f32>,
    pub downloaded_bytes: Option<i64>,
    pub total_bytes: Option<i64>,
    pub error_message: Option<String>,
    pub created_at: NaiveDateTime,
    pub updated_at: NaiveDateTime,
    pub module_id: Option<i32>,
    pub torrent_hash: Option<String>,
    pub file_path: Option<String>,
    pub sync_retry_count: i32,
    pub video_file: Option<String>,
    pub subtitle_files: Option<String>,
}

#[derive(Insertable)]
#[diesel(table_name = super::super::schema::downloads)]
pub struct NewDownload {
    pub link_id: i32,
    pub downloader_type: String,
    pub status: String,
    pub error_message: Option<String>,
    pub created_at: NaiveDateTime,
    pub updated_at: NaiveDateTime,
    pub module_id: Option<i32>,
    pub torrent_hash: Option<String>,
}

// ============ DownloaderCapabilities ============
#[derive(Queryable, Selectable, Insertable, Debug, Clone)]
#[diesel(table_name = crate::schema::downloader_capabilities)]
pub struct DownloaderCapability {
    pub module_id: i32,
    pub download_type: String,
}

// ============ CronLogs ============
#[derive(Queryable, Selectable, Debug, Clone)]
#[diesel(table_name = super::super::schema::cron_logs)]
pub struct CronLog {
    pub log_id: i32,
    pub fetcher_type: String,
    pub status: String,
    pub error_message: Option<String>,
    pub attempt_count: i32,
    pub executed_at: NaiveDateTime,
}

#[derive(Insertable)]
#[diesel(table_name = super::super::schema::cron_logs)]
pub struct NewCronLog {
    pub fetcher_type: String,
    pub status: String,
    pub error_message: Option<String>,
    pub attempt_count: i32,
    pub executed_at: NaiveDateTime,
}

// ============ ServiceModules ============
#[derive(Queryable, Selectable, Debug, Clone)]
#[diesel(table_name = crate::schema::service_modules)]
pub struct ServiceModule {
    pub module_id: i32,
    pub module_type: ModuleTypeEnum,
    pub name: String,
    pub version: String,
    pub description: Option<String>,
    pub is_enabled: bool,
    pub config_schema: Option<String>,
    pub priority: i32,
    pub base_url: String,
    pub created_at: NaiveDateTime,
    pub updated_at: NaiveDateTime,
}

#[derive(Insertable)]
#[diesel(table_name = crate::schema::service_modules)]
pub struct NewServiceModule {
    pub module_type: ModuleTypeEnum,
    pub name: String,
    pub version: String,
    pub description: Option<String>,
    pub is_enabled: bool,
    pub config_schema: Option<String>,
    pub priority: i32,
    pub base_url: String,
    pub created_at: NaiveDateTime,
    pub updated_at: NaiveDateTime,
}

// ============ Subscriptions (formerly RssSubscriptions) ============
#[derive(Queryable, Selectable, Debug, Clone, serde::Serialize, serde::Deserialize)]
#[diesel(table_name = super::super::schema::subscriptions)]
pub struct Subscription {
    pub subscription_id: i32,
    pub fetcher_id: i32,
    pub source_url: String,
    pub name: Option<String>,
    pub description: Option<String>,
    #[serde(serialize_with = "crate::serde_utils::naive_datetime_utc_opt::serialize")]
    pub last_fetched_at: Option<NaiveDateTime>,
    #[serde(serialize_with = "crate::serde_utils::naive_datetime_utc_opt::serialize")]
    pub next_fetch_at: Option<NaiveDateTime>,
    pub fetch_interval_minutes: i32,
    pub is_active: bool,
    pub config: Option<JsonValue>,
    #[serde(serialize_with = "crate::serde_utils::naive_datetime_utc::serialize")]
    pub created_at: NaiveDateTime,
    #[serde(serialize_with = "crate::serde_utils::naive_datetime_utc::serialize")]
    pub updated_at: NaiveDateTime,
    pub source_type: String,
    pub assignment_status: String,
    #[serde(serialize_with = "crate::serde_utils::naive_datetime_utc_opt::serialize")]
    pub assigned_at: Option<NaiveDateTime>,
    pub auto_selected: bool,
    pub preferred_downloader_id: Option<i32>,
    /// 重疊集數怎麼處理：first_started / replace / ask（`services::overlap`）
    pub overlap_policy: String,
}

// For manual inserts, use sql_query with bind parameters instead
#[derive(Insertable)]
#[diesel(table_name = super::super::schema::subscriptions)]
pub struct NewSubscription {
    pub fetcher_id: i32,
    pub source_url: String,
    pub name: Option<String>,
    pub description: Option<String>,
    pub last_fetched_at: Option<NaiveDateTime>,
    pub next_fetch_at: Option<NaiveDateTime>,
    pub fetch_interval_minutes: i32,
    pub is_active: bool,
    pub config: Option<JsonValue>,
    pub created_at: NaiveDateTime,
    pub updated_at: NaiveDateTime,
    pub source_type: String,
    pub assignment_status: String,
    pub assigned_at: Option<NaiveDateTime>,
    pub auto_selected: bool,
    pub preferred_downloader_id: Option<i32>,
    /// 重疊集數怎麼處理：first_started / replace / ask（`services::overlap`）
    pub overlap_policy: String,
}

// Compatibility alias for existing code
pub type RssSubscription = Subscription;
pub type NewRssSubscription = NewSubscription;

// ============ SubscriptionConflicts ============
#[derive(Queryable, Selectable, Debug, Clone)]
#[diesel(table_name = super::super::schema::subscription_conflicts)]
pub struct SubscriptionConflict {
    pub conflict_id: i32,
    pub subscription_id: i32,
    pub conflict_type: String,
    pub affected_item_id: Option<String>,
    pub conflict_data: JsonValue,
    pub resolution_status: String,
    pub resolution_data: Option<JsonValue>,
    pub created_at: NaiveDateTime,
    pub resolved_at: Option<NaiveDateTime>,
}

// For manual inserts, use sql_query with bind parameters instead
#[derive(Insertable)]
#[diesel(table_name = super::super::schema::subscription_conflicts)]
pub struct NewSubscriptionConflict {
    pub subscription_id: i32,
    pub conflict_type: String,
    pub affected_item_id: Option<String>,
    pub conflict_data: JsonValue,
    pub resolution_status: String,
    pub resolution_data: Option<JsonValue>,
    pub created_at: NaiveDateTime,
    pub resolved_at: Option<NaiveDateTime>,
}

// ============ ParserSourceType ENUM ============
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    diesel::deserialize::FromSqlRow,
    diesel::expression::AsExpression,
)]
#[diesel(sql_type = crate::schema::sql_types::ParserSourceType)]
pub enum ParserSourceType {
    Regex,
    Static,
}

impl diesel::deserialize::FromSql<crate::schema::sql_types::ParserSourceType, diesel::pg::Pg>
    for ParserSourceType
{
    fn from_sql(bytes: diesel::pg::PgValue<'_>) -> diesel::deserialize::Result<Self> {
        match bytes.as_bytes() {
            b"regex" => Ok(ParserSourceType::Regex),
            b"static" => Ok(ParserSourceType::Static),
            _ => Err("Unrecognized parser_source_type variant".into()),
        }
    }
}

impl diesel::serialize::ToSql<crate::schema::sql_types::ParserSourceType, diesel::pg::Pg>
    for ParserSourceType
{
    fn to_sql<'b>(
        &'b self,
        out: &mut diesel::serialize::Output<'b, '_, diesel::pg::Pg>,
    ) -> diesel::serialize::Result {
        match *self {
            ParserSourceType::Regex => out.write_all(b"regex")?,
            ParserSourceType::Static => out.write_all(b"static")?,
        }
        Ok(diesel::serialize::IsNull::No)
    }
}

impl std::fmt::Display for ParserSourceType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ParserSourceType::Regex => write!(f, "regex"),
            ParserSourceType::Static => write!(f, "static"),
        }
    }
}

// ============ TitleParsers ============
#[derive(Queryable, Selectable, Debug, Clone)]
#[diesel(table_name = crate::schema::title_parsers)]
pub struct TitleParser {
    pub parser_id: i32,
    pub name: String,
    pub description: Option<String>,
    pub priority: i32,
    pub is_enabled: bool,
    pub condition_regex: String,
    pub parse_regex: String,
    pub anime_title_source: ParserSourceType,
    pub anime_title_value: String,
    pub episode_no_source: ParserSourceType,
    pub episode_no_value: String,
    pub series_no_source: Option<ParserSourceType>,
    pub series_no_value: Option<String>,
    pub subtitle_group_source: Option<ParserSourceType>,
    pub subtitle_group_value: Option<String>,
    pub resolution_source: Option<ParserSourceType>,
    pub resolution_value: Option<String>,
    pub season_source: Option<ParserSourceType>,
    pub season_value: Option<String>,
    pub year_source: Option<ParserSourceType>,
    pub year_value: Option<String>,
    pub created_at: NaiveDateTime,
    pub updated_at: NaiveDateTime,
    pub created_from_type: Option<FilterTargetType>,
    pub created_from_id: Option<i32>,
    pub episode_end_source: Option<ParserSourceType>,
    pub episode_end_value: Option<String>,
    pub pending_result_id: Option<i32>,
}

impl TitleParser {
    /// A parser bound to a subscription parses only that subscription's items;
    /// every other parser is global.
    pub fn applies_to_subscription(&self, subscription_id: i32) -> bool {
        self.created_from_type != Some(FilterTargetType::Subscription)
            || self.created_from_id == Some(subscription_id)
    }
}

#[derive(Insertable)]
#[diesel(table_name = crate::schema::title_parsers)]
pub struct NewTitleParser {
    pub name: String,
    pub description: Option<String>,
    pub priority: i32,
    pub is_enabled: bool,
    pub condition_regex: String,
    pub parse_regex: String,
    pub anime_title_source: ParserSourceType,
    pub anime_title_value: String,
    pub episode_no_source: ParserSourceType,
    pub episode_no_value: String,
    pub series_no_source: Option<ParserSourceType>,
    pub series_no_value: Option<String>,
    pub subtitle_group_source: Option<ParserSourceType>,
    pub subtitle_group_value: Option<String>,
    pub resolution_source: Option<ParserSourceType>,
    pub resolution_value: Option<String>,
    pub season_source: Option<ParserSourceType>,
    pub season_value: Option<String>,
    pub year_source: Option<ParserSourceType>,
    pub year_value: Option<String>,
    pub created_at: NaiveDateTime,
    pub updated_at: NaiveDateTime,
    pub created_from_type: Option<FilterTargetType>,
    pub created_from_id: Option<i32>,
    pub episode_end_source: Option<ParserSourceType>,
    pub episode_end_value: Option<String>,
    pub pending_result_id: Option<i32>,
}

// ============ RawAnimeItems ============
#[derive(Queryable, Selectable, Debug, Clone)]
#[diesel(table_name = crate::schema::raw_anime_items)]
pub struct RawAnimeItem {
    pub item_id: i32,
    pub title: String,
    pub description: Option<String>,
    pub download_url: String,
    pub pub_date: Option<NaiveDateTime>,
    pub subscription_id: i32,
    pub status: String,
    pub parser_id: Option<i32>,
    pub error_message: Option<String>,
    pub parsed_at: Option<NaiveDateTime>,
    pub created_at: NaiveDateTime,
    /// fetcher 回報的外部身分（`{namespace}/{id}`）
    pub external_ids: Vec<Option<String>>,
}

impl RawAnimeItem {
    /// fetcher 回報的外部身分；無法解析的值略過
    pub fn external_ids(&self) -> Vec<shared::ExternalId> {
        self.external_ids
            .iter()
            .flatten()
            .filter_map(|id| id.parse().ok())
            .collect()
    }
}

#[derive(Insertable)]
#[diesel(table_name = crate::schema::raw_anime_items)]
pub struct NewRawAnimeItem {
    pub title: String,
    pub description: Option<String>,
    pub download_url: String,
    pub pub_date: Option<NaiveDateTime>,
    pub subscription_id: i32,
    pub status: String,
    pub parser_id: Option<i32>,
    pub error_message: Option<String>,
    pub parsed_at: Option<NaiveDateTime>,
    pub created_at: NaiveDateTime,
    pub external_ids: Vec<Option<String>>,
}

// ============ AnimeCoverImages ============
#[derive(Debug, Queryable, Selectable, serde::Serialize, Clone)]
#[diesel(table_name = crate::schema::anime_cover_images)]
pub struct AnimeCoverImage {
    pub cover_id: i32,
    pub work_id: i32,
    pub image_url: String,
    pub service_module_id: Option<i32>,
    pub source_name: String,
    pub is_default: bool,
    #[serde(serialize_with = "crate::serde_utils::naive_datetime_utc::serialize")]
    pub created_at: chrono::NaiveDateTime,
    /// 有值：季的封面；None：系列海報
    pub anime_id: Option<i32>,
}

#[derive(Debug, Insertable)]
#[diesel(table_name = crate::schema::anime_cover_images)]
pub struct NewAnimeCoverImage {
    pub work_id: i32,
    /// 有值：季的封面；None：系列海報
    pub anime_id: Option<i32>,
    pub image_url: String,
    pub service_module_id: Option<i32>,
    pub source_name: String,
    pub is_default: bool,
    pub created_at: chrono::NaiveDateTime,
}

// ============ AnimeExternalIds ============
#[derive(Queryable, Selectable, Debug, Clone)]
#[diesel(table_name = crate::schema::anime_external_ids)]
pub struct AnimeExternalId {
    pub external_ref_id: i32,
    pub anime_id: i32,
    pub namespace: String,
    pub external_id: String,
    /// `fetcher` | `manual`（manual 永不被自動覆寫）
    pub source: String,
    pub created_at: NaiveDateTime,
}

#[derive(Insertable)]
#[diesel(table_name = crate::schema::anime_external_ids)]
pub struct NewAnimeExternalId {
    pub anime_id: i32,
    pub namespace: String,
    pub external_id: String,
    pub source: String,
}

// ============ MetadataNamespaces ============
#[derive(Queryable, Selectable, Insertable, Debug, Clone)]
#[diesel(table_name = crate::schema::metadata_namespaces)]
pub struct MetadataNamespace {
    pub module_id: i32,
    pub namespace: String,
    pub priority: i32,
}

// ============ AiProvider ============
#[derive(Queryable, Selectable, Debug, Clone, serde::Serialize, serde::Deserialize)]
#[diesel(table_name = crate::schema::ai_providers)]
pub struct AiProvider {
    pub id: i32,
    pub name: String,
    pub provider_kind: String,
    pub base_url: String,
    pub api_key: String,
    pub model_name: String,
    pub max_tokens: i32,
    pub response_format_mode: String,
    pub is_enabled: bool,
    pub priority: i32,
    #[serde(serialize_with = "crate::serde_utils::naive_datetime_utc::serialize")]
    pub created_at: NaiveDateTime,
    #[serde(serialize_with = "crate::serde_utils::naive_datetime_utc::serialize")]
    pub updated_at: NaiveDateTime,
    /// 請求逾時（秒）
    pub timeout_secs: i32,
    /// 模型層的解析器固定 prompt；沒設定時用全域的
    pub parser_prompt: Option<String>,
    /// 模型層的過濾固定 prompt；沒設定時用全域的
    pub filter_prompt: Option<String>,
}

#[derive(Insertable, Debug)]
#[diesel(table_name = crate::schema::ai_providers)]
pub struct NewAiProvider {
    pub name: String,
    pub provider_kind: String,
    pub base_url: String,
    pub api_key: String,
    pub model_name: String,
    pub max_tokens: i32,
    pub response_format_mode: String,
    pub is_enabled: bool,
    pub priority: i32,
    pub timeout_secs: i32,
    pub parser_prompt: Option<String>,
    pub filter_prompt: Option<String>,
}

#[derive(AsChangeset, Debug)]
#[diesel(table_name = crate::schema::ai_providers)]
pub struct UpdateAiProvider {
    pub name: Option<String>,
    pub provider_kind: Option<String>,
    pub base_url: Option<String>,
    pub api_key: Option<String>,
    pub model_name: Option<String>,
    pub max_tokens: Option<i32>,
    pub response_format_mode: Option<String>,
    pub is_enabled: Option<bool>,
    pub priority: Option<i32>,
    pub updated_at: NaiveDateTime,
    pub timeout_secs: Option<i32>,
    /// `Some(None)` 清除（改回沿用全域）
    pub parser_prompt: Option<Option<String>>,
    pub filter_prompt: Option<Option<String>>,
}

// ============ AiPromptSettings ============
#[derive(Queryable, Selectable, Debug, Clone, serde::Serialize, serde::Deserialize)]
#[diesel(table_name = crate::schema::ai_prompt_settings)]
pub struct AiPromptSettings {
    pub id: i32,
    pub fixed_parser_prompt: Option<String>,
    pub fixed_filter_prompt: Option<String>,
    pub custom_parser_prompt: Option<String>,
    pub custom_filter_prompt: Option<String>,
    #[serde(serialize_with = "crate::serde_utils::naive_datetime_utc::serialize")]
    pub created_at: NaiveDateTime,
    #[serde(serialize_with = "crate::serde_utils::naive_datetime_utc::serialize")]
    pub updated_at: NaiveDateTime,
    pub max_concurrent_requests: i32,
}

// ============ PendingAiResult ============
#[derive(Queryable, Selectable, Debug, Clone, serde::Serialize, serde::Deserialize)]
#[diesel(table_name = crate::schema::pending_ai_results)]
pub struct PendingAiResult {
    pub id: i32,
    pub result_type: String,
    pub source_title: String,
    pub generated_data: Option<serde_json::Value>,
    pub status: String,
    pub error_message: Option<String>,
    pub raw_item_id: Option<i32>,
    pub used_fixed_prompt: String,
    pub used_custom_prompt: Option<String>,
    #[serde(serialize_with = "crate::serde_utils::naive_datetime_utc_opt::serialize")]
    pub expires_at: Option<NaiveDateTime>,
    #[serde(serialize_with = "crate::serde_utils::naive_datetime_utc::serialize")]
    pub created_at: NaiveDateTime,
    #[serde(serialize_with = "crate::serde_utils::naive_datetime_utc::serialize")]
    pub updated_at: NaiveDateTime,
    pub subscription_id: Option<i32>,
    pub confirm_level: Option<String>,
    pub confirm_target_id: Option<i32>,
}

#[derive(Insertable, Debug)]
#[diesel(table_name = crate::schema::pending_ai_results)]
pub struct NewPendingAiResult {
    pub result_type: String,
    pub source_title: String,
    pub generated_data: Option<serde_json::Value>,
    pub status: String,
    pub error_message: Option<String>,
    pub raw_item_id: Option<i32>,
    pub used_fixed_prompt: String,
    pub used_custom_prompt: Option<String>,
    pub expires_at: Option<NaiveDateTime>,
    pub created_at: NaiveDateTime,
    pub updated_at: NaiveDateTime,
    pub subscription_id: Option<i32>,
    pub confirm_level: Option<String>,
    pub confirm_target_id: Option<i32>,
}

// ============ Webhook 模型 ============
#[derive(
    Debug, Clone, Queryable, Selectable, Identifiable, serde::Serialize, serde::Deserialize,
)]
#[diesel(table_name = crate::schema::webhooks)]
#[diesel(primary_key(webhook_id))]
pub struct Webhook {
    pub webhook_id: i32,
    pub name: String,
    pub url: String,
    pub payload_template: String,
    pub is_active: bool,
    pub created_at: chrono::NaiveDateTime,
    pub updated_at: chrono::NaiveDateTime,
    /// 異常通知模板；有值才會收到異常通知
    pub alert_template: Option<String>,
}

#[derive(Debug, Insertable, serde::Deserialize)]
#[diesel(table_name = crate::schema::webhooks)]
pub struct NewWebhook {
    pub name: String,
    pub url: String,
    pub payload_template: String,
    pub is_active: bool,
    pub created_at: chrono::NaiveDateTime,
    pub updated_at: chrono::NaiveDateTime,
    /// 異常通知模板；有值才會收到異常通知
    pub alert_template: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filter_target_type_anime_work_wire_value_is_anime_work() {
        assert_eq!(format!("{}", FilterTargetType::AnimeWork), "anime_work");
        assert_eq!(format!("{}", FilterTargetType::Anime), "anime");
    }

    #[test]
    fn filter_target_type_parse_new_wire_values() {
        use std::str::FromStr;
        assert!(matches!(
            FilterTargetType::from_str("anime_work").unwrap(),
            FilterTargetType::AnimeWork
        ));
        assert!(matches!(
            FilterTargetType::from_str("anime").unwrap(),
            FilterTargetType::Anime
        ));
    }
}
