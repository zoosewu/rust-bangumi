use std::collections::HashMap;

use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use chrono::Utc;
use diesel::prelude::*;
use serde_json::json;

use crate::dto::{
    AnimeLinkRequest, AnimeLinkResponse, AnimeLinkRichResponse, ConflictingLinkResponse,
    DownloadInfo, SubscriptionSeasonEpisodes,
};
use crate::models::{Anime, AnimeLink, AnimeWork, Download, NewAnimeLink, SubtitleGroup};
use crate::schema::{
    anime_links, anime_works, animes, downloads, raw_anime_items, subscriptions, subtitle_groups,
};
use crate::state::AppState;

/// Create a new anime link
#[utoipa::path(
    post,
    path = "/api/core/links",
    tag = "Links",
    request_body = AnimeLinkRequest,
    responses(
        (status = 201, description = "Created successfully", body = AnimeLinkResponse),
        (status = 500, description = "Database error")
    )
)]
pub async fn create_anime_link(
    State(state): State<AppState>,
    Json(payload): Json<AnimeLinkRequest>,
) -> (StatusCode, Json<serde_json::Value>) {
    let now = Utc::now().naive_utc();
    let new_link = NewAnimeLink {
        anime_id: payload.series_id,
        group_id: payload.group_id,
        episode_no: payload.episode_no,
        title: payload.title,
        url: payload.url.clone(),
        source_hash: payload.source_hash,
        filtered_flag: false,
        created_at: now,
        raw_item_id: None,
        download_type: crate::services::download_type_detector::detect_download_type(&payload.url)
            .map(|dt| dt.to_string()),
        conflict_flag: false,
        link_status: "active".to_string(),
    };

    match state.repos.anime_link.create(new_link).await {
        Ok(link) => {
            // Trigger conflict detection
            if let Err(e) = state
                .dispatch_service
                .detect_conflicts_and_dispatch(&state.conflict_detection, vec![])
                .await
            {
                tracing::warn!("Auto-dispatch after conflict detection failed: {}", e);
            }

            tracing::info!("Created anime link: {}", link.link_id);
            let response = AnimeLinkResponse {
                link_id: link.link_id,
                series_id: link.anime_id,
                group_id: link.group_id,
                episode_no: link.episode_no,
                title: link.title,
                url: link.url,
                source_hash: link.source_hash,
                created_at: link.created_at,
            };
            (StatusCode::CREATED, Json(json!(response)))
        }
        Err(e) => {
            tracing::error!("Failed to create anime link: {}", e);
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({
                    "error": "database_error",
                    "message": format!("Failed to create anime link: {}", e)
                })),
            )
        }
    }
}

