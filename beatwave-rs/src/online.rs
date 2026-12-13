use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OnlineTrack {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_secs: u64,
    pub image_url: String,
    pub stream_url: String,
}

#[derive(Debug, Deserialize)]
struct SaavnApiResponse {
    data: Option<SaavnSearchData>,
}

#[derive(Debug, Deserialize)]
struct SaavnSearchData {
    results: Option<Vec<SaavnSong>>,
}

#[derive(Debug, Deserialize)]
struct SaavnSong {
    id: String,
    name: String,
    duration: Option<u64>,
    album: Option<SaavnAlbum>,
    artists: Option<SaavnArtists>,
    image: Option<Vec<SaavnQualityUrl>>,
    #[serde(rename = "downloadUrl")]
    download_url: Option<Vec<SaavnQualityUrl>>,
}

#[derive(Debug, Deserialize)]
struct SaavnAlbum {
    name: Option<String>,
}

#[derive(Debug, Deserialize)]
struct SaavnArtists {
    primary: Option<Vec<SaavnArtist>>,
}

#[derive(Debug, Deserialize)]
struct SaavnArtist {
    name: String,
}

#[derive(Debug, Deserialize)]
struct SaavnQualityUrl {
    quality: String,
    url: String,
}

fn html_unescape(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&#039;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
}

pub async fn search_online(query: &str) -> Result<Vec<OnlineTrack>, String> {
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(12))
        .build()
        .map_err(|e| e.to_string())?;

    let resp: SaavnApiResponse = client
        .get("https://saavn.dev/api/search/songs")
        .query(&[("query", query), ("limit", "25")])
        .send()
        .await
        .map_err(|e| format!("Network error: {e}"))?
        .json()
        .await
        .map_err(|e| format!("Parse error: {e}"))?;

    let songs = resp.data.and_then(|d| d.results).unwrap_or_default();
    let tracks = songs
        .into_iter()
        .filter_map(|s| {
            let stream_url = s
                .download_url
                .as_ref()
                .and_then(|urls| {
                    urls.iter()
                        .find(|u| u.quality == "320kbps")
                        .or_else(|| urls.iter().find(|u| u.quality == "160kbps"))
                        .or_else(|| urls.last())
                })
                .map(|u| u.url.clone())?;

            let image_url = s
                .image
                .as_ref()
                .and_then(|imgs| {
                    imgs.iter()
                        .find(|i| i.quality == "500x500")
                        .or_else(|| imgs.last())
                })
                .map(|i| i.url.clone())
                .unwrap_or_default();

            let artist = s
                .artists
                .and_then(|a| a.primary)
                .map(|list| {
                    list.into_iter()
                        .map(|x| html_unescape(&x.name))
                        .collect::<Vec<_>>()
                        .join(", ")
                })
                .filter(|a| !a.is_empty())
                .unwrap_or_else(|| "Unknown Artist".to_string());

            let album = s
                .album
                .and_then(|a| a.name)
                .map(|n| html_unescape(&n))
                .filter(|a| !a.is_empty())
                .unwrap_or_else(|| "Single".to_string());

            Some(OnlineTrack {
                id: s.id,
                title: html_unescape(&s.name),
                artist,
                album,
                duration_secs: s.duration.unwrap_or(0),
                image_url,
                stream_url,
            })
        })
        .collect();

    Ok(tracks)
}

pub fn cache_dir() -> PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("beatwave-rs")
        .join("cache")
}

pub async fn ensure_cached_audio(id: &str, url: &str) -> Result<PathBuf, String> {
    let dir = cache_dir();
    let _ = tokio::fs::create_dir_all(&dir).await;
    let file_path = dir.join(format!("{id}.m4a"));
    if file_path.exists() {
        return Ok(file_path);
    }

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(30))
        .build()
        .map_err(|e| e.to_string())?;

    let bytes = client
        .get(url)
        .send()
        .await
        .map_err(|e| format!("Stream fetch failed: {e}"))?
        .bytes()
        .await
        .map_err(|e| format!("Stream read failed: {e}"))?;

    tokio::fs::write(&file_path, &bytes)
        .await
        .map_err(|e| format!("Cache write failed: {e}"))?;

    Ok(file_path)
}

pub async fn fetch_image_bytes(url: &str) -> Option<Vec<u8>> {
    if url.is_empty() {
        return None;
    }
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(8))
        .build()
        .ok()?;
    let resp = client.get(url).send().await.ok()?;
    resp.bytes().await.ok().map(|b| b.to_vec())
}
