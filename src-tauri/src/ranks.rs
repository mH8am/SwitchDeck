//! Public rank lookups by Riot ID. Only the Riot ID and region leave this computer.
//! LoL: OP.GG's public MCP server. TFT: OP.GG's public profile page.
//! Valorant: HenrikDev's API, with the user's own key.

use crate::vault::Rank;
use serde_json::{json, Map, Value};
use std::time::Duration;

const AGENT: &str = concat!("switchdeck/", env!("CARGO_PKG_VERSION"));
const MCP: &str = "https://mcp-api.op.gg/mcp";

/// Region codes offered in the UI (OP.GG's naming).
pub const REGIONS: &[&str] =
    &["euw", "eune", "na", "kr", "br", "lan", "las", "oce", "tr", "ru", "jp", "me", "sg", "ph", "th", "tw", "vn"];

/// Riot's platform id (from userinfo `region.id`, e.g. `euw1`) to our region code.
pub fn region_from_platform(platform: &str) -> Option<&'static str> {
    let code = match platform.to_ascii_lowercase().as_str() {
        "euw1" => "euw", "eun1" => "eune", "na1" => "na", "kr" => "kr", "br1" => "br", "la1" => "lan",
        "la2" => "las", "oc1" => "oce", "tr1" => "tr", "ru" => "ru", "jp1" => "jp", "me1" => "me",
        "sg2" => "sg", "ph2" => "ph", "th2" => "th", "tw2" => "tw", "vn2" => "vn",
        _ => return None,
    };
    Some(code)
}

fn valorant_shard(region: &str) -> &'static str {
    match region {
        "euw" | "eune" | "tr" | "ru" | "me" => "eu",
        "na" => "na",
        "br" => "br",
        "lan" | "las" => "latam",
        "kr" => "kr",
        _ => "ap",
    }
}

fn client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .user_agent(AGENT)
        .timeout(Duration::from_secs(25))
        .build()
        .map_err(|e| e.to_string())
}

fn net(e: reqwest::Error) -> String {
    if e.is_timeout() { "timed out".into() } else { "could not connect".into() }
}

fn status_error(code: u16) -> String {
    match code {
        404 => "Riot ID not found in this region".into(),
        401 | 403 => "access refused (check the API key)".into(),
        429 => "too many requests, try again in a few minutes".into(),
        c => format!("service error {c}"),
    }
}

fn title(word: &str) -> String {
    let mut c = word.chars();
    c.next().map(|f| f.to_uppercase().chain(c.flat_map(char::to_lowercase)).collect()).unwrap_or_default()
}

fn ladder_name(tier: &str, division: Option<&str>) -> String {
    let apex = ["MASTER", "GRANDMASTER", "CHALLENGER"].contains(&tier.to_ascii_uppercase().as_str());
    match division.filter(|_| !apex) {
        Some(d) => format!("{} {d}", title(tier)),
        None => title(tier),
    }
}

pub fn unranked(now: u64) -> Rank {
    Rank { name: "Unranked".into(), points: None, wins: None, losses: None, fetched_at: now }
}

// ---- League of Legends ----

/// OP.GG's MCP server answers in a compact `class X: a,b` + `X(1,"y",[..])` form.
/// Turns it back into JSON.
pub fn parse_compact(text: &str) -> Option<Value> {
    let mut classes = std::collections::HashMap::new();
    let mut body = "";
    for (i, line) in text.lines().enumerate() {
        if let Some((name, fields)) = line.strip_prefix("class ").and_then(|l| l.split_once(": ")) {
            classes.insert(name.to_string(), fields.split(',').map(|f| f.trim().to_string()).collect::<Vec<_>>());
        } else if !line.trim().is_empty() {
            body = &text[text.lines().take(i).map(|l| l.len() + 1).sum::<usize>()..];
            break;
        }
    }
    let mut rest = body.trim();
    value(&mut rest, &classes, 0)
}

fn value(s: &mut &str, classes: &std::collections::HashMap<String, Vec<String>>, depth: u8) -> Option<Value> {
    if depth > 16 {
        return None;
    }
    *s = s.trim_start();
    if s.starts_with('"') {
        let mut stream = serde_json::Deserializer::from_str(s).into_iter::<String>();
        let out = stream.next()?.ok()?;
        *s = &s[stream.byte_offset()..];
        return Some(Value::String(out));
    }
    if let Some(rest) = s.strip_prefix('[') {
        *s = rest;
        return list(s, ']', classes, depth).map(Value::Array);
    }
    let end = s.find(|c: char| matches!(c, ',' | ')' | ']' | '(')).unwrap_or(s.len());
    let token = s[..end].trim();
    if s[end..].starts_with('(') {
        let fields = classes.get(token)?;
        *s = &s[end + 1..];
        let items = list(s, ')', classes, depth)?;
        return Some(Value::Object(fields.iter().cloned().zip(items).collect::<Map<_, _>>()));
    }
    *s = &s[end..];
    serde_json::from_str(token).ok()
}

