//! Fetches a shared link and pulls out everything useful for finding a recipe:
//! captions/descriptions, structured recipe data (JSON-LD) and direct media URLs.

use crate::error::{Error, Result};
use once_cell::sync::Lazy;
use regex::Regex;
use scraper::{Html, Selector};
use serde_json::Value;
use std::time::Duration;
use url::Url;

const UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/126.0.0.0 Safari/537.36";

#[derive(Debug, Clone, Default)]
pub struct PageInfo {
    pub title: Option<String>,
    pub author: Option<String>,
    /// Candidate texts that may contain the recipe, best first.
    pub texts: Vec<String>,
    /// Direct audio/video URLs we might be able to download.
    pub media_urls: Vec<String>,
    /// A complete recipe found as schema.org JSON-LD: (title, ingredients, steps).
    pub structured: Option<(String, Vec<String>, Vec<String>)>,
}

pub fn build_client() -> Result<reqwest::Client> {
    let mut headers = reqwest::header::HeaderMap::new();
    headers.insert(
        reqwest::header::ACCEPT_LANGUAGE,
        "en-US,en;q=0.9,ar;q=0.8,fr;q=0.7".parse().unwrap(),
    );
    headers.insert(reqwest::header::ACCEPT, "text/html,application/xhtml+xml,*/*;q=0.8".parse().unwrap());
    Ok(reqwest::Client::builder()
        .user_agent(UA)
        .default_headers(headers)
        .cookie_store(true)
        .redirect(reqwest::redirect::Policy::limited(8))
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(60))
        .gzip(true)
        .build()?)
}