/// Get anime links by series_id — returns ALL links (filtered + unfiltered) with group_name and download status
#[utoipa::path(
    get,
    path = "/api/core/links/{series_id}",
    tag = "Links",
    params(("series_id" = i32, Path, description = "Anime series ID")),
    responses(
        (status = 200, description = "Success", body = Vec<AnimeLinkRichResponse>),
        (status = 500, description = "Database error")
    )
)]
pub async fn get_anime_links(
    State(state): State<AppState>,
    Path(series_id): Path<i32>,
) -> (StatusCode, Json<serde_json::Value>) {
    let mut conn = match state.db.get() {
        Ok(c) => c,
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "error": e.to_string(), "links": [] })),
            );
        }
    };

    // Load all links with subtitle group name (LEFT JOIN download)
    let links_with_groups: Vec<(AnimeLink, SubtitleGroup)> = match anime_links::table
        .inner_join(subtitle_groups::table.on(subtitle_groups::group_id.eq(anime_links::group_id)))
        .filter(anime_links::anime_id.eq(series_id))
        .select((AnimeLink::as_select(), SubtitleGroup::as_select()))
        .order((
            anime_links::filtered_flag.asc(),
            anime_links::episode_no.asc(),
        ))
        .load::<(AnimeLink, SubtitleGroup)>(&mut conn)
    {
        Ok(data) => data,
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "error": e.to_string(), "links": [] })),
            );
        }
    };

    // Build conflict group map: episode_no -> Vec<link_id> for conflicted links (all subtitle groups)
    let mut conflict_groups: HashMap<i32, Vec<i32>> = HashMap::new();
    for (link, _) in &links_with_groups {
        if link.conflict_flag {
            conflict_groups
                .entry(link.episode_no)
                .or_default()
                .push(link.link_id);
        }
    }

    // 每個版本來自哪個訂閱（經由原始項目）
    let raw_ids: Vec<i32> = links_with_groups
        .iter()
        .filter_map(|(l, _)| l.raw_item_id)
        .collect();
    let subscription_of: HashMap<i32, (i32, Option<String>)> = raw_anime_items::table
        .inner_join(subscriptions::table)
        .filter(raw_anime_items::item_id.eq_any(&raw_ids))
        .select((
            raw_anime_items::item_id,
            subscriptions::subscription_id,
            subscriptions::name,
        ))
        .load::<(i32, i32, Option<String>)>(&mut conn)
        .unwrap_or_default()
        .into_iter()
        .map(|(item, sub, name)| (item, (sub, name)))
        .collect();

    let mut results = Vec::new();
    for (link, group) in &links_with_groups {
        let subscription = link
            .raw_item_id
            .and_then(|id| subscription_of.get(&id).cloned());
        let download_info: Option<DownloadInfo> = downloads::table
            .filter(downloads::link_id.eq(link.link_id))
            .order(downloads::updated_at.desc())
            .first::<Download>(&mut conn)
            .optional()
            .ok()
            .flatten()
            .map(|d| DownloadInfo {
                download_id: d.download_id,
                status: d.status,
                progress: d.progress,
                torrent_hash: d.torrent_hash,
            });

        let conflicting_link_ids = if link.conflict_flag {
            conflict_groups
                .get(&link.episode_no)
                .map(|ids| {
                    ids.iter()
                        .filter(|&&id| id != link.link_id)
                        .cloned()
                        .collect()
                })
                .unwrap_or_default()
        } else {
            vec![]
        };

        results.push(AnimeLinkRichResponse {
            link_id: link.link_id,
            series_id: link.anime_id,
            group_id: link.group_id,
            group_name: group.group_name.clone(),
            episode_no: link.episode_no,
            title: link.title.clone(),
            url: link.url.clone(),
            source_hash: link.source_hash.clone(),
            filtered_flag: link.filtered_flag,
            conflict_flag: link.conflict_flag,
            link_status: link.link_status.clone(),
            manual_choice: link.manual_choice,
            conflicting_link_ids,
            download: download_info,
            subscription_id: subscription.as_ref().map(|(id, _)| *id),
            subscription_name: subscription.and_then(|(_, name)| name),
            created_at: link.created_at,
        });
    }

    tracing::info!(
        "Retrieved {} anime links for series_id={}",
        results.len(),
        series_id
    );
    (StatusCode::OK, Json(json!({ "links": results })))
}

/// 某一集改用這個版本（手動指定）
///
/// 被選版本不受過濾規則影響；同集其他版本不再採用，它們下載中或已下載未同步的下載
/// 會連 torrent 與檔案一起取消，已在媒體庫的檔案保留；之後同集出現的新版本也不採用。
#[utoipa::path(
    post,
    path = "/api/core/links/{link_id}/choose",
    tag = "Links",
    params(("link_id" = i32, Path, description = "要改用的版本")),
    responses(
        (status = 200, description = "已改用；回傳取消與派送的結果"),
        (status = 404, description = "link 不存在"),
        (status = 500, description = "Database error")
    )
)]
pub async fn choose_link_version(
    State(state): State<AppState>,
    Path(link_id): Path<i32>,
) -> (StatusCode, Json<serde_json::Value>) {
    let choice = match state
        .db
        .get()
        .map_err(|e| e.to_string())
        .and_then(|mut conn| crate::services::version_choice::choose_version(&mut conn, link_id))
    {
        Ok(choice) => choice,
        Err(e) if e.contains("不存在") => {
            return (
                StatusCode::NOT_FOUND,
                Json(json!({ "error": "not_found", "message": e })),
            )
        }
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "error": "database_error", "message": e })),
            )
        }
    };

    let cancelled = state
        .cancel_service
        .cancel_downloads_for_links(&choice.other_link_ids)
        .await
        .unwrap_or_else(|e| {
            tracing::warn!("Failed to cancel other versions of link {}: {}", link_id, e);
            0
        });
    let dispatched = match state
        .dispatch_service
        .dispatch_new_links(vec![link_id])
        .await
    {
        Ok(r) => r.dispatched,
        Err(e) => {
            tracing::warn!("Failed to dispatch chosen link {}: {}", link_id, e);
            0
        }
    };
    tracing::info!(
        "Link {} chosen for its episode: {} other versions set aside, {} downloads cancelled, dispatched={}",
        link_id,
        choice.other_link_ids.len(),
        cancelled,
        dispatched
    );

    (
        StatusCode::OK,
        Json(json!({
            "chosen_link_id": link_id,
            "other_link_ids": choice.other_link_ids,
            "cancelled_downloads": cancelled,
            "dispatched": dispatched,
            "kept_in_library": choice.kept_in_library,
        })),
    )
}

