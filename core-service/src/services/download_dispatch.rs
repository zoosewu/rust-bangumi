use crate::db::DbPool;
use crate::models::{AnimeLink, Download, DownloaderCapability, NewDownload, ServiceModule};
use crate::schema::{
    anime_links, downloader_capabilities, downloads, raw_anime_items, service_modules,
    subscriptions,
};
use crate::services::ConflictDetectionService;
use chrono::Utc;
use diesel::prelude::*;
use shared::{BatchDownloadRequest, BatchDownloadResponse, DownloadRequestItem};
use std::collections::{HashMap, HashSet};

/// Download statuses that allow a user-triggered manual retry.
pub const RETRYABLE_STATUSES: &[&str] = &["failed", "no_downloader", "downloader_error"];

/// Terminal statuses that do not block future automatic dispatch.
///
/// `cancelled` is intentionally terminal for automatic dispatch so parser/filter
/// changes can create a new download later, but it is not manually retryable.
pub const DISPATCH_TERMINAL_STATUSES: &[&str] =
    &["cancelled", "failed", "no_downloader", "downloader_error"];

/// Union of two link id lists, sorted and without duplicates.
fn merge_link_ids(mut link_ids: Vec<i32>, more: Vec<i32>) -> Vec<i32> {
    link_ids.extend(more);
    link_ids.sort_unstable();
    link_ids.dedup();
    link_ids
}

/// Group a slice of links by URL, preserving insertion order.
/// Each unique URL maps to all links sharing that URL.
fn group_links_by_url<'a>(links: &[&'a AnimeLink]) -> Vec<(String, Vec<&'a AnimeLink>)> {
    let mut groups: Vec<(String, Vec<&'a AnimeLink>)> = Vec::new();
    for link in links {
        if let Some(g) = groups.iter_mut().find(|(url, _)| url == &link.url) {
            g.1.push(link);
        } else {
            groups.push((link.url.clone(), vec![link]));
        }
    }
    groups
}

/// Format a downloader rejection/error into the reason persisted in `downloads.error_message`.
pub fn format_fail_reason(downloader_name: &str, reason: Option<&str>, status: &str) -> String {
    format!("{}: {}", downloader_name, reason.unwrap_or(status))
}

/// Split a slice of downloads into (retryable references, count of non-retryable).
/// Pure function — no DB / IO.
pub fn partition_retryable(downloads: &[Download]) -> (Vec<&Download>, usize) {
    let retryable: Vec<&Download> = downloads
        .iter()
        .filter(|d| RETRYABLE_STATUSES.contains(&d.status.as_str()))
        .collect();
    let not_retryable = downloads.len() - retryable.len();
    (retryable, not_retryable)
}

pub struct DownloadDispatchService {
    db_pool: DbPool,
    http_client: reqwest::Client,
}

/// Parameters for a new `downloads` row created during dispatch.
struct DownloadRecord<'a> {
    link_id: i32,
    downloader_type: &'a str,
    status: &'a str,
    module_id: Option<i32>,
    torrent_hash: Option<&'a str>,
    error_message: Option<&'a str>,
}

pub struct DispatchResult {
    pub dispatched: usize,
    pub no_downloader: usize,
    pub failed: usize,
}

#[derive(Debug, Clone)]
pub struct RetryResult {
    pub downloads_matched: usize,
    pub not_retryable: usize,
    pub unique_links: usize,
    pub dispatched: usize,
    pub no_downloader: usize,
    pub conflict_or_filtered: usize,
    pub failed: usize,
}

impl DownloadDispatchService {
    pub fn new(db_pool: DbPool) -> Self {
        Self {
            db_pool,
            http_client: reqwest::Client::new(),
        }
    }