fn list(
    s: &mut &str,
    close: char,
    classes: &std::collections::HashMap<String, Vec<String>>,
    depth: u8,
) -> Option<Vec<Value>> {
    let mut out = Vec::new();
    loop {
        *s = s.trim_start();
        if let Some(rest) = s.strip_prefix(close) {
            *s = rest;
            return Some(out);
        }
        out.push(value(s, classes, depth + 1)?);
        *s = s.trim_start();
        if let Some(rest) = s.strip_prefix(',') {
            *s = rest;
        } else if !s.starts_with(close) {
            return None;
        }
    }
}

pub fn lol_rank_from(data: &Value, now: u64) -> Option<Rank> {
    let stats = data.pointer("/data/summoner/league_stats")?.as_array()?;
    let Some(solo) = stats.iter().find(|s| s["game_type"] == "SOLORANKED") else {
        return Some(unranked(now));
    };
    let Some(tier) = solo.pointer("/tier_info/tier").and_then(Value::as_str) else {
        return Some(unranked(now));
    };
    let division = solo.pointer("/tier_info/division").and_then(Value::as_u64);
    let roman = division.and_then(|d| ["I", "II", "III", "IV"].get((d as usize).checked_sub(1)?).copied());
    Some(Rank {
        name: ladder_name(tier, roman),
        points: solo.pointer("/tier_info/lp").and_then(Value::as_u64).map(|lp| format!("{lp} LP")),
        wins: solo["win"].as_u64(),
        losses: solo["lose"].as_u64(),
        fetched_at: now,
    })
}

async fn mcp_post(http: &reqwest::Client, session: Option<&str>, body: Value) -> Result<(Option<String>, String), String> {
    let mut req = http.post(MCP).header("Accept", "application/json, text/event-stream").json(&body);
    if let Some(id) = session {
        req = req.header("Mcp-Session-Id", id);
    }
    let resp = req.send().await.map_err(net)?;
    if !resp.status().is_success() {
        return Err(status_error(resp.status().as_u16()));
    }
    let id = resp.headers().get("mcp-session-id").and_then(|v| v.to_str().ok()).map(str::to_string);
    let mut text = resp.text().await.map_err(net)?;
    if text.starts_with("event:") || text.starts_with("data:") {
        text = text.lines().filter_map(|l| l.strip_prefix("data:")).next_back().unwrap_or_default().to_string();
    }
    Ok((id, text))
}

pub async fn lol(name: &str, tag: &str, region: &str, now: u64) -> Result<Rank, String> {
    let http = client()?;
    let (session, _) = mcp_post(&http, None, json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{
        "protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"switchdeck","version":env!("CARGO_PKG_VERSION")}}}))
    .await?;
    let call = json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"lol_get_summoner_profile","arguments":{
        "game_name": name, "tag_line": tag, "region": region.to_ascii_uppercase(), "client_app": AGENT,
        "desired_output_fields": [
            "data.summoner.{game_name,tagline}",
            "data.summoner.league_stats[].{game_type,win,lose}",
            "data.summoner.league_stats[].tier_info.{tier,division,lp}"]}}});
    let (_, text) = mcp_post(&http, session.as_deref(), call).await?;
    let reply: Value = serde_json::from_str(&text).map_err(|_| "unreadable reply")?;
    let content = reply
        .pointer("/result/content/0/text")
        .and_then(Value::as_str)
        .filter(|_| reply.pointer("/result/isError") != Some(&Value::Bool(true)))
        .ok_or("Riot ID not found, or OP.GG could not answer")?;
    parse_compact(content).and_then(|d| lol_rank_from(&d, now)).ok_or_else(|| "OP.GG changed its reply format".into())
}

// ---- Teamfight Tactics ----

