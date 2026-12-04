//! 修正版（V2）：字幕組發現做錯會重新發布同一集，標題多一個版本標記（`[03V2]`、`- 05v2`、`[v2]`）。
//!
//! - 過濾與解析一律用去掉版本標記的標題，所以 V1 的規則與解析器直接適用於 V2
//! - 同一集、去掉版本標記後標題完全相同的版本是同一個發布：版本號較大的取代較小的
//!   （包括手動指定的 V1、已在媒體庫的 V1），舊檔等新版本同步後移除（`version_replace`）

use std::borrow::Cow;

use diesel::prelude::*;
use diesel::sql_types::{Bool, Integer, Nullable, Text};
use regex::Regex;
use std::sync::LazyLock;

/// 集數後面緊接的版本（`03V2`、`05v2`）或獨立的 `[v2]`
static REVISION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)(\d)v([2-9])\b|\[v([2-9])\]").unwrap());

/// 去掉版本標記後的標題與版本號（沒有標記為 1）
pub fn split_revision(title: &str) -> (Cow<'_, str>, u32) {
    let revision = REVISION
        .captures_iter(title)
        .filter_map(|c| c.get(2).or_else(|| c.get(3)))
        .filter_map(|m| m.as_str().parse::<u32>().ok())
        .max()
        .unwrap_or(1);
    let stripped = REVISION.replace_all(title, |c: &regex::Captures| {
        c.get(1).map_or(String::new(), |d| d.as_str().to_string())
    });
    (stripped, revision)
}

/// 同一集的一個版本
#[derive(Debug, Clone, PartialEq)]
pub struct Version {
    pub link_id: i32,
    pub title: String,
    /// link_status 是 active
    pub active: bool,
    /// 採用中（active 且未被過濾，或手動指定）
    pub adopted: bool,
    pub manual: bool,
}

/// 一個發布改用較新的版本
#[derive(Debug, PartialEq)]
pub struct Decision {
    pub winner: i32,
    /// 舊版本是手動指定的 → 新版本也是
    pub manual: bool,
    pub losers: Vec<i32>,
}

/// 同一集的版本裡，需要改用較新版本的發布（已經是最新版本的不列出）
pub fn newer_revisions(versions: &[Version]) -> Vec<Decision> {
    let mut releases: std::collections::BTreeMap<String, Vec<(&Version, u32)>> = Default::default();
    for v in versions {
        let (stripped, revision) = split_revision(&v.title);
        releases
            .entry(stripped.into_owned())
            .or_default()
            .push((v, revision));
    }

    releases
        .into_values()
        .filter(|group| group.iter().any(|(v, _)| v.adopted))
        .filter_map(|group| {
            let (winner, top) = group
                .iter()
                .max_by_key(|(v, revision)| (*revision, v.link_id))
                .copied()?;
            let losers: Vec<&Version> = group
                .iter()
                .filter(|(v, _)| v.link_id != winner.link_id)
                .map(|(v, _)| *v)
                .collect();
            if top == 1 || losers.iter().all(|l| split_revision(&l.title).1 == top) {
                return None;
            }
            let manual = group.iter().any(|(v, _)| v.manual);
            let changes =
                !winner.active || (manual && !winner.manual) || losers.iter().any(|l| l.active);
            changes.then(|| Decision {
                winner: winner.link_id,
                manual,
                losers: losers.iter().map(|l| l.link_id).collect(),
            })
        })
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
    #[diesel(sql_type = Nullable<Text>)]
    title: Option<String>,
    #[diesel(sql_type = Bool)]
    active: bool,
    #[diesel(sql_type = Bool)]
    adopted: bool,
    #[diesel(sql_type = Bool)]
    manual: bool,
}