    /// Dispatch a batch of new anime_links to appropriate downloaders.
    /// Called after fetcher results are fully processed.
    pub async fn dispatch_new_links(&self, link_ids: Vec<i32>) -> Result<DispatchResult, String> {
        if link_ids.is_empty() {
            return Ok(DispatchResult {
                dispatched: 0,
                no_downloader: 0,
                failed: 0,
            });
        }

        let mut conn = self.db_pool.get().map_err(|e| e.to_string())?;

        // Load the anime_links for these IDs (only active, unfiltered and non-conflicted)
        let links: Vec<AnimeLink> = anime_links::table
            .filter(anime_links::link_id.eq_any(&link_ids))
            .filter(anime_links::link_status.eq("active"))
            .filter(anime_links::filtered_flag.eq(false))
            .filter(anime_links::conflict_flag.eq(false))
            .load::<AnimeLink>(&mut conn)
            .map_err(|e| format!("Failed to load anime links: {}", e))?;

        if links.is_empty() {
            return Ok(DispatchResult {
                dispatched: 0,
                no_downloader: 0,
                failed: 0,
            });
        }

        // Batch-level conflict propagation:
        // 同一個 raw_item 通常對應一個 torrent (e.g. [01-02] batch). 任何兄弟 link
        // 仍在 conflict_flag=true 時，整批暫不派送，避免下載被衝突的 episode 檔案。
        let raw_ids_with_conflicts: HashSet<i32> = anime_links::table
            .filter(anime_links::conflict_flag.eq(true))
            .filter(anime_links::link_status.eq("active"))
            .filter(anime_links::raw_item_id.is_not_null())
            .select(anime_links::raw_item_id.assume_not_null())
            .distinct()
            .load::<i32>(&mut conn)
            .map_err(|e| format!("Failed to query conflicting raw_item_ids: {}", e))?
            .into_iter()
            .collect();

        let links: Vec<AnimeLink> = if raw_ids_with_conflicts.is_empty() {
            links
        } else {
            let before = links.len();
            let filtered: Vec<AnimeLink> = links
                .into_iter()
                .filter(|l| {
                    l.raw_item_id
                        .map(|r| !raw_ids_with_conflicts.contains(&r))
                        .unwrap_or(true)
                })
                .collect();
            let skipped = before - filtered.len();
            if skipped > 0 {
                tracing::info!(
                    "dispatch: skipping {} links from raw_items with sibling conflicts",
                    skipped
                );
            }
            filtered
        };

        if links.is_empty() {
            return Ok(DispatchResult {
                dispatched: 0,
                no_downloader: 0,
                failed: 0,
            });
        }

        // Skip links that already have a non-terminal download.
        // Terminal records do not block automatic re-dispatch.
        let candidate_link_ids: Vec<i32> = links.iter().map(|l| l.link_id).collect();
        let links_with_active_downloads: Vec<i32> = downloads::table
            .filter(downloads::link_id.eq_any(&candidate_link_ids))
            .filter(downloads::status.ne_all(DISPATCH_TERMINAL_STATUSES))
            .select(downloads::link_id)
            .distinct()
            .load::<i32>(&mut conn)
            .map_err(|e| format!("Failed to check active downloads: {}", e))?;

        let links: Vec<AnimeLink> = if links_with_active_downloads.is_empty() {
            links
        } else {
            tracing::info!(
                "dispatch: skipping {} links with active downloads",
                links_with_active_downloads.len()
            );
            links
                .into_iter()
                .filter(|l| !links_with_active_downloads.contains(&l.link_id))
                .collect()
        };

        if links.is_empty() {
            return Ok(DispatchResult {
                dispatched: 0,
                no_downloader: 0,
                failed: 0,
            });
        }

        // Group links by download_type
        let mut groups: HashMap<String, Vec<&AnimeLink>> = HashMap::new();
        for link in &links {
            let dt = link
                .download_type
                .clone()
                .unwrap_or_else(|| "http".to_string());
            groups.entry(dt).or_default().push(link);
        }

        // Build map: link_id → preferred_downloader_id (from subscription via raw_anime_items)
        let surviving_link_ids: Vec<i32> = links.iter().map(|l| l.link_id).collect();
        let link_preferred_map: HashMap<i32, i32> = {
            let result: Vec<(i32, i32)> = anime_links::table
                .inner_join(
                    raw_anime_items::table
                        .on(anime_links::raw_item_id.eq(raw_anime_items::item_id.nullable())),
                )
                .inner_join(
                    subscriptions::table
                        .on(subscriptions::subscription_id.eq(raw_anime_items::subscription_id)),
                )
                .filter(anime_links::link_id.eq_any(&surviving_link_ids))
                .filter(subscriptions::preferred_downloader_id.is_not_null())
                .select((
                    anime_links::link_id,
                    subscriptions::preferred_downloader_id.assume_not_null(),
                ))
                .load::<(i32, i32)>(&mut conn)
                .unwrap_or_default();
            result.into_iter().collect()
        };

        let mut total_dispatched = 0;
        let mut total_no_downloader = 0;
        let mut total_failed = 0;
        // 派送失敗時通知用（第一個失敗原因）
        let mut first_fail_reason: Option<String> = None;
        // 每個 link 最後一次被拒/出錯的原因，最終寫入 failed 記錄的 error_message
        let mut fail_reasons: HashMap<i32, String> = HashMap::new();

        for (download_type, type_links) in groups {
            // Find capable downloaders sorted by priority DESC
            let downloaders = self.find_capable_downloaders(&mut conn, &download_type)?;

            if downloaders.is_empty() {
                // No downloader supports this type — mark all as no_downloader
                for link in &type_links {
                    self.create_download_record(
                        &mut conn,
                        DownloadRecord {
                            link_id: link.link_id,
                            downloader_type: &download_type,
                            status: "no_downloader",
                            module_id: None,
                            torrent_hash: None,
                            error_message: None,
                        },
                    )?;
                }
                total_no_downloader += type_links.len();
                tracing::warn!(
                    "No downloader available for type '{}': {} links marked as no_downloader",
                    download_type,
                    type_links.len()
                );
                continue;
            }

            // Build capable downloader ID set for fast lookup
            let capable_ids: std::collections::HashSet<i32> =
                downloaders.iter().map(|d| d.module_id).collect();

            // Phase 1: Split into preferred groups and cascade_pending
            let mut cascade_pending: Vec<&AnimeLink> = Vec::new();
            let mut by_preferred: HashMap<i32, Vec<&AnimeLink>> = HashMap::new();

            for link in &type_links {
                match link_preferred_map.get(&link.link_id) {
                    Some(&pref_id) if capable_ids.contains(&pref_id) => {
                        by_preferred.entry(pref_id).or_default().push(link);
                    }
                    _ => cascade_pending.push(link),
                }
            }

            // Dispatch each preferred downloader group
            for (pref_id, pref_links) in &by_preferred {
                let pref_dl = downloaders
                    .iter()
                    .find(|d| d.module_id == *pref_id)
                    .unwrap();
                let url_groups = group_links_by_url(pref_links);
                let items: Vec<DownloadRequestItem> = url_groups
                    .iter()
                    .map(|(url, _)| DownloadRequestItem {
                        url: url.clone(),
                        save_path: "/downloads".to_string(),
                    })
                    .collect();

                let download_url = format!("{}/downloads", pref_dl.base_url);
                match self.send_batch_to_downloader(&download_url, items).await {
                    Ok(response) => {
                        for (i, result) in response.results.iter().enumerate() {
                            if i >= url_groups.len() {
                                break;
                            }
                            let (_, links_for_url) = &url_groups[i];
                            for link in links_for_url {
                                if result.status == "accepted" {
                                    self.create_download_record(
                                        &mut conn,
                                        DownloadRecord {
                                            link_id: link.link_id,
                                            downloader_type: &download_type,
                                            status: "downloading",
                                            module_id: Some(pref_dl.module_id),
                                            torrent_hash: result.hash.as_deref(),
                                            error_message: None,
                                        },
                                    )?;
                                    total_dispatched += 1;
                                } else {
                                    // rejected by preferred — fallback to cascade
                                    fail_reasons.insert(
                                        link.link_id,
                                        format_fail_reason(
                                            &pref_dl.name,
                                            result.reason.as_deref(),
                                            &result.status,
                                        ),
                                    );
                                    cascade_pending.push(link);
                                }
                            }
                        }
                    }
                    Err(e) => {
                        tracing::error!(
                            "Preferred downloader {} failed for {} links: {}",
                            pref_dl.name,
                            pref_links.len(),
                            e
                        );
                        for link in pref_links {
                            fail_reasons.insert(link.link_id, format!("{}: {}", pref_dl.name, e));
                        }
                        cascade_pending.extend(pref_links.iter().copied());
                    }
                }
            }

            // Phase 2: Regular cascade for remaining links
            let mut pending_links: Vec<&AnimeLink> = cascade_pending;

            for downloader in &downloaders {
                if pending_links.is_empty() {
                    break;
                }

                let url_groups = group_links_by_url(&pending_links);
                let items: Vec<DownloadRequestItem> = url_groups
                    .iter()
                    .map(|(url, _)| DownloadRequestItem {
                        url: url.clone(),
                        save_path: "/downloads".to_string(),
                    })
                    .collect();

                let download_url = format!("{}/downloads", downloader.base_url);
                match self.send_batch_to_downloader(&download_url, items).await {
                    Ok(response) => {
                        let mut rejected = Vec::new();

                        for (i, result) in response.results.iter().enumerate() {
                            if i >= url_groups.len() {
                                break;
                            }
                            let (_, links_for_url) = &url_groups[i];
                            for link in links_for_url {
                                if result.status == "accepted" {
                                    self.create_download_record(
                                        &mut conn,
                                        DownloadRecord {
                                            link_id: link.link_id,
                                            downloader_type: &download_type,
                                            status: "downloading",
                                            module_id: Some(downloader.module_id),
                                            torrent_hash: result.hash.as_deref(),
                                            error_message: None,
                                        },
                                    )?;
                                    total_dispatched += 1;
                                } else {
                                    fail_reasons.insert(
                                        link.link_id,
                                        format_fail_reason(
                                            &downloader.name,
                                            result.reason.as_deref(),
                                            &result.status,
                                        ),
                                    );
                                    rejected.push(*link);
                                }
                            }
                        }

                        pending_links = rejected;
                    }
                    Err(e) => {
                        tracing::error!(
                            "Failed to send batch to downloader {} ({}): {}",
                            downloader.name,
                            downloader.base_url,
                            e
                        );
                        for link in &pending_links {
                            fail_reasons
                                .insert(link.link_id, format!("{}: {}", downloader.name, e));
                        }
                        // Network error: try next downloader
                        continue;
                    }
                }
            }

            // Remaining links after all downloaders tried
            if first_fail_reason.is_none() {
                first_fail_reason = pending_links
                    .iter()
                    .find_map(|l| fail_reasons.get(&l.link_id).cloned());
            }
            for link in &pending_links {
                self.create_download_record(
                    &mut conn,
                    DownloadRecord {
                        link_id: link.link_id,
                        downloader_type: &download_type,
                        status: "failed",
                        module_id: None,
                        torrent_hash: None,
                        error_message: fail_reasons.get(&link.link_id).map(|s| s.as_str()),
                    },
                )?;
                total_failed += 1;
            }
        }

        if total_failed > 0 {
            crate::services::alerts::raise(
                &self.db_pool,
                "dispatch",
                "⚠️ 派送下載失敗",
                &format!(
                    "{} 個連結沒有任何下載器接受：{}",
                    total_failed,
                    first_fail_reason.as_deref().unwrap_or("unknown")
                ),
            );
        }

        Ok(DispatchResult {
            dispatched: total_dispatched,
            no_downloader: total_no_downloader,
            failed: total_failed,
        })
    }