/// Pulls the first http(s) URL out of whatever the share sheet / clipboard gave us.
pub fn extract_url(input: &str) -> Option<String> {
    static RE: Lazy<Regex> = Lazy::new(|| Regex::new(r#"https?://[^\s<>"'“”]+"#).unwrap());
    RE.find(input).map(|m| {
        m.as_str()
            .trim_end_matches(|c: char| matches!(c, '.' | ',' | ')' | ']' | '!' | '?'))
            .to_string()
    })
}

pub async fn fetch_page(client: &reqwest::Client, url: &str) -> Result<PageInfo> {
    let parsed = Url::parse(url).map_err(|_| Error::BadUrl(url.to_string()))?;
    let resp = client.get(parsed.clone()).send().await?;
    let final_url = resp.url().clone();
    let status = resp.status();
    let html = resp.text().await?;
    if !status.is_success() && html.trim().is_empty() {
        return Err(Error::Http(format!("{} returned {}", final_url.host_str().unwrap_or("site"), status)));
    }
    let mut info = parse_html(&html, &final_url);

    let host = final_url.host_str().unwrap_or("").to_lowercase();
    if host.contains("tiktok.com") {
        if let Some(extra) = tiktok_oembed(client, final_url.as_str()).await {
            if let Some(t) = extra.0 {
                info.texts.insert(0, t);
            }
            if info.author.is_none() {
                info.author = extra.1;
            }
        }
    }
    Ok(info)
}

async fn tiktok_oembed(client: &reqwest::Client, url: &str) -> Option<(Option<String>, Option<String>)> {
    let mut u = Url::parse("https://www.tiktok.com/oembed").ok()?;
    u.query_pairs_mut().append_pair("url", url);
    let v: Value = client.get(u).send().await.ok()?.json().await.ok()?;
    Some((
        v.get("title").and_then(|t| t.as_str()).map(str::to_string),
        v.get("author_name").and_then(|t| t.as_str()).map(str::to_string),
    ))
}

// ------------------------------------------------------------------- parsing

fn meta(doc: &Html, key: &str) -> Option<String> {
    for attr in ["property", "name"] {
        if let Ok(sel) = Selector::parse(&format!("meta[{attr}=\"{key}\"]")) {
            if let Some(el) = doc.select(&sel).next() {
                if let Some(c) = el.value().attr("content") {
                    let c = c.trim();
                    if !c.is_empty() {
                        return Some(c.to_string());
                    }
                }
            }
        }
    }
    None
}

/// Instagram wraps captions: `12 likes, 3 comments - user on May 1, 2024: "caption".`
fn unwrap_social_description(s: &str) -> String {
    static IG_DESC: Lazy<Regex> =
        Lazy::new(|| Regex::new(r#"(?s)^[\d.,KkMm]+\s+(?:likes?|views?|comments?).*?\bon [A-Z][a-z]+ \d{1,2}, \d{4}:\s*["“](.*)["”]\.?\s*$"#).unwrap());
    static IG_TITLE: Lazy<Regex> = Lazy::new(|| Regex::new(r#"(?s)^.*? on Instagram:\s*["“](.*)["”]\s*$"#).unwrap());
    if let Some(c) = IG_DESC.captures(s) {
        return c[1].to_string();
    }
    if let Some(c) = IG_TITLE.captures(s) {
        return c[1].to_string();
    }
    s.to_string()
}

pub fn parse_html(html: &str, url: &Url) -> PageInfo {
    let doc = Html::parse_document(html);
    let mut info = PageInfo::default();

    let og_title = meta(&doc, "og:title");
    info.title = og_title
        .clone()
        .or_else(|| {
            Selector::parse("title")
                .ok()
                .and_then(|s| doc.select(&s).next().map(|e| e.text().collect::<String>().trim().to_string()))
        })
        .filter(|t| !t.is_empty());

    info.author = meta(&doc, "article:author").or_else(|| meta(&doc, "author"));

    let mut texts: Vec<String> = Vec::new();

    // 1. Structured data: a real schema.org Recipe wins outright.
    if let Ok(sel) = Selector::parse("script[type=\"application/ld+json\"]") {
        for el in doc.select(&sel) {
            let raw: String = el.text().collect();
            if let Ok(v) = serde_json::from_str::<Value>(raw.trim()) {
                collect_ld(&v, &mut info, &mut texts);
            }
        }
    }

    // 2. Platform specific blobs.
    if let Some(v) = script_json(&doc, "__UNIVERSAL_DATA_FOR_REHYDRATION__") {
        tiktok_from_state(&v, &mut info, &mut texts);
    }
    if let Some(v) = extract_json_after(html, "ytInitialPlayerResponse") {
        youtube_from_player(&v, &mut info, &mut texts);
    }

    // 3. Open Graph / meta descriptions.
    for key in ["og:description", "twitter:description", "description"] {
        if let Some(d) = meta(&doc, key) {
            texts.push(unwrap_social_description(&d));
        }
    }
    if let Some(t) = &og_title {
        let u = unwrap_social_description(t);
        if u != *t {
            texts.push(u);
        }
    }

    for key in ["og:video:secure_url", "og:video:url", "og:video", "twitter:player:stream"] {
        if let Some(v) = meta(&doc, key) {
            if v.starts_with("http") && !info.media_urls.contains(&v) {
                info.media_urls.push(v);
            }
        }
    }

    // Longest first, de-duplicated: captions with the full recipe are the longest.
    let mut seen = std::collections::HashSet::new();
    texts.retain(|t| !t.trim().is_empty() && seen.insert(t.trim().to_string()));
    texts.sort_by_key(|t| std::cmp::Reverse(t.len()));
    info.texts = texts;

    if info.title.is_none() {
        info.title = url.host_str().map(str::to_string);
    }
    info
}

fn script_json(doc: &Html, id: &str) -> Option<Value> {
    let sel = Selector::parse(&format!("script#{id}")).ok()?;
    let el = doc.select(&sel).next()?;
    let raw: String = el.text().collect();
    serde_json::from_str(raw.trim()).ok()
}

fn as_vec(v: &Value) -> Vec<&Value> {
    match v {
        Value::Array(a) => a.iter().collect(),
        other => vec![other],
    }
}

fn is_type(v: &Value, name: &str) -> bool {
    match v.get("@type") {
        Some(Value::String(s)) => s == name,
        Some(Value::Array(a)) => a.iter().any(|x| x.as_str() == Some(name)),
        _ => false,
    }
}

fn collect_ld(v: &Value, info: &mut PageInfo, texts: &mut Vec<String>) {
    match v {
        Value::Array(a) => a.iter().for_each(|x| collect_ld(x, info, texts)),
        Value::Object(o) => {
            if let Some(g) = o.get("@graph") {
                collect_ld(g, info, texts);
            }
            if is_type(v, "Recipe") && info.structured.is_none() {
                let name = o.get("name").and_then(|n| n.as_str()).unwrap_or("").to_string();
                let ing: Vec<String> = o
                    .get("recipeIngredient")
                    .map(|x| as_vec(x).iter().filter_map(|s| s.as_str()).map(|s| s.trim().to_string()).collect())
                    .unwrap_or_default();
                let mut steps = Vec::new();
                if let Some(ins) = o.get("recipeInstructions") {
                    collect_instructions(ins, &mut steps);
                }
                if !ing.is_empty() {
                    info.structured = Some((name, ing, steps));
                }
            }
            if is_type(v, "VideoObject") || is_type(v, "SocialMediaPosting") {
                for k in ["description", "articleBody", "caption"] {
                    if let Some(s) = o.get(k).and_then(|d| d.as_str()) {
                        texts.push(s.to_string());
                    }
                }
                if let Some(c) = o.get("contentUrl").and_then(|c| c.as_str()) {
                    if c.starts_with("http") && !info.media_urls.contains(&c.to_string()) {
                        info.media_urls.push(c.to_string());
                    }
                }
            }
        }
        _ => {}
    }
}

fn collect_instructions(v: &Value, out: &mut Vec<String>) {
    match v {
        Value::String(s) => {
            for line in s.lines() {
                let l = line.trim();
                if !l.is_empty() {
                    out.push(l.to_string());
                }
            }
        }
        Value::Array(a) => a.iter().for_each(|x| collect_instructions(x, out)),
        Value::Object(o) => {
            if let Some(items) = o.get("itemListElement") {
                collect_instructions(items, out);
            } else if let Some(t) = o.get("text").and_then(|t| t.as_str()) {
                out.push(t.trim().to_string());
            }
        }
        _ => {}
    }
}

fn find_key_strings(v: &Value, key: &str, out: &mut Vec<String>) {
    match v {
        Value::Object(o) => {
            for (k, val) in o {
                if k == key {
                    if let Some(s) = val.as_str() {
                        out.push(s.to_string());
                    }
                }
                find_key_strings(val, key, out);
            }
        }
        Value::Array(a) => a.iter().for_each(|x| find_key_strings(x, key, out)),
        _ => {}
    }
}

fn tiktok_from_state(v: &Value, info: &mut PageInfo, texts: &mut Vec<String>) {
    let item = v
        .pointer("/__DEFAULT_SCOPE__/webapp.video-detail/itemInfo/itemStruct")
        .cloned();
    if let Some(item) = item {
        if let Some(d) = item.get("desc").and_then(|d| d.as_str()) {
            texts.push(d.to_string());
        }
        if info.author.is_none() {
            info.author = item.pointer("/author/nickname").and_then(|a| a.as_str()).map(str::to_string);
        }
        if let Some(video) = item.get("video") {
            for k in ["playAddr", "downloadAddr"] {
                if let Some(u) = video.get(k).and_then(|u| u.as_str()) {
                    if !u.is_empty() && !info.media_urls.contains(&u.to_string()) {
                        info.media_urls.push(u.to_string());
                    }
                }
            }
        }
    } else {
        // Layout changed: fall back to a blind search.
        let mut found = Vec::new();
        find_key_strings(v, "playAddr", &mut found);
        find_key_strings(v, "downloadAddr", &mut found);
        for u in found {
            if u.starts_with("http") && !info.media_urls.contains(&u) {
                info.media_urls.push(u);
            }
        }
        let mut descs = Vec::new();
        find_key_strings(v, "desc", &mut descs);
        texts.extend(descs);
    }
}

fn youtube_from_player(v: &Value, info: &mut PageInfo, texts: &mut Vec<String>) {
    if let Some(d) = v.pointer("/videoDetails/shortDescription").and_then(|d| d.as_str()) {
        texts.push(d.to_string());
    }
    if let Some(t) = v.pointer("/videoDetails/title").and_then(|d| d.as_str()) {
        info.title = Some(t.to_string());
    }
    if info.author.is_none() {
        info.author = v.pointer("/videoDetails/author").and_then(|d| d.as_str()).map(str::to_string);
    }
    if let Some(fmts) = v.pointer("/streamingData/adaptiveFormats").and_then(|f| f.as_array()) {
        // Smallest audio-only stream with a plain URL (no signature cipher).
        let mut audio: Vec<(u64, String)> = fmts
            .iter()
            .filter(|f| f.get("mimeType").and_then(|m| m.as_str()).map_or(false, |m| m.starts_with("audio/mp4")))
            .filter_map(|f| {
                let url = f.get("url")?.as_str()?.to_string();
                let size = f
                    .get("contentLength")
                    .and_then(|c| c.as_str())
                    .and_then(|c| c.parse().ok())
                    .unwrap_or(u64::MAX);
                Some((size, url))
            })
            .collect();
        audio.sort();
        for (_, u) in audio.into_iter().take(1) {
            info.media_urls.push(u);
        }
    }
}

/// Finds `marker = {json}` in a page and returns the parsed object.
pub fn extract_json_after(html: &str, marker: &str) -> Option<Value> {
    let idx = html.find(marker)?;
    let rest = &html[idx + marker.len()..];
    let start = rest.find('{')?;
    // Only accept if `=` appears before the brace.
    if !rest[..start].contains('=') {
        return None;
    }
    let bytes = rest[start..].as_bytes();
    let (mut depth, mut in_str, mut esc) = (0i32, false, false);
    for (i, &b) in bytes.iter().enumerate() {
        if in_str {
            if esc {
                esc = false;
            } else if b == b'\\' {
                esc = true;
            } else if b == b'"' {
                in_str = false;
            }
            continue;
        }
        match b {
            b'"' => in_str = true,
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return serde_json::from_slice(&bytes[..=i]).ok();
                }
            }
            _ => {}
        }
    }
    None
}

// ------------------------------------------------------------------ download

/// Downloads a media file into memory (capped) so we can pull the audio out of it.
pub async fn download_media(
    client: &reqwest::Client,
    media_url: &str,
    referer: &str,
    max_bytes: u64,
    on_progress: &(dyn Fn(f32) + Send + Sync),
) -> Result<Vec<u8>> {
    use futures_util::StreamExt;
    let resp = client
        .get(media_url)
        .header(reqwest::header::REFERER, referer)
        .header(reqwest::header::RANGE, format!("bytes=0-{}", max_bytes.saturating_sub(1)))
        .timeout(Duration::from_secs(900))
        .send()
        .await?;
    if !(resp.status().is_success() || resp.status() == reqwest::StatusCode::PARTIAL_CONTENT) {
        return Err(Error::Http(format!("media download returned {}", resp.status())));
    }
    let total = resp.content_length();
    if let Some(t) = total {
        if t > max_bytes {
            return Err(Error::TooLarge);
        }
    }
    let mut buf: Vec<u8> = Vec::with_capacity(total.unwrap_or(4 << 20).min(max_bytes) as usize);
    let mut stream = resp.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk?;
        buf.extend_from_slice(&chunk);
        if buf.len() as u64 > max_bytes {
            return Err(Error::TooLarge);
        }
        if let Some(t) = total {
            on_progress((buf.len() as f32 / t as f32).min(1.0));
        }
    }
    if buf.is_empty() {
        return Err(Error::Http("empty media response".into()));
    }
    Ok(buf)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn u(s: &str) -> Url {
        Url::parse(s).unwrap()
    }

    #[test]
    fn finds_url_in_share_text() {
        let s = "Check this out https://vm.tiktok.com/ZMabc123/ amazing!";
        assert_eq!(extract_url(s).unwrap(), "https://vm.tiktok.com/ZMabc123/");
        assert_eq!(extract_url("see (https://example.com/a?b=1).").unwrap(), "https://example.com/a?b=1");
        assert!(extract_url("no link here").is_none());
    }

    #[test]
    fn instagram_og_tags() {
        let html = r#"<html><head>
        <meta property="og:title" content="chef_sara on Instagram: &quot;Best brownies. Ingredients: 200g chocolate, 100g butter, 2 eggs&quot;" />
        <meta property="og:description" content="1,204 likes, 33 comments - chef_sara on May 3, 2024: &quot;Best brownies. Ingredients: 200g chocolate, 100g butter, 2 eggs. Method: melt, mix, bake.&quot;." />
        <meta property="og:video" content="https://cdn.example.com/v.mp4" />
        </head><body></body></html>"#;
        let info = parse_html(html, &u("https://www.instagram.com/reel/abc/"));
        assert!(info.texts.iter().any(|t| t.starts_with("Best brownies. Ingredients: 200g chocolate, 100g butter, 2 eggs. Method")), "{:?}", info.texts);
        assert_eq!(info.media_urls, vec!["https://cdn.example.com/v.mp4"]);
    }

    #[test]
    fn json_ld_recipe() {
        let html = r#"<html><head><script type="application/ld+json">
        {"@context":"https://schema.org","@type":"Recipe","name":"Shakshuka",
         "recipeIngredient":["4 eggs","1 can tomatoes"],
         "recipeInstructions":[{"@type":"HowToStep","text":"Simmer the tomatoes."},{"@type":"HowToStep","text":"Crack in the eggs."}]}
        </script></head></html>"#;
        let info = parse_html(html, &u("https://blog.example.com/shakshuka"));
        let (name, ing, steps) = info.structured.unwrap();
        assert_eq!(name, "Shakshuka");
        assert_eq!(ing.len(), 2);
        assert_eq!(steps, vec!["Simmer the tomatoes.", "Crack in the eggs."]);
    }

    #[test]
    fn tiktok_rehydration_state() {
        let html = r#"<html><body><script id="__UNIVERSAL_DATA_FOR_REHYDRATION__" type="application/json">
        {"__DEFAULT_SCOPE__":{"webapp.video-detail":{"itemInfo":{"itemStruct":{
          "desc":"Quick fattoush 🥗 #lebanese","author":{"nickname":"Chef Rima"},
          "video":{"playAddr":"https://v16.tiktokcdn.com/play.mp4","downloadAddr":"https://v16.tiktokcdn.com/dl.mp4"}}}}}}
        </script></body></html>"#;
        let info = parse_html(html, &u("https://www.tiktok.com/@x/video/1"));
        assert!(info.texts.iter().any(|t| t.starts_with("Quick fattoush")));
        assert_eq!(info.author.as_deref(), Some("Chef Rima"));
        assert_eq!(info.media_urls.len(), 2);
    }

    #[test]
    fn youtube_player_response() {
        let html = r#"<script>var ytInitialPlayerResponse = {"videoDetails":{"title":"Perfect rice","author":"Cook","shortDescription":"Ingredients:\n1 cup rice\n2 cups water"},"streamingData":{"adaptiveFormats":[{"mimeType":"audio/mp4; codecs=\"mp4a.40.2\"","url":"https://rr.googlevideo.com/a.m4a","contentLength":"1000"},{"mimeType":"video/mp4","url":"https://rr.googlevideo.com/v.mp4"}]}};var x = 1;</script>"#;
        let info = parse_html(html, &u("https://www.youtube.com/watch?v=1"));
        assert_eq!(info.title.as_deref(), Some("Perfect rice"));
        assert!(info.texts.iter().any(|t| t.contains("1 cup rice")));
        assert_eq!(info.media_urls, vec!["https://rr.googlevideo.com/a.m4a"]);
    }
}