/// Finds the current season's ranked TFT entry in OP.GG's page data.
pub fn tft_rank_from(page: &str, now: u64) -> Option<Rank> {
    let mut text = page.to_string();
    while text.contains("\\\"") {
        text = text.replace("\\\\\"", "\\\"").replace("\\\"", "\"");
    }
    let at = text.find(r#""season":{"status":"#)? + r#""season":"#.len();
    let season: Value = serde_json::Deserializer::from_str(&text[at..]).into_iter().next()?.ok()?;
    // "empty" = no ranked games this set; anything else but "ready" is not an answer.
    if !matches!(season["status"].as_str(), Some("ready" | "empty")) {
        return None;
    }
    let entry = season["ranks"].as_array()?.iter().find(|r| r["queueType"] == "RANKED_TFT");
    let Some((entry, tier)) = entry.and_then(|e| Some((e, e["tier"].as_str()?))) else {
        return Some(unranked(now));
    };
    Some(Rank {
        name: ladder_name(tier, entry["division"].as_str()),
        points: entry["points"].as_u64().map(|lp| format!("{lp} LP")),
        wins: None,
        losses: None,
        fetched_at: now,
    })
}

fn url_with(base: &str, segments: &[&str]) -> Result<reqwest::Url, String> {
    let mut url = reqwest::Url::parse(base).map_err(|e| e.to_string())?;
    url.path_segments_mut().map_err(|_| "bad address")?.extend(segments);
    Ok(url)
}

pub async fn tft(name: &str, tag: &str, region: &str, now: u64) -> Result<Rank, String> {
    let url = url_with("https://op.gg/tft/summoners", &[region, &format!("{name}-{tag}")])?;
    let resp = client()?.get(url).header("Accept-Language", "en-US,en").send().await.map_err(net)?;
    if !resp.status().is_success() {
        return Err(status_error(resp.status().as_u16()));
    }
    tft_rank_from(&resp.text().await.map_err(net)?, now).ok_or_else(|| "OP.GG changed its page format".into())
}

// ---- Valorant ----

pub fn valorant_rank_from(body: &Value, now: u64) -> Option<Rank> {
    let current = body.pointer("/data/current")?;
    let name = current.pointer("/tier/name")?.as_str()?;
    if name.eq_ignore_ascii_case("unrated") || name.eq_ignore_ascii_case("unranked") {
        return Some(unranked(now));
    }
    Some(Rank {
        name: name.to_string(),
        points: current["rr"].as_u64().map(|rr| format!("{rr} RR")),
        wins: None,
        losses: None,
        fetched_at: now,
    })
}

pub async fn valorant(name: &str, tag: &str, region: &str, key: &str, now: u64) -> Result<Rank, String> {
    let url = url_with("https://api.henrikdev.xyz/valorant/v3/mmr", &[valorant_shard(region), "pc", name, tag])?;
    let resp = client()?.get(url).header("Authorization", key).send().await.map_err(net)?;
    if !resp.status().is_success() {
        return Err(status_error(resp.status().as_u16()));
    }
    let body: Value = resp.json().await.map_err(net)?;
    valorant_rank_from(&body, now).ok_or_else(|| "unexpected reply".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_opgg_compact_reply() {
        // Shape captured from the live server.
        let text = "class LolGetSummonerProfile: data\nclass Data: summoner\nclass Summoner: game_name,tagline,league_stats\nclass LeagueStat: game_type,tier_info,win,lose\nclass TierInfo: tier,division,lp\n\nLolGetSummonerProfile(Data(Summoner(\"A (b), c\",\"KR1\",[LeagueStat(\"SOLORANKED\",TierInfo(\"DIAMOND\",1,75),448,371),LeagueStat(\"FLEXRANKED\",TierInfo(null,null,null),null,null)])))";
        let data = parse_compact(text).unwrap();
        assert_eq!(data.pointer("/data/summoner/game_name").unwrap(), "A (b), c");
        let r = lol_rank_from(&data, 7).unwrap();
        assert_eq!((r.name.as_str(), r.points.as_deref(), r.wins), ("Diamond I", Some("75 LP"), Some(448)));
        assert!(parse_compact("class A: b\n\nA(").is_none());
    }

    #[test]
    fn reads_current_tft_season_not_history() {
        let page = r#"x \"previousSeasons\":[{\"ranks\":[{\"queueType\":\"RANKED_TFT\",\"tier\":\"SILVER\"}]}] \"season\":{\"status\":\"ready\",\"ranks\":[{\"queueType\":\"RANKED_TFT\",\"tier\":\"EMERALD\",\"division\":\"III\",\"points\":54}]} y"#;
        let r = tft_rank_from(page, 1).unwrap();
        assert_eq!((r.name.as_str(), r.points.as_deref()), ("Emerald III", Some("54 LP")));
        let none = r#"\"season\":{\"status\":\"empty\",\"ranks\":[{\"queueType\":\"RANKED_TFT\",\"tier\":null}]}"#;
        assert_eq!(tft_rank_from(none, 1).unwrap().name, "Unranked");
        assert!(tft_rank_from("<html>blocked</html>", 1).is_none(), "never call an unreadable page Unranked");
    }

    #[test]
    fn reads_valorant_and_maps_regions() {
        let body = json!({"data":{"current":{"tier":{"id":18,"name":"Diamond 1"},"rr":38}}});
        let r = valorant_rank_from(&body, 1).unwrap();
        assert_eq!((r.name.as_str(), r.points.as_deref()), ("Diamond 1", Some("38 RR")));
        assert_eq!((valorant_shard("euw"), valorant_shard("las"), valorant_shard("oce")), ("eu", "latam", "ap"));
        assert_eq!(region_from_platform("EUW1"), Some("euw"));
        assert!(REGIONS.contains(&region_from_platform("na1").unwrap()));
    }

    /// Real lookups for a public pro account: `cargo test live_ranks -- --ignored --nocapture`
    #[tokio::test]
    #[ignore]
    async fn live_ranks() {
        println!("lol: {:?}", lol("Hide on bush", "KR1", "kr", 0).await);
        println!("tft: {:?}", tft("Hide on bush", "KR1", "kr", 0).await);
    }
}
