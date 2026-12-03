//! 同一集有多個採用中的版本時，依各版本所屬訂閱的「重疊集數」設定自動決定，
//! 不用每集都列成衝突等使用者選（一集只留一個版本）。
//!
//! - 先開始先贏（`first_started`，預設）：已經開始下載（或已下載）的版本佔住這一集，
//!   這個訂閱的版本不採用；都還沒開始時，最早出現的版本佔住。
//! - 取代（`replace`）：這個訂閱的版本取代其他版本（多個取代訂閱時，最新出現的贏）。
//!   被取代的版本在媒體庫的檔案，等新版本同步完成才移除（`version_replace`）。
//! - 每集問我（`ask`）：維持衝突，等使用者選。手動建立、沒有訂閱的連結也是這樣。
//!
//! 手動指定的版本優先（`version_choice::defer_to_manual_choices` 在這之前執行）。

use chrono::NaiveDateTime;
use diesel::prelude::*;
use diesel::sql_types::{Integer, Nullable, Text, Timestamp};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverlapPolicy {
    FirstStarted,
    Replace,
    Ask,
}

impl OverlapPolicy {
    pub const ALL: [&'static str; 3] = ["first_started", "replace", "ask"];

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "first_started" => Some(Self::FirstStarted),
            "replace" => Some(Self::Replace),
            "ask" => Some(Self::Ask),
            _ => None,
        }
    }
}

/// 同一集的一個採用中版本
#[derive(Debug, Clone, PartialEq)]
pub struct Candidate {
    pub link_id: i32,
    /// 提供這個版本的訂閱；手動建立的連結沒有
    pub subscription_id: Option<i32>,
    /// 所屬訂閱的設定；沒有訂閱（手動建立）時為 None，視為每集問我
    pub policy: Option<OverlapPolicy>,
    /// 最早一筆仍有效（不是失敗 / 取消）的下載開始時間；還沒開始下載時為 None
    pub started_at: Option<NaiveDateTime>,
}

/// 兩個版本來自同一個訂閱（手動建立、沒有訂閱的連結各自獨立）
fn same_subscription(a: &Candidate, b: &Candidate) -> bool {
    a.subscription_id.is_some() && a.subscription_id == b.subscription_id
}

/// 同一集的採用中版本裡，依設定應改為不採用的版本。
/// 只處理不同訂閱之間的重疊；同一個訂閱的多個版本（例如繁體與簡體）留給衝突與過濾規則。
pub fn set_aside(versions: &[Candidate]) -> Vec<i32> {
    let newest_replacing = versions
        .iter()
        .filter(|v| v.policy == Some(OverlapPolicy::Replace))
        .max_by_key(|v| v.link_id);
    if let Some(winner) = newest_replacing {
        return versions
            .iter()
            .filter(|v| !same_subscription(v, winner))
            .map(|v| v.link_id)
            .collect();
    }

    // 佔住這一集的版本：最早開始下載的；都還沒開始時，最早出現的
    let holder = versions
        .iter()
        .filter(|v| v.started_at.is_some())
        .min_by_key(|v| (v.started_at, v.link_id))
        .or_else(|| versions.iter().min_by_key(|v| v.link_id));
    let Some(holder) = holder else {
        return vec![];
    };

    versions
        .iter()
        .filter(|v| v.policy == Some(OverlapPolicy::FirstStarted) && !same_subscription(v, holder))
        .map(|v| v.link_id)
        .collect()
}

#[derive(QueryableByName)]
struct Row {
    #[diesel(sql_type = Integer)]
    link_id: i32,
    #[diesel(sql_type = Integer)]
    anime_id: i32,
    #[diesel(sql_type = Integer)]
    episode_no: i32,
    #[diesel(sql_type = Nullable<Integer>)]
    subscription_id: Option<i32>,
    #[diesel(sql_type = Nullable<Text>)]
    policy: Option<String>,
    #[diesel(sql_type = Nullable<Timestamp>)]
    started_at: Option<NaiveDateTime>,
}