/// 有修正版的集數改用最新版本。回傳 (改用的新版本, 不再採用的舊版本)：
/// 新版本要派送，舊版本進行中的下載要取消。
pub fn apply_newer_revisions(conn: &mut PgConnection) -> QueryResult<(Vec<i32>, Vec<i32>)> {
    let rows: Vec<Row> = diesel::sql_query(
        "SELECT l.link_id, l.anime_id, l.episode_no, l.title, \
                l.link_status = 'active' AS active, \
                l.link_status = 'active' AND (NOT l.filtered_flag OR l.manual_choice) AS adopted, \
                l.manual_choice AS manual \
         FROM anime_links l \
         WHERE l.link_status IN ('active', 'resolved') \
           AND (l.anime_id, l.episode_no) IN ( \
               SELECT anime_id, episode_no FROM anime_links \
               WHERE title ~* '[0-9]v[2-9]\\M|\\[v[2-9]\\]') \
         ORDER BY l.anime_id, l.episode_no, l.link_id",
    )
    .load(conn)?;

    let mut episodes: std::collections::BTreeMap<(i32, i32), Vec<Version>> = Default::default();
    for row in rows {
        episodes
            .entry((row.anime_id, row.episode_no))
            .or_default()
            .push(Version {
                link_id: row.link_id,
                title: row.title.unwrap_or_default(),
                active: row.active,
                adopted: row.adopted,
                manual: row.manual,
            });
    }

    use crate::schema::anime_links::dsl as l;
    let (mut winners, mut losers) = (Vec::new(), Vec::new());
    for decision in episodes.values().flat_map(|v| newer_revisions(v)) {
        diesel::update(l::anime_links.find(decision.winner))
            .set((l::link_status.eq("active"), l::conflict_flag.eq(false)))
            .execute(conn)?;
        if decision.manual {
            // 手動指定的 V1 → V2 也是手動指定（不受過濾規則影響）
            diesel::update(l::anime_links.find(decision.winner))
                .set((l::manual_choice.eq(true), l::filtered_flag.eq(false)))
                .execute(conn)?;
        }
        diesel::update(l::anime_links.filter(l::link_id.eq_any(&decision.losers)))
            .set((
                l::link_status.eq("resolved"),
                l::manual_choice.eq(false),
                l::conflict_flag.eq(false),
            ))
            .execute(conn)?;
        winners.push(decision.winner);
        losers.extend(decision.losers);
    }
    Ok((winners, losers))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_marks_are_removed_and_read() {
        let cases = [
            (
                "[黑白字幕组]我的可爱对黑岩目高不管用 [03V2] [webRip] [AVC-8bit 1080P AAC] [繁日内嵌]",
                "[黑白字幕组]我的可爱对黑岩目高不管用 [03] [webRip] [AVC-8bit 1080P AAC] [繁日内嵌]",
                2,
            ),
            ("[LoliHouse] Show - 05v3 [WebRip 1080p]", "[LoliHouse] Show - 05 [WebRip 1080p]", 3),
            ("【动漫国字幕组】★剧场版[劣等生][BDRip][1080P][繁体][MP4][v2]", "【动漫国字幕组】★剧场版[劣等生][BDRip][1080P][繁体][MP4]", 2),
            ("[G] Show - 05 [1080p]", "[G] Show - 05 [1080p]", 1),
            // 不是版本標記：H.264、AVC、v1、10bit
            ("[G] Show [11] [AVC-8bit 1080P H264] [HEVC-10bit] v1", "[G] Show [11] [AVC-8bit 1080P H264] [HEVC-10bit] v1", 1),
        ];
        for (title, stripped, revision) in cases {
            assert_eq!(
                split_revision(title),
                (Cow::from(stripped), revision),
                "{title}"
            );
        }
    }

    fn version(link_id: i32, title: &str, active: bool, manual: bool) -> Version {
        Version {
            link_id,
            title: title.to_string(),
            active,
            adopted: active,
            manual,
        }
    }

    #[test]
    fn the_revision_replaces_the_first_release_even_when_chosen_by_hand() {
        let decisions = newer_revisions(&[
            version(1, "[G] Show [03] [繁日内嵌]", true, true),
            version(2, "[G] Show [03V2] [繁日内嵌]", true, false),
            version(3, "[G] Show [03] [简日内嵌]", false, false),
        ]);
        assert_eq!(
            decisions,
            vec![Decision {
                winner: 2,
                manual: true,
                losers: vec![1]
            }]
        );
    }

    #[test]
    fn a_revision_of_another_release_changes_nothing() {
        // 簡體出了 V2，但採用中的是繁體：簡體那組沒有採用中的版本，不動
        assert!(newer_revisions(&[
            version(1, "[G] Show [03] [繁日内嵌]", true, false),
            version(2, "[G] Show [03] [简日内嵌]", false, false),
            version(3, "[G] Show [03V2] [简日内嵌]", false, false),
        ])
        .is_empty());
    }

    #[test]
    fn a_revision_already_in_use_changes_nothing() {
        assert!(newer_revisions(&[
            version(1, "[G] Show [03] [繁日内嵌]", false, false),
            version(2, "[G] Show [03V2] [繁日内嵌]", true, true),
        ])
        .is_empty());
    }

    #[test]
    fn the_highest_revision_wins() {
        let d = newer_revisions(&[
            version(1, "[G] Show - 03", true, false),
            version(3, "[G] Show - 03v3", false, false),
            version(2, "[G] Show - 03v2", false, false),
        ]);
        assert_eq!(d.len(), 1);
        assert_eq!(d[0].winner, 3);
        assert_eq!(d[0].losers, vec![1, 2]);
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

        #[test]
        #[ignore = "needs DATABASE_TEST_URL"]
        fn a_revision_takes_over_its_episode() {
            let mut conn = test_db::conn();
            let work = insert(&mut conn, "INSERT INTO anime_works (title, created_at, updated_at) VALUES ('修正版測試', now(), now()) RETURNING work_id AS id");
            let season = insert(&mut conn, "INSERT INTO seasons (year, season, created_at) VALUES (2092, 'winter', now()) ON CONFLICT (year, season) DO UPDATE SET year = EXCLUDED.year RETURNING season_id AS id");
            let anime = insert(&mut conn, &format!("INSERT INTO animes (work_id, series_no, season_id, created_at, updated_at) VALUES ({work}, 1, {season}, now(), now()) RETURNING anime_id AS id"));
            let group = insert(&mut conn, "INSERT INTO subtitle_groups (group_name) VALUES ('修正版測試組') ON CONFLICT (group_name) DO UPDATE SET group_name = EXCLUDED.group_name RETURNING group_id AS id");
            let link = |conn: &mut PgConnection, title: &str, status: &str, manual: bool| {
                insert(conn, &format!("INSERT INTO anime_links (anime_id, group_id, episode_no, title, url, source_hash, link_status, manual_choice) VALUES ({anime}, {group}, 3, '{title}', 'u-{title}', 'revision-test-{title}', '{status}', {manual}) RETURNING link_id AS id"))
            };
            let v1 = link(&mut conn, "[G] S [03] [繁日内嵌]", "active", true);
            // V2 先前被手動指定規則設成不採用
            let v2 = link(&mut conn, "[G] S [03V2] [繁日内嵌]", "resolved", false);

            assert_eq!(
                apply_newer_revisions(&mut conn).unwrap(),
                (vec![v2], vec![v1])
            );
            let state = |conn: &mut PgConnection, id: i32| -> (String, bool) {
                use crate::schema::anime_links::dsl as l;
                l::anime_links
                    .find(id)
                    .select((l::link_status, l::manual_choice))
                    .first(conn)
                    .unwrap()
            };
            assert_eq!(state(&mut conn, v2), ("active".to_string(), true));
            assert_eq!(state(&mut conn, v1), ("resolved".to_string(), false));
            assert_eq!(
                apply_newer_revisions(&mut conn).unwrap(),
                (vec![], vec![]),
                "nothing changes twice"
            );
        }
    }
}