    /// Dispatch links that were just created or became eligible again.
    ///
    /// Every such path must come through here: conflict detection has to flag
    /// competing versions of an episode *before* dispatch, otherwise all of them
    /// get downloaded and then never sync. Links freed by conflicts that resolved
    /// themselves are dispatched too. If detection fails nothing is dispatched,
    /// since the conflict flags can no longer be trusted.
    pub async fn detect_conflicts_and_dispatch(
        &self,
        conflict_detection: &ConflictDetectionService,
        link_ids: Vec<i32>,
    ) -> Result<DispatchResult, String> {
        let detected = conflict_detection
            .detect_and_mark_conflicts()
            .await
            .map_err(|e| format!("Conflict detection failed, nothing dispatched: {}", e))?;
        // 不採用的版本還留著的下載（進行中或下載完還沒進媒體庫）一律取消，連同種子和檔案；
        // 已在媒體庫的檔案由採用的版本同步後取代
        if let Err(e) = self.cancel_unneeded_downloads().await {
            tracing::warn!("Failed to cancel downloads of versions not adopted: {}", e);
        }
        self.dispatch_new_links(merge_link_ids(link_ids, detected.auto_dispatch_link_ids))
            .await
    }

    async fn cancel_unneeded_downloads(&self) -> Result<(), String> {
        let link_ids = {
            let mut conn = self.db_pool.get().map_err(|e| e.to_string())?;
            crate::services::download_cancel::links_with_unneeded_downloads(&mut conn)
                .map_err(|e| e.to_string())?
        };
        if link_ids.is_empty() {
            return Ok(());
        }
        let cancelled =
            crate::services::download_cancel::DownloadCancelService::new(self.db_pool.clone())
                .cancel_downloads_for_links(&link_ids)
                .await?;
        tracing::info!(
            "Cancelled {} downloads of versions not adopted (links {:?})",
            cancelled,
            link_ids
        );
        Ok(())
    }