/// 對所有有多個採用中版本的集數套用設定，被判定不採用的版本改為 resolved。
/// 回傳被改掉的連結（呼叫端要取消它們進行中的下載）。
pub fn apply_overlap_policies(conn: &mut PgConnection) -> QueryResult<Vec<i32>> {
    let rows: Vec<Row> = diesel::sql_query(
        "WITH adopted AS ( \
             SELECT l.* FROM anime_links l \
             WHERE l.link_status = 'active' AND (NOT l.filtered_flag OR l.manual_choice) \
         ) \
         SELECT a.link_id, a.anime_id, a.episode_no, s.subscription_id, s.overlap_policy AS policy, \
                (SELECT min(d.created_at) FROM downloads d \
                 WHERE d.link_id = a.link_id AND d.status NOT IN ('failed', 'cancelled')) AS started_at \
         FROM adopted a \
         LEFT JOIN raw_anime_items r ON r.item_id = a.raw_item_id \
         LEFT JOIN subscriptions s ON s.subscription_id = r.subscription_id \
         WHERE (a.anime_id, a.episode_no) IN ( \
             SELECT anime_id, episode_no FROM adopted GROUP BY 1, 2 HAVING count(*) > 1) \
         ORDER BY a.anime_id, a.episode_no, a.link_id",
    )
    .load(conn)?;

    let mut episodes: std::collections::BTreeMap<(i32, i32), Vec<Candidate>> = Default::default();
    for row in rows {
        episodes
            .entry((row.anime_id, row.episode_no))
            .or_default()
            .push(Candidate {
                link_id: row.link_id,
                subscription_id: row.subscription_id,
                policy: row.policy.as_deref().and_then(OverlapPolicy::parse),
                started_at: row.started_at,
            });
    }
    let mut aside: Vec<i32> = episodes.values().flat_map(|v| set_aside(v)).collect();
    aside.sort_unstable();
    aside.dedup();

    if !aside.is_empty() {
        diesel::update(
            crate::schema::anime_links::table
                .filter(crate::schema::anime_links::link_id.eq_any(&aside)),
        )
        .set((
            crate::schema::anime_links::link_status.eq("resolved"),
            crate::schema::anime_links::conflict_flag.eq(false),
        ))
        .execute(conn)?;
    }
    Ok(aside)
}

#[cfg(test)]
mod tests {
    use super::*;
    use OverlapPolicy::*;

    fn at(hour: u32) -> Option<NaiveDateTime> {
        chrono::NaiveDate::from_ymd_opt(2026, 12, 3)
            .unwrap()
            .and_hms_opt(hour, 0, 0)
    }

    fn v(
        link_id: i32,
        policy: Option<OverlapPolicy>,
        started_at: Option<NaiveDateTime>,
    ) -> Candidate {
        // 預設每個版本來自不同的訂閱
        in_sub(link_id, link_id, policy, started_at)
    }

    fn in_sub(
        subscription_id: i32,
        link_id: i32,
        policy: Option<OverlapPolicy>,
        started_at: Option<NaiveDateTime>,
    ) -> Candidate {
        Candidate {
            link_id,
            subscription_id: policy.map(|_| subscription_id),
            policy,
            started_at,
        }
    }