/// List all anime links with conflict_flag = true, enriched with series/anime/subscription info
#[utoipa::path(
    get,
    path = "/api/core/links/conflicts",
    tag = "Links",
    responses(
        (status = 200, description = "Success", body = Vec<ConflictingLinkResponse>),
        (status = 500, description = "Database error")
    )
)]
pub async fn list_conflicting_links(
    State(state): State<AppState>,
) -> (StatusCode, Json<serde_json::Value>) {
    let mut conn = match state.db.get() {
        Ok(c) => c,
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "error": e.to_string(), "conflicts": [] })),
            );
        }
    };

    // 1. Fetch all conflicting links with subtitle group, series, and anime work
    let rows: Vec<(AnimeLink, SubtitleGroup, Anime, AnimeWork)> = match anime_links::table
        .inner_join(subtitle_groups::table.on(subtitle_groups::group_id.eq(anime_links::group_id)))
        .inner_join(animes::table.on(animes::anime_id.eq(anime_links::anime_id)))
        .inner_join(anime_works::table.on(anime_works::work_id.eq(animes::work_id)))
        .filter(anime_links::conflict_flag.eq(true))
        .select((
            AnimeLink::as_select(),
            SubtitleGroup::as_select(),
            Anime::as_select(),
            AnimeWork::as_select(),
        ))
        .load::<(AnimeLink, SubtitleGroup, Anime, AnimeWork)>(&mut conn)
    {
        Ok(data) => data,
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "error": e.to_string(), "conflicts": [] })),
            );
        }
    };

    // 2. Batch fetch subscription info for links that have raw_item_id
    let raw_item_ids: Vec<i32> = rows
        .iter()
        .filter_map(|(link, _, _, _)| link.raw_item_id)
        .collect();

    // Map: raw_item_id -> (subscription_id, subscription_name)
    let sub_map: HashMap<i32, (i32, Option<String>)> = if !raw_item_ids.is_empty() {
        match raw_anime_items::table
            .inner_join(
                subscriptions::table
                    .on(subscriptions::subscription_id.eq(raw_anime_items::subscription_id)),
            )
            .filter(raw_anime_items::item_id.eq_any(&raw_item_ids))
            .select((
                raw_anime_items::item_id,
                subscriptions::subscription_id,
                subscriptions::name,
            ))
            .load::<(i32, i32, Option<String>)>(&mut conn)
        {
            Ok(data) => data
                .into_iter()
                .map(|(item_id, sub_id, name)| (item_id, (sub_id, name)))
                .collect(),
            Err(e) => {
                tracing::warn!(
                    "Failed to fetch subscription info for conflicting links: {}",
                    e
                );
                HashMap::new()
            }
        }
    } else {
        HashMap::new()
    };

    // 3. Build conflict group map: (anime_id, episode_no) -> Vec<link_id> (all subtitle groups)
    let mut conflict_groups: HashMap<(i32, i32), Vec<i32>> = HashMap::new();
    for (link, _, _, _) in &rows {
        conflict_groups
            .entry((link.anime_id, link.episode_no))
            .or_default()
            .push(link.link_id);
    }

    // 4. Build response
    let results: Vec<ConflictingLinkResponse> = rows
        .iter()
        .map(|(link, group, series, work)| {
            let conflicting_link_ids = conflict_groups
                .get(&(link.anime_id, link.episode_no))
                .map(|ids| {
                    ids.iter()
                        .filter(|&&id| id != link.link_id)
                        .cloned()
                        .collect()
                })
                .unwrap_or_default();

            let (subscription_id, subscription_name) = link
                .raw_item_id
                .and_then(|id| sub_map.get(&id))
                .map(|(sub_id, name)| (Some(*sub_id), name.clone()))
                .unwrap_or((None, None));

            ConflictingLinkResponse {
                link_id: link.link_id,
                episode_no: link.episode_no,
                group_name: group.group_name.clone(),
                url: link.url.clone(),
                conflicting_link_ids,
                series_id: link.anime_id,
                series_no: series.series_no,
                anime_work_id: work.work_id,
                anime_work_title: work.title.clone(),
                subscription_id,
                subscription_name,
            }
        })
        .collect();

    tracing::info!("Retrieved {} conflicting anime links", results.len());
    (StatusCode::OK, Json(json!({ "conflicts": results })))
}

/// 訂閱提供的季與集數：經由訂閱的原始項目找出連結，依季分組
pub(crate) fn subscription_episodes(
    conn: &mut diesel::PgConnection,
    subscription_id: i32,
) -> QueryResult<Vec<SubscriptionSeasonEpisodes>> {
    let rows: Vec<(i32, String, i32, i32)> = anime_links::table
        .inner_join(
            raw_anime_items::table
                .on(anime_links::raw_item_id.eq(raw_anime_items::item_id.nullable())),
        )
        .inner_join(animes::table.inner_join(anime_works::table))
        .filter(raw_anime_items::subscription_id.eq(subscription_id))
        .select((
            animes::anime_id,
            anime_works::title,
            animes::series_no,
            anime_links::episode_no,
        ))
        .distinct()
        .order((
            anime_works::title.asc(),
            animes::series_no.asc(),
            anime_links::episode_no.asc(),
        ))
        .load(conn)?;

    let mut seasons: Vec<SubscriptionSeasonEpisodes> = Vec::new();
    for (series_id, anime_title, series_no, episode) in rows {
        match seasons.last_mut() {
            Some(last) if last.series_id == series_id => last.episodes.push(episode),
            _ => seasons.push(SubscriptionSeasonEpisodes {
                series_id,
                anime_title,
                series_no,
                episodes: vec![episode],
            }),
        }
    }
    Ok(seasons)
}