    /// Retry dispatching links that have no_downloader status for given download types.
    /// Called when a new downloader registers.
    pub async fn retry_no_downloader_links(
        &self,
        download_types: &[String],
    ) -> Result<usize, String> {
        if download_types.is_empty() {
            return Ok(0);
        }

        let mut conn = self.db_pool.get().map_err(|e| e.to_string())?;

        // Atomically claim matching no_downloader records (delete + return link_ids).
        // Concurrent registrations each get a disjoint set, preventing duplicate dispatch.
        let link_ids: Vec<i32> = diesel::delete(
            downloads::table
                .filter(downloads::status.eq("no_downloader"))
                .filter(downloads::downloader_type.eq_any(download_types)),
        )
        .returning(downloads::link_id)
        .get_results(&mut conn)
        .map_err(|e| format!("Failed to claim no_downloader records: {}", e))?;

        if link_ids.is_empty() {
            return Ok(0);
        }

        // Re-dispatch
        let result = self.dispatch_new_links(link_ids).await?;

        tracing::info!(
            "Retried no_downloader links: {} dispatched, {} still no_downloader",
            result.dispatched,
            result.no_downloader
        );

        Ok(result.dispatched)
    }

    /// Manually retry the given downloads.
    ///
    /// Loads each download, keeps only those in `RETRYABLE_STATUSES`, dedups
    /// link_ids, and calls `dispatch_new_links`. The existing dispatch logic
    /// inserts a NEW download row per accepted link, preserving history.
    ///
    /// Counts in `RetryResult`:
    /// - `downloads_matched`: downloads found by id (input length minus missing)
    /// - `not_retryable`: matched downloads whose status is not retryable
    /// - `unique_links`: deduplicated link_ids fed into dispatch
    /// - `dispatched / no_downloader / failed`: forwarded from `DispatchResult`
    /// - `conflict_or_filtered`: `unique_links - dispatched - no_downloader - failed`
    ///   (links dropped by dispatch's conflict / filter / link_status / batch-conflict gates)
    pub async fn manual_retry(&self, download_ids: Vec<i32>) -> Result<RetryResult, String> {
        if download_ids.is_empty() {
            return Ok(RetryResult {
                downloads_matched: 0,
                not_retryable: 0,
                unique_links: 0,
                dispatched: 0,
                no_downloader: 0,
                conflict_or_filtered: 0,
                failed: 0,
            });
        }

        let mut conn = self.db_pool.get().map_err(|e| e.to_string())?;

        let matched: Vec<Download> = downloads::table
            .filter(downloads::download_id.eq_any(&download_ids))
            .load::<Download>(&mut conn)
            .map_err(|e| format!("Failed to load downloads: {}", e))?;

        let downloads_matched = matched.len();
        let (retryable, not_retryable) = partition_retryable(&matched);

        let mut seen: HashSet<i32> = HashSet::new();
        let unique_link_ids: Vec<i32> = retryable
            .iter()
            .filter_map(|d| {
                if seen.insert(d.link_id) {
                    Some(d.link_id)
                } else {
                    None
                }
            })
            .collect();
        let unique_links = unique_link_ids.len();

        if unique_link_ids.is_empty() {
            return Ok(RetryResult {
                downloads_matched,
                not_retryable,
                unique_links: 0,
                dispatched: 0,
                no_downloader: 0,
                conflict_or_filtered: 0,
                failed: 0,
            });
        }

        // Drop the connection before awaiting an async call that may need its own conn.
        drop(conn);

        let dispatch_result = self.dispatch_new_links(unique_link_ids).await?;

        let DispatchResult {
            dispatched,
            no_downloader,
            failed,
        } = dispatch_result;

        let accounted = dispatched + no_downloader + failed;
        let conflict_or_filtered = unique_links.saturating_sub(accounted);

        tracing::info!(
            "manual_retry: matched={}, not_retryable={}, unique_links={}, dispatched={}, no_downloader={}, conflict_or_filtered={}, failed={}",
            downloads_matched,
            not_retryable,
            unique_links,
            dispatched,
            no_downloader,
            conflict_or_filtered,
            failed
        );

        Ok(RetryResult {
            downloads_matched,
            not_retryable,
            unique_links,
            dispatched,
            no_downloader,
            conflict_or_filtered,
            failed,
        })
    }