    #[test]
    fn versions_from_the_same_subscription_are_left_to_conflicts_and_filters() {
        // 同一個訂閱同一集出了繁體與簡體：交給衝突（AI 過濾規則），不由重疊設定挑
        assert!(set_aside(&[
            in_sub(1, 10, Some(FirstStarted), None),
            in_sub(1, 20, Some(FirstStarted), None),
        ])
        .is_empty());
        // 取代的訂閱自己的兩個版本都留下，只換掉別的訂閱的版本
        assert_eq!(
            set_aside(&[
                in_sub(1, 10, Some(FirstStarted), at(1)),
                in_sub(2, 20, Some(Replace), None),
                in_sub(2, 30, Some(Replace), None),
            ]),
            vec![10]
        );
        // 佔住的是同訂閱的版本時不讓開；別的訂閱的先開始先贏版本照樣讓開
        assert_eq!(
            set_aside(&[
                in_sub(1, 10, Some(FirstStarted), at(1)),
                in_sub(1, 20, Some(FirstStarted), None),
                in_sub(2, 30, Some(FirstStarted), None),
            ]),
            vec![30]
        );
    }

    #[test]
    fn a_new_version_does_not_take_an_episode_that_is_already_downloading() {
        // 舊訂閱的版本已在下載（或已在媒體庫），新訂閱的版本不採用
        assert_eq!(
            set_aside(&[
                v(10, Some(FirstStarted), at(1)),
                v(20, Some(FirstStarted), None)
            ]),
            vec![20]
        );
        // 舊版本是「每集問我」的訂閱也一樣：佔住的不動，先開始先贏的新版本讓開
        assert_eq!(
            set_aside(&[v(10, Some(Ask), at(1)), v(20, Some(FirstStarted), None)]),
            vec![20]
        );
    }

    #[test]
    fn when_nothing_has_started_the_earliest_version_holds_the_episode() {
        assert_eq!(
            set_aside(&[
                v(30, Some(FirstStarted), None),
                v(20, Some(FirstStarted), None)
            ]),
            vec![30]
        );
    }

    #[test]
    fn of_two_running_downloads_the_one_started_first_stays() {
        assert_eq!(
            set_aside(&[
                v(10, Some(FirstStarted), at(5)),
                v(20, Some(FirstStarted), at(2))
            ]),
            vec![10]
        );
    }

    #[test]
    fn a_replacing_subscription_takes_the_episode() {
        assert_eq!(
            set_aside(&[
                v(10, Some(FirstStarted), at(1)),
                v(20, Some(Replace), None),
                v(30, None, None)
            ]),
            vec![10, 30]
        );
        // 兩個取代的訂閱：最新出現的版本贏
        assert_eq!(
            set_aside(&[v(10, Some(Replace), at(1)), v(20, Some(Replace), None)]),
            vec![10]
        );
    }

    #[test]
    fn versions_of_subscriptions_that_ask_stay_in_conflict() {
        assert!(set_aside(&[v(10, Some(Ask), at(1)), v(20, Some(Ask), None)]).is_empty());
        assert!(set_aside(&[v(10, None, None), v(20, None, None)]).is_empty());
        // 佔住的是先開始先贏的版本，問我的版本留下 → 仍是衝突
        assert!(set_aside(&[v(10, Some(FirstStarted), at(1)), v(20, Some(Ask), None)]).is_empty());
    }

    mod with_db {
        use super::super::*;
        use crate::services::identity::test_db;

        #[derive(QueryableByName)]
        struct Id {
            #[diesel(sql_type = Integer)]
            id: i32,
        }

        fn insert(conn: &mut PgConnection, sql: &str) -> i32 {
            diesel::sql_query(sql).get_result::<Id>(conn).unwrap().id
        }

        fn status(conn: &mut PgConnection, link: i32) -> String {
            crate::schema::anime_links::table
                .find(link)
                .select(crate::schema::anime_links::link_status)
                .first(conn)
                .unwrap()
        }

