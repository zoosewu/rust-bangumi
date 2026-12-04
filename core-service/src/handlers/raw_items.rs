//! 原始資料管理 API

use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    Json,
};
use diesel::prelude::*;
use serde::{Deserialize, Serialize};

use std::collections::HashMap;

use crate::models::RawAnimeItem;
use crate::schema::{anime_links, downloads, raw_anime_items};
use crate::services::title_parser::ParseStatus;
use crate::services::TitleParserService;
use crate::state::AppState;

#[cfg(test)]
#[path = "raw_items_filter_status_test.rs"]
mod raw_items_filter_status_test;

// ============ DTOs ============

#[derive(Debug, Deserialize)]
pub struct ListRawItemsQuery {
    pub status: Option<String>,
    pub subscription_id: Option<i32>,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
    pub search: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct RawItemDownloadInfo {
    pub download_id: i32,
    pub status: String,
    pub progress: Option<f32>,
}

#[derive(Debug, Serialize)]
pub struct RawItemResponse {
    pub item_id: i32,
    pub title: String,
    pub description: Option<String>,
    pub download_url: String,
    pub pub_date: Option<String>,
    pub subscription_id: i32,
    pub status: String,
    pub parser_id: Option<i32>,
    pub error_message: Option<String>,
    pub parsed_at: Option<String>,
    pub created_at: String,
    pub download: Option<RawItemDownloadInfo>,
    pub filter_passed: Option<bool>,
    pub conflict_flag: bool,
}

impl RawItemResponse {
    fn from_item(
        item: RawAnimeItem,
        download: Option<RawItemDownloadInfo>,
        filter_passed: Option<bool>,
        conflict_flag: bool,
    ) -> Self {
        Self {
            item_id: item.item_id,
            title: item.title,
            description: item.description,
            download_url: item.download_url,
            pub_date: item.pub_date.map(|d| crate::serde_utils::format_utc(&d)),
            subscription_id: item.subscription_id,
            status: item.status,
            parser_id: item.parser_id,
            error_message: item.error_message,
            parsed_at: item.parsed_at.map(|d| crate::serde_utils::format_utc(&d)),
            created_at: crate::serde_utils::format_utc(&item.created_at),
            download,
            filter_passed,
            conflict_flag,
        }
    }
}

/// Batch-load download info for a set of raw_item_ids.
/// Returns a map from item_id to RawItemDownloadInfo.
fn load_download_info(
    conn: &mut diesel::PgConnection,
    item_ids: &[i32],
) -> Result<HashMap<i32, RawItemDownloadInfo>, diesel::result::Error> {
    let rows: Vec<(Option<i32>, i32, String, Option<f32>)> = anime_links::table
        .inner_join(downloads::table.on(downloads::link_id.eq(anime_links::link_id)))
        .filter(anime_links::raw_item_id.eq_any(item_ids))
        .select((
            anime_links::raw_item_id,
            downloads::download_id,
            downloads::status,
            downloads::progress,
        ))
        .load(conn)?;

    let mut map = HashMap::new();
    for (raw_item_id, download_id, status, progress) in rows {
        if let Some(rid) = raw_item_id {
            // If multiple downloads exist for same item, prefer non-pending / latest
            map.entry(rid)
                .and_modify(|existing: &mut RawItemDownloadInfo| {
                    // Keep the "most progressed" status
                    if status_priority(&status) > status_priority(&existing.status) {
                        existing.download_id = download_id;
                        existing.status = status.clone();
                        existing.progress = progress;
                    }
                })
                .or_insert(RawItemDownloadInfo {
                    download_id,
                    status,
                    progress,
                });
        }
    }
    Ok(map)
}

/// Batch-load conflict flags for a set of raw_item_ids.
/// Returns a set of item_ids that have at least one conflicting anime_link.
fn load_conflict_flags(
    conn: &mut diesel::PgConnection,
    item_ids: &[i32],
) -> Result<std::collections::HashSet<i32>, diesel::result::Error> {
    let rows: Vec<Option<i32>> = anime_links::table
        .filter(anime_links::raw_item_id.eq_any(item_ids))
        .filter(anime_links::conflict_flag.eq(true))
        .select(anime_links::raw_item_id)
        .load(conn)?;

    Ok(rows.into_iter().flatten().collect())
}

fn collect_filter_passed(rows: Vec<(Option<i32>, bool)>) -> HashMap<i32, Option<bool>> {
    let mut map = HashMap::new();
    for (raw_item_id, filtered_flag) in rows {
        if let Some(rid) = raw_item_id {
            map.entry(rid)
                .and_modify(|existing: &mut Option<bool>| {
                    if filtered_flag {
                        *existing = Some(false);
                    }
                })
                .or_insert(Some(!filtered_flag));
        }
    }
    map
}

/// Batch-load filter status for a set of raw_item_ids.
/// `filter_passed=false` means at least one link was filtered out.
fn load_filter_passed(
    conn: &mut diesel::PgConnection,
    item_ids: &[i32],
) -> Result<HashMap<i32, Option<bool>>, diesel::result::Error> {
    let rows: Vec<(Option<i32>, bool)> = anime_links::table
        .filter(anime_links::raw_item_id.eq_any(item_ids))
        .select((anime_links::raw_item_id, anime_links::filtered_flag))
        .load(conn)?;

    Ok(collect_filter_passed(rows))
}

fn status_priority(status: &str) -> u8 {
    match status {
        "completed" => 4,
        "downloading" => 3,
        "failed" | "no_downloader" => 2,
        "pending" => 1,
        _ => 0,
    }
}

#[derive(Debug, Serialize)]
pub struct ReparseResponse {
    pub success: bool,
    pub items_processed: usize,
    pub items_parsed: usize,
    pub message: String,
}

// ============ Handlers ============

/// GET /raw-items - 列出原始資料
pub async fn list_raw_items(
    State(state): State<AppState>,
    Query(query): Query<ListRawItemsQuery>,
) -> Result<Json<Vec<RawItemResponse>>, (StatusCode, String)> {
    let mut conn = state
        .db
        .get()
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    let mut q = raw_anime_items::table.into_boxed();

    if let Some(status) = &query.status {
        q = q.filter(raw_anime_items::status.eq(status));
    }

    if let Some(sub_id) = query.subscription_id {
        q = q.filter(raw_anime_items::subscription_id.eq(sub_id));
    }

    if let Some(ref search) = query.search {
        let search = search.trim();
        if !search.is_empty() && search.len() <= 200 {
            q = q.filter(raw_anime_items::title.ilike(format!("%{}%", search)));
        }
    }

    let limit = query.limit.unwrap_or(100).min(1000);
    let offset = query.offset.unwrap_or(0);

    let items = q
        .order(raw_anime_items::created_at.desc())
        .limit(limit)
        .offset(offset)
        .load::<RawAnimeItem>(&mut conn)
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    let item_ids: Vec<i32> = items.iter().map(|i| i.item_id).collect();
    let dl_map = load_download_info(&mut conn, &item_ids)
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    let conflict_set = load_conflict_flags(&mut conn, &item_ids)
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    let filter_map = load_filter_passed(&mut conn, &item_ids)
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    Ok(Json(
        items
            .into_iter()
            .map(|item| {
                let dl = dl_map.get(&item.item_id).map(|d| RawItemDownloadInfo {
                    download_id: d.download_id,
                    status: d.status.clone(),
                    progress: d.progress,
                });
                let conflict_flag = conflict_set.contains(&item.item_id);
                let filter_passed = filter_map.get(&item.item_id).copied().flatten();
                RawItemResponse::from_item(item, dl, filter_passed, conflict_flag)
            })
            .collect(),
    ))
}

/// GET /raw-items/:item_id - 取得單一項目
pub async fn get_raw_item(
    State(state): State<AppState>,
    Path(item_id): Path<i32>,
) -> Result<Json<RawItemResponse>, (StatusCode, String)> {
    let mut conn = state
        .db
        .get()
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    let item = raw_anime_items::table
        .filter(raw_anime_items::item_id.eq(item_id))
        .first::<RawAnimeItem>(&mut conn)
        .map_err(|_| (StatusCode::NOT_FOUND, "Item not found".to_string()))?;

    let dl_map = load_download_info(&mut conn, &[item_id])
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    let dl = dl_map.get(&item_id).map(|d| RawItemDownloadInfo {
        download_id: d.download_id,
        status: d.status.clone(),
        progress: d.progress,
    });
    let conflict_flag = load_conflict_flags(&mut conn, &[item_id])
        .map(|s| s.contains(&item_id))
        .unwrap_or(false);

    // Evaluate filter rules for this item
    let filter_passed = {
        use crate::models::{FilterRule, FilterTargetType};
        use crate::schema::filter_rules;
        use crate::services::filter::FilterEngine;

        let global_rules: Vec<FilterRule> = filter_rules::table
            .filter(filter_rules::target_type.eq(FilterTargetType::Global))
            .filter(filter_rules::target_id.is_null())
            .order(filter_rules::rule_order.asc())
            .load(&mut conn)
            .unwrap_or_default();

        let sub_rules: Vec<FilterRule> = filter_rules::table
            .filter(filter_rules::target_type.eq(FilterTargetType::Fetcher))
            .filter(filter_rules::target_id.eq(item.subscription_id))
            .order(filter_rules::rule_order.asc())
            .load(&mut conn)
            .unwrap_or_default();

        let all_rules: Vec<FilterRule> = global_rules.into_iter().chain(sub_rules).collect();

        if all_rules.is_empty() {
            None
        } else {
            let engine = FilterEngine::with_priority_sorted(all_rules);
            Some(engine.should_include(&item.title))
        }
    };

    Ok(Json(RawItemResponse::from_item(
        item,
        dl,
        filter_passed,
        conflict_flag,
    )))
}

/// POST /raw-items/:item_id/reparse - 重新解析單一項目
pub async fn reparse_item(
    State(state): State<AppState>,
    Path(item_id): Path<i32>,
) -> Result<Json<ReparseResponse>, (StatusCode, String)> {
    let mut conn = state
        .db
        .get()
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    let item = raw_anime_items::table
        .filter(raw_anime_items::item_id.eq(item_id))
        .first::<RawAnimeItem>(&mut conn)
        .map_err(|_| (StatusCode::NOT_FOUND, "Item not found".to_string()))?;

    // 和抓取時一樣：全域 / 訂閱層級的規則在解析前套用（修正版用去掉版本標記的標題判斷）
    if crate::services::prefilter::excluded_for(&mut conn, item.subscription_id, &item.title) {
        crate::services::prefilter::mark_filtered(&mut conn, item_id)
            .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
        return Ok(Json(ReparseResponse {
            success: false,
            items_processed: 1,
            items_parsed: 0,
            message: "Filtered before parsing".to_string(),
        }));
    }

    match TitleParserService::parse_title(&mut conn, &item.title, item.subscription_id) {
        Ok(Some(parsed)) => {
            let identity = super::fetcher_results::prepare_identity(
                &mut conn,
                &state.db,
                std::slice::from_ref(&item),
            )
            .await;
            match super::fetcher_results::process_parsed_result(
                &mut conn, &identity, &item, &parsed,
            ) {
                Ok(link_ids) => {
                    TitleParserService::update_raw_item_status(
                        &mut conn,
                        item_id,
                        ParseStatus::Parsed,
                        Some(parsed.parser_id),
                        None,
                    )
                    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e))?;

                    // 先偵測衝突再派送下載
                    let dispatch_service = state.dispatch_service.clone();
                    let conflict_detection = state.conflict_detection.clone();
                    tokio::spawn(async move {
                        if let Err(e) = dispatch_service
                            .detect_conflicts_and_dispatch(&conflict_detection, link_ids)
                            .await
                        {
                            tracing::warn!("reparse dispatch 失敗: {}", e);
                        }
                    });

                    Ok(Json(ReparseResponse {
                        success: true,
                        items_processed: 1,
                        items_parsed: 1,
                        message: format!("Parsed: {} EP{}", parsed.anime_title, parsed.episode_no),
                    }))
                }
                Err(e) => {
                    TitleParserService::update_raw_item_status(
                        &mut conn,
                        item_id,
                        ParseStatus::Failed,
                        Some(parsed.parser_id),
                        Some(&e),
                    )
                    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e))?;

                    Err((StatusCode::INTERNAL_SERVER_ERROR, e))
                }
            }
        }
        Ok(None) => {
            TitleParserService::update_raw_item_status(
                &mut conn,
                item_id,
                ParseStatus::NoMatch,
                None,
                Some("No matching parser"),
            )
            .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e))?;

            Ok(Json(ReparseResponse {
                success: false,
                items_processed: 1,
                items_parsed: 0,
                message: "No matching parser found".to_string(),
            }))
        }
        Err(e) => {
            TitleParserService::update_raw_item_status(
                &mut conn,
                item_id,
                ParseStatus::Failed,
                None,
                Some(&e),
            )
            .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e))?;

            Err((StatusCode::INTERNAL_SERVER_ERROR, e))
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct CountRawItemsQuery {
    pub subscription_id: i32,
    pub status: Option<String>,
}

/// GET /raw-items/count - count raw items by subscription and status
pub async fn count_raw_items(
    State(state): State<AppState>,
    Query(query): Query<CountRawItemsQuery>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let mut conn = state
        .db
        .get()
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    let mut q = raw_anime_items::table
        .filter(raw_anime_items::subscription_id.eq(query.subscription_id))
        .into_boxed();

    if let Some(status) = &query.status {
        let statuses: Vec<&str> = status.split(',').collect();
        q = q.filter(raw_anime_items::status.eq_any(statuses));
    }

    let count: i64 = q
        .count()
        .get_result(&mut conn)
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    Ok(Json(serde_json::json!({ "count": count })))
}

/// POST /raw-items/:item_id/skip - 標記為跳過
pub async fn skip_item(
    State(state): State<AppState>,
    Path(item_id): Path<i32>,
) -> Result<StatusCode, (StatusCode, String)> {
    let mut conn = state
        .db
        .get()
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    TitleParserService::update_raw_item_status(
        &mut conn,
        item_id,
        ParseStatus::Skipped,
        None,
        Some("Manually skipped"),
    )
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e))?;

    Ok(StatusCode::NO_CONTENT)
}
