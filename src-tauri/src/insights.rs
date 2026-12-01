//! Facts only your own clients know, read while an account is signed in:
//! Riot ID, region, bans, and League rank decay.

use crate::riot::local_api::{now_ms, LocalApi, Lockfile, SignedInUser};
use crate::riot::paths;
use crate::vault::{Account, Decay, Vault};
use serde_json::Value;

/// Banked days per queue for Diamond and above; `None` where the rank does not decay.
/// Returns `None` while the League client is still loading, so old data is kept.
pub fn decay_from(stats: &Value, now: u64) -> Option<Decay> {
    let queues = stats["queues"].as_array().filter(|q| !q.is_empty())?;
    let days = |kind: &str| -> Option<Option<u32>> {
        let high = queues.iter().find(|q| q["queueType"] == kind).filter(|q| {
            matches!(q["tier"].as_str(), Some("DIAMOND" | "MASTER" | "GRANDMASTER" | "CHALLENGER"))
        });
        match high {
            None => Some(None),
            Some(q) => {
                let d = q["warnings"]["daysUntilDecay"].as_i64()?;
                Some(u32::try_from(d).ok())
            }
        }
    };
    Some(Decay { solo_days: days("RANKED_SOLO_5x5")?, flex_days: days("RANKED_FLEX_SR")?, read_at: now })
}

async fn league_client() -> Option<LocalApi> {
    paths::league_lockfiles()
        .into_iter()
        .find_map(|p| Lockfile::parse(&std::fs::read_to_string(p).ok()?))
        .and_then(|l| LocalApi::new(&l).ok())
}

/// Updates the saved account matching the signed-in user. Returns true if something changed.
pub async fn capture(vault: &Vault, user: &SignedInUser) -> bool {
    let Some(username) = &user.username else { return false };
    let Some(account) = vault.list().into_iter().find(|a| a.username.eq_ignore_ascii_case(username)) else {
        return false;
    };
    let mut decay = None;
    if let Some(lcu) = league_client().await {
        // Only trust the League client if it is showing this same player.
        let me = lcu.get_json("/lol-summoner/v1/current-summoner").await;
        let name = me.as_ref().and_then(|m| Some(format!("{}#{}", m["gameName"].as_str()?, m["tagLine"].as_str()?)));
        if name.zip(user.riot_id.as_ref()).is_some_and(|(a, b)| a.eq_ignore_ascii_case(b)) {
            if let Some(stats) = lcu.get_json("/lol-ranked/v1/current-ranked-stats").await {
                decay = decay_from(&stats, now_ms());
            }
        }
    }
    vault.modify(&account.id, |a: &mut Account| apply(a, user, decay)).unwrap_or(false)
}

fn apply(a: &mut Account, user: &SignedInUser, decay: Option<Decay>) -> bool {
    let before = a.clone();
    if a.riot_id.is_none() {
        a.riot_id = user.riot_id.clone().filter(|id| id.contains('#'));
    }
    if a.region.is_none() {
        a.region = user.platform.as_deref().and_then(crate::ranks::region_from_platform).map(Into::into);
    }
    a.info.bans = user.bans.clone();
    a.info.checked_at = Some(now_ms());
    if decay.is_some() {
        a.info.decay = decay;
    }
    // `checked_at` alone is not worth redrawing for.
    let mut same = a.clone();
    same.info.checked_at = before.info.checked_at;
    same != before || before.info.checked_at.is_none()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn decay_only_for_high_tiers_and_waits_for_loading() {
        let q = |kind: &str, tier: &str, days: Value| json!({"queueType":kind,"tier":tier,"warnings":{"daysUntilDecay":days}});
        let d = decay_from(&json!({"queues":[q("RANKED_SOLO_5x5","DIAMOND",json!(12)), q("RANKED_FLEX_SR","GOLD",json!(-1))]}), 5).unwrap();
        assert_eq!((d.solo_days, d.flex_days, d.read_at), (Some(12), None, 5));
        assert!(decay_from(&json!({"queues":[]}), 5).is_none());
        assert!(decay_from(&json!({"queues":[q("RANKED_SOLO_5x5","MASTER",Value::Null)]}), 5).is_none());
    }
}