        #[test]
        #[ignore = "needs DATABASE_TEST_URL"]
        fn each_subscription_policy_decides_its_overlapping_episodes() {
            let mut conn = test_db::conn();
            let sub = |conn: &mut PgConnection, policy: &str| {
                insert(conn, &format!("INSERT INTO subscriptions (fetcher_id, source_url, name, overlap_policy, created_at, updated_at) SELECT module_id, 'https://overlap-test-{policy}', '{policy}', '{policy}', now(), now() FROM service_modules LIMIT 1 RETURNING subscription_id AS id"))
            };
            let (old, first, replace, ask) = (
                sub(&mut conn, "ask"),
                sub(&mut conn, "first_started"),
                sub(&mut conn, "replace"),
                insert(&mut conn, "INSERT INTO subscriptions (fetcher_id, source_url, name, overlap_policy, created_at, updated_at) SELECT module_id, 'https://overlap-test-ask-2', 'ask2', 'ask', now(), now() FROM service_modules LIMIT 1 RETURNING subscription_id AS id"),
            );
            let work = insert(&mut conn, "INSERT INTO anime_works (title, created_at, updated_at) VALUES ('重疊測試', now(), now()) RETURNING work_id AS id");
            let season = insert(&mut conn, "INSERT INTO seasons (year, season, created_at) VALUES (2093, 'winter', now()) ON CONFLICT (year, season) DO UPDATE SET year = EXCLUDED.year RETURNING season_id AS id");
            let anime = insert(&mut conn, &format!("INSERT INTO animes (work_id, series_no, season_id, created_at, updated_at) VALUES ({work}, 1, {season}, now(), now()) RETURNING anime_id AS id"));
            let group = insert(&mut conn, "INSERT INTO subtitle_groups (group_name) VALUES ('重疊測試組') ON CONFLICT (group_name) DO UPDATE SET group_name = EXCLUDED.group_name RETURNING group_id AS id");
            let link = |conn: &mut PgConnection,
                        sub: i32,
                        ep: i32,
                        key: &str,
                        download: Option<&str>| {
                let item = insert(conn, &format!("INSERT INTO raw_anime_items (title, download_url, subscription_id, status, created_at) VALUES ('{key}', 'u-{key}', {sub}, 'parsed', now()) RETURNING item_id AS id"));
                let link = insert(conn, &format!("INSERT INTO anime_links (anime_id, group_id, episode_no, url, source_hash, raw_item_id) VALUES ({anime}, {group}, {ep}, 'u-{key}', 'overlap-test-{key}', {item}) RETURNING link_id AS id"));
                if let Some(status) = download {
                    insert(conn, &format!("INSERT INTO downloads (link_id, downloader_type, status) VALUES ({link}, 'qbittorrent', '{status}') RETURNING download_id AS id"));
                }
                link
            };

            // 第 1 集：舊版本已在媒體庫 → 先開始先贏的新版本不採用
            let in_library = link(&mut conn, old, 1, "old-1", Some("synced"));
            let late = link(&mut conn, first, 1, "first-1", None);
            // 第 2 集：取代的訂閱 → 舊版本不採用（下載要取消）
            let downloading = link(&mut conn, old, 2, "old-2", Some("downloading"));
            let replacing = link(&mut conn, replace, 2, "replace-2", None);
            // 第 3 集：舊版本下載失敗不算佔住；兩個都問我 → 仍是衝突
            let failed = link(&mut conn, old, 3, "old-3", Some("failed"));
            let asking = link(&mut conn, ask, 3, "ask-3", None);

            let aside = apply_overlap_policies(&mut conn).unwrap();
            assert!(aside.contains(&late) && aside.contains(&downloading));
            assert!(!aside
                .iter()
                .any(|id| [in_library, replacing, failed, asking].contains(id)));
            assert_eq!(status(&mut conn, late), "resolved");
            assert_eq!(status(&mut conn, downloading), "resolved");
            assert_eq!(status(&mut conn, replacing), "active");
            assert_eq!(status(&mut conn, asking), "active");
        }
    }

    #[test]
    fn policies_are_read_from_their_names() {
        assert_eq!(
            OverlapPolicy::ALL.map(OverlapPolicy::parse),
            [Some(FirstStarted), Some(Replace), Some(Ask)]
        );
        assert_eq!(OverlapPolicy::parse("parallel"), None);
    }
}