    /// Retry dispatching links whose downloads ended in `failed` or `downloader_error`.
    /// Called when a downloader registers/recovers.
    pub async fn retry_failed_downloads(&self) -> Result<usize, String> {
        let mut conn = self.db_pool.get().map_err(|e| e.to_string())?;

        // Atomically claim failed records (delete + return link_ids).
        // Multiple downloaders can register at the same instant; each concurrent
        // call gets a disjoint set, preventing duplicate dispatch.
        let retryable_statuses = vec!["failed", "downloader_error"];
        let link_ids: Vec<i32> =
            diesel::delete(downloads::table.filter(downloads::status.eq_any(&retryable_statuses)))
                .returning(downloads::link_id)
                .get_results(&mut conn)
                .map_err(|e| format!("Failed to claim failed download records: {}", e))?;

        if link_ids.is_empty() {
            return Ok(0);
        }

        tracing::info!(
            "Service Downloader recovered: retrying {} failed/downloader_error tasks",
            link_ids.len()
        );

        // Re-dispatch
        let result = self.dispatch_new_links(link_ids).await?;

        tracing::info!(
            "Retried failed downloads: {} dispatched, {} no_downloader, {} failed again",
            result.dispatched,
            result.no_downloader,
            result.failed
        );

        Ok(result.dispatched)
    }