/// 訂閱提供的季與集數
#[utoipa::path(
    get,
    path = "/api/core/subscriptions/{subscription_id}/episodes",
    tag = "Links",
    params(("subscription_id" = i32, Path, description = "Subscription ID")),
    responses(
        (status = 200, description = "Success", body = Vec<SubscriptionSeasonEpisodes>),
        (status = 500, description = "Database error")
    )
)]
pub async fn get_subscription_episodes(
    State(state): State<AppState>,
    Path(subscription_id): Path<i32>,
) -> (StatusCode, Json<serde_json::Value>) {
    let db = state.db.clone();
    let result = tokio::task::spawn_blocking(move || {
        let mut conn = db.get().map_err(|e| e.to_string())?;
        subscription_episodes(&mut conn, subscription_id).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())
    .and_then(|r| r);
    match result {
        Ok(seasons) => (StatusCode::OK, Json(json!({ "seasons": seasons }))),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": "database_error", "message": e })),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::identity::test_db;

    #[derive(QueryableByName)]
    struct Id {
        #[diesel(sql_type = diesel::sql_types::Integer)]
        id: i32,
    }

    fn insert(conn: &mut diesel::PgConnection, sql: &str) -> i32 {
        diesel::sql_query(sql).get_result::<Id>(conn).unwrap().id
    }

    #[test]
    #[ignore = "needs DATABASE_TEST_URL"]
    fn a_subscription_lists_only_the_episodes_it_provides() {
        let mut conn = test_db::conn();
        let sub = |conn: &mut diesel::PgConnection, url: &str| {
            insert(conn, &format!("INSERT INTO subscriptions (fetcher_id, source_url, name, created_at, updated_at) SELECT module_id, '{url}', 's', now(), now() FROM service_modules LIMIT 1 RETURNING subscription_id AS id"))
        };
        let (mine, other) = (
            sub(&mut conn, "https://episodes-test-a"),
            sub(&mut conn, "https://episodes-test-b"),
        );
        let work = insert(&mut conn, "INSERT INTO anime_works (title, created_at, updated_at) VALUES ('集數測試', now(), now()) RETURNING work_id AS id");
        let season = insert(&mut conn, "INSERT INTO seasons (year, season, created_at) VALUES (2094, 'winter', now()) ON CONFLICT (year, season) DO UPDATE SET year = EXCLUDED.year RETURNING season_id AS id");
        let anime = |conn: &mut diesel::PgConnection, no: i32| {
            insert(conn, &format!("INSERT INTO animes (work_id, series_no, season_id, created_at, updated_at) VALUES ({work}, {no}, {season}, now(), now()) RETURNING anime_id AS id"))
        };
        let (s1, s2) = (anime(&mut conn, 1), anime(&mut conn, 2));
        let group = insert(&mut conn, "INSERT INTO subtitle_groups (group_name) VALUES ('集數測試組') RETURNING group_id AS id");
        let link = |conn: &mut diesel::PgConnection, sub: i32, anime: i32, ep: i32, key: &str| {
            let item = insert(conn, &format!("INSERT INTO raw_anime_items (title, download_url, subscription_id, status, created_at) VALUES ('{key}', 'u-{key}', {sub}, 'parsed', now()) RETURNING item_id AS id"));
            insert(conn, &format!("INSERT INTO anime_links (anime_id, group_id, episode_no, url, source_hash, raw_item_id) VALUES ({anime}, {group}, {ep}, 'u-{key}', 'episodes-test-{key}', {item}) RETURNING link_id AS id"));
        };
        link(&mut conn, mine, s1, 2, "a2");
        link(&mut conn, mine, s1, 1, "a1");
        link(&mut conn, mine, s1, 1, "a1v2");
        link(&mut conn, mine, s2, 1, "b1");
        link(&mut conn, other, s1, 3, "o3");

        let seasons = subscription_episodes(&mut conn, mine).unwrap();
        let summary: Vec<(i32, i32, Vec<i32>)> = seasons
            .into_iter()
            .map(|s| (s.series_id, s.series_no, s.episodes))
            .collect();
        assert_eq!(summary, vec![(s1, 1, vec![1, 2]), (s2, 2, vec![1])]);
    }
}