    fn find_capable_downloaders(
        &self,
        conn: &mut PgConnection,
        download_type: &str,
    ) -> Result<Vec<ServiceModule>, String> {
        service_modules::table
            .inner_join(
                downloader_capabilities::table
                    .on(downloader_capabilities::module_id.eq(service_modules::module_id)),
            )
            .filter(downloader_capabilities::download_type.eq(download_type))
            .filter(service_modules::is_enabled.eq(true))
            .order(service_modules::priority.desc())
            .select(ServiceModule::as_select())
            .load::<ServiceModule>(conn)
            .map_err(|e| format!("Failed to find capable downloaders: {}", e))
    }

    async fn send_batch_to_downloader(
        &self,
        url: &str,
        items: Vec<DownloadRequestItem>,
    ) -> Result<BatchDownloadResponse, String> {
        let request = BatchDownloadRequest { items };

        let response = self
            .http_client
            .post(url)
            .json(&request)
            .timeout(std::time::Duration::from_secs(30))
            .send()
            .await
            .map_err(|e| format!("HTTP request failed: {}", e))?;

        if !response.status().is_success() {
            return Err(format!("Downloader returned status: {}", response.status()));
        }

        response
            .json::<BatchDownloadResponse>()
            .await
            .map_err(|e| format!("Failed to parse response: {}", e))
    }

    fn create_download_record(
        &self,
        conn: &mut PgConnection,
        record: DownloadRecord<'_>,
    ) -> Result<(), String> {
        let now = Utc::now().naive_utc();
        let new_download = NewDownload {
            link_id: record.link_id,
            downloader_type: record.downloader_type.to_string(),
            status: record.status.to_string(),
            error_message: record.error_message.map(|m| m.to_string()),
            created_at: now,
            updated_at: now,
            module_id: record.module_id,
            torrent_hash: record.torrent_hash.map(|h| h.to_string()),
        };

        diesel::insert_into(downloads::table)
            .values(&new_download)
            .execute(conn)
            .map_err(|e| format!("Failed to create download record: {}", e))?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{format_fail_reason, group_links_by_url, merge_link_ids};
    use crate::models::{AnimeLink, Download};
    use chrono::Utc;

    fn make_link(id: i32, url: &str) -> AnimeLink {
        let now = Utc::now().naive_utc();
        AnimeLink {
            link_id: id,
            anime_id: 1,
            group_id: 1,
            episode_no: id,
            title: None,
            url: url.to_string(),
            source_hash: format!("hash{}", id),
            filtered_flag: false,
            created_at: now,
            raw_item_id: None,
            download_type: Some("magnet".to_string()),
            conflict_flag: false,
            link_status: "active".to_string(),
            manual_choice: false,
        }
    }

    fn make_download(download_id: i32, link_id: i32, status: &str) -> Download {
        let now = Utc::now().naive_utc();
        Download {
            download_id,
            link_id,
            downloader_type: "magnet".to_string(),
            status: status.to_string(),
            progress: None,
            downloaded_bytes: None,
            total_bytes: None,
            error_message: None,
            created_at: now,
            updated_at: now,
            module_id: None,
            torrent_hash: None,
            file_path: None,
            sync_retry_count: 0,
            video_file: None,
            subtitle_files: None,
        }
    }

    #[test]
    fn test_group_links_by_url_deduplicates() {
        let l1 = make_link(1, "magnet:?xt=urn:btih:ABC");
        let l2 = make_link(2, "magnet:?xt=urn:btih:ABC");
        let l3 = make_link(3, "magnet:?xt=urn:btih:DEF");
        let refs = vec![&l1, &l2, &l3];

        let groups = group_links_by_url(&refs);

        assert_eq!(groups.len(), 2, "should have 2 unique URLs");
        let abc_group = groups
            .iter()
            .find(|(url, _)| url == "magnet:?xt=urn:btih:ABC")
            .unwrap();
        assert_eq!(abc_group.1.len(), 2);
        let def_group = groups
            .iter()
            .find(|(url, _)| url == "magnet:?xt=urn:btih:DEF")
            .unwrap();
        assert_eq!(def_group.1.len(), 1);
    }

    #[test]
    fn test_group_links_by_url_preserves_order() {
        let l1 = make_link(1, "magnet:?xt=urn:btih:AAA");
        let l2 = make_link(2, "magnet:?xt=urn:btih:BBB");
        let refs = vec![&l1, &l2];

        let groups = group_links_by_url(&refs);
        assert_eq!(groups[0].0, "magnet:?xt=urn:btih:AAA");
        assert_eq!(groups[1].0, "magnet:?xt=urn:btih:BBB");
    }

    #[test]
    fn partition_retryable_keeps_only_unexpected_failure_statuses() {
        let downloads = vec![
            make_download(1, 10, "failed"),
            make_download(2, 20, "no_downloader"),
            make_download(3, 30, "downloader_error"),
        ];
        let (retryable, not_retryable) = super::partition_retryable(&downloads);
        assert_eq!(retryable.len(), 3);
        assert_eq!(not_retryable, 0);
    }

    #[test]
    fn partition_retryable_excludes_cancelled_downloads() {
        let downloads = vec![
            make_download(1, 10, "cancelled"),
            make_download(3, 30, "no_downloader"),
            make_download(4, 40, "downloader_error"),
        ];
        let (retryable, not_retryable) = super::partition_retryable(&downloads);
        assert_eq!(retryable.len(), 2);
        assert_eq!(
            retryable.iter().map(|d| d.download_id).collect::<Vec<_>>(),
            vec![3, 4]
        );
        assert_eq!(not_retryable, 1);
    }

    #[test]
    fn dispatch_terminal_statuses_include_cancelled_downloads() {
        assert!(super::DISPATCH_TERMINAL_STATUSES.contains(&"cancelled"));
        assert!(!super::RETRYABLE_STATUSES.contains(&"cancelled"));
    }

    #[test]
    fn partition_retryable_excludes_active_statuses() {
        let downloads = vec![
            make_download(1, 10, "downloading"),
            make_download(2, 20, "completed"),
            make_download(3, 30, "syncing"),
            make_download(4, 40, "failed"),
        ];
        let (retryable, not_retryable) = super::partition_retryable(&downloads);
        assert_eq!(retryable.len(), 1);
        assert_eq!(retryable[0].download_id, 4);
        assert_eq!(not_retryable, 3);
    }

    #[test]
    fn partition_retryable_handles_empty_input() {
        let (retryable, not_retryable) = super::partition_retryable(&[]);
        assert!(retryable.is_empty());
        assert_eq!(not_retryable, 0);
    }

    #[test]
    fn format_fail_reason_uses_downloader_reason() {
        assert_eq!(
            format_fail_reason(
                "qbittorrent-downloader",
                Some("qBittorrent returned 403 Forbidden"),
                "failed",
            ),
            "qbittorrent-downloader: qBittorrent returned 403 Forbidden"
        );
    }

    #[test]
    fn format_fail_reason_falls_back_to_status() {
        assert_eq!(
            format_fail_reason("pikpak-downloader", None, "failed"),
            "pikpak-downloader: failed"
        );
    }

    #[test]
    fn merge_link_ids_unions_without_duplicates() {
        assert_eq!(merge_link_ids(vec![7, 3, 5], vec![5, 1]), vec![1, 3, 5, 7]);
        assert_eq!(merge_link_ids(vec![], vec![2, 2]), vec![2]);
        assert!(merge_link_ids(vec![], vec![]).is_empty());
    }
}
