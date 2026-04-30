use crate::error::{Error, Result};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WebSearchOptions {
    pub query: String,
    pub engine: Option<String>,
    pub num_results: Option<u32>,
    pub safe_search: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WebSearchResult {
    pub results: Vec<SearchResult>,
    pub query: String,
    pub total_results: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchResult {
    pub title: String,
    pub url: String,
    pub snippet: String,
    pub domain: String,
}

pub struct WebSearchTool {
    api_key: Option<String>,
    allowed_engines: Vec<String>,
}

impl WebSearchTool {
    pub fn new() -> Self {
        Self {
            api_key: None,
            allowed_engines: vec![
                "bing".to_string(),
                "duckduckgo".to_string(),
                "google".to_string(),
            ],
        }
    }

    pub fn with_api_key(mut self, api_key: String) -> Self {
        self.api_key = Some(api_key);
        self
    }

    pub fn with_allowed_engines(mut self, engines: Vec<String>) -> Self {
        self.allowed_engines = engines;
        self
    }

    pub fn web_search(&self, options: &WebSearchOptions) -> Result<WebSearchResult> {
        if options.query.trim().is_empty() {
            return Err(Error::IoError("Query cannot be empty".to_string()));
        }

        let num_results = options.num_results.unwrap_or(10).min(50);
        let safe_search = options.safe_search.unwrap_or(true);

        let engine = options
            .engine
            .as_ref()
            .map(|e| e.to_lowercase())
            .unwrap_or_else(|| "bing".to_string());

        if !self.allowed_engines.contains(&engine) {
            return Err(Error::PermissionDenied(format!(
                "Search engine '{}' is not allowed. Allowed: {:?}",
                engine, self.allowed_engines
            )));
        }

        let results = self.perform_search(&options.query, &engine, num_results, safe_search)?;
        Ok(WebSearchResult {
            total_results: Some(results.len() as u32),
            results,
            query: options.query.clone(),
        })
    }

    fn perform_search(
        &self,
        query: &str,
        engine: &str,
        num_results: u32,
        safe_search: bool,
    ) -> Result<Vec<SearchResult>> {
        match engine {
            "bing" => Self::bing_search(query, num_results, safe_search),
            "duckduckgo" => Self::duckduckgo_search(query, num_results),
            "google" => self.google_search(query, num_results, safe_search),
            _ => Err(Error::IoError(format!(
                "Unsupported search engine '{engine}'"
            ))),
        }
    }

    fn bing_search(query: &str, num_results: u32, safe_search: bool) -> Result<Vec<SearchResult>> {
        let response = reqwest::blocking::Client::new()
            .get("https://www.bing.com/search")
            .query(&[
                ("q", query),
                ("format", "rss"),
                ("adlt", if safe_search { "strict" } else { "off" }),
            ])
            .timeout(std::time::Duration::from_secs(10))
            .send()
            .and_then(reqwest::blocking::Response::error_for_status)
            .and_then(reqwest::blocking::Response::text)
            .map_err(|e| Error::IoError(format!("Bing search failed: {}", e.without_url())))?;
        parse_bing_feed(&response, num_results)
    }

    fn duckduckgo_search(query: &str, num_results: u32) -> Result<Vec<SearchResult>> {
        let url = format!(
            "https://api.duckduckgo.com/?q={}&format=json&pretty=1",
            urlencoding::encode(query)
        );

        let response = reqwest::blocking::Client::new()
            .get(&url)
            .timeout(std::time::Duration::from_secs(10))
            .send()
            .map_err(|e| Error::IoError(format!("Search request failed: {}", e)))?;

        if !response.status().is_success() {
            return Err(Error::IoError(format!(
                "Search request failed with status: {}",
                response.status()
            )));
        }
        let json: serde_json::Value = serde_json::from_reader(response)
            .map_err(|e| Error::IoError(format!("Failed to parse search response: {}", e)))?;

        let related = json["RelatedTopics"].as_array().into_iter().flatten();
        Ok(related
            .flat_map(|item| match item["Topics"].as_array() {
                Some(topics) => topics.as_slice(),
                None => std::slice::from_ref(item),
            })
            .filter_map(|item| {
                let title = item["Text"].as_str()?;
                let url = item["FirstURL"].as_str()?;
                search_result(title, url, title)
            })
            .take(num_results as usize)
            .collect())
    }

    fn google_search(
        &self,
        query: &str,
        num_results: u32,
        safe_search: bool,
    ) -> Result<Vec<SearchResult>> {
        let api_key = self
            .api_key
            .clone()
            .or_else(|| std::env::var("CHATBOT_GOOGLE_SEARCH_API_KEY").ok())
            .filter(|key| !key.trim().is_empty());
        let engine_id = std::env::var("CHATBOT_GOOGLE_SEARCH_ENGINE_ID")
            .ok()
            .filter(|id| !id.trim().is_empty());
        let (Some(api_key), Some(engine_id)) = (api_key, engine_id) else {
            return Err(Error::IoError(
                "Google search requires CHATBOT_GOOGLE_SEARCH_API_KEY and CHATBOT_GOOGLE_SEARCH_ENGINE_ID".to_string(),
            ));
        };
        if num_results == 0 {
            return Ok(Vec::new());
        }
        let count = num_results.min(10).to_string();

        let response = reqwest::blocking::Client::new()
            .get("https://www.googleapis.com/customsearch/v1")
            .query(&[
                ("q", query),
                ("key", &api_key),
                ("cx", &engine_id),
                ("num", &count),
                ("safe", if safe_search { "active" } else { "off" }),
            ])
            .timeout(std::time::Duration::from_secs(10))
            .send()
            .and_then(reqwest::blocking::Response::error_for_status)
            .map_err(|e| Error::IoError(format!("Google search failed: {}", e.without_url())))?;
        let json: serde_json::Value = serde_json::from_reader(response)
            .map_err(|e| Error::IoError(format!("Failed to parse search response: {}", e)))?;

        Ok(json["items"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|item| {
                search_result(
                    item["title"].as_str()?,
                    item["link"].as_str()?,
                    item["snippet"].as_str().unwrap_or_default(),
                )
            })
            .take(num_results as usize)
            .collect())
    }
}

fn parse_bing_feed(xml: &str, num_results: u32) -> Result<Vec<SearchResult>> {
    #[derive(Deserialize)]
    struct Feed {
        channel: Channel,
    }

    #[derive(Deserialize)]
    struct Channel {
        #[serde(rename = "item", default)]
        items: Vec<Item>,
    }

    #[derive(Deserialize)]
    struct Item {
        #[serde(default)]
        title: String,
        #[serde(default)]
        link: String,
        #[serde(default)]
        description: String,
    }

    let feed: Feed = quick_xml::de::from_str(xml)
        .map_err(|e| Error::IoError(format!("Invalid Bing search feed: {e}")))?;
    Ok(feed
        .channel
        .items
        .iter()
        .filter_map(|item| search_result(&item.title, &item.link, &item.description))
        .take(num_results as usize)
        .collect())
}

fn search_result(title: &str, url: &str, snippet: &str) -> Option<SearchResult> {
    let parsed = url::Url::parse(url).ok()?;
    if !matches!(parsed.scheme(), "https" | "http") || title.trim().is_empty() {
        return None;
    }
    Some(SearchResult {
        title: title.chars().take(200).collect(),
        url: url.to_owned(),
        snippet: snippet.chars().take(300).collect(),
        domain: parsed.host_str()?.to_owned(),
    })
}

impl Default for WebSearchTool {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_web_search_tool_new() {
        let tool = WebSearchTool::new();
        assert!(tool.api_key.is_none());
    }

    #[test]
    fn test_web_search_empty_query() {
        let tool = WebSearchTool::new();
        let result = tool.web_search(&WebSearchOptions {
            query: "".to_string(),
            engine: None,
            num_results: None,
            safe_search: None,
        });
        assert!(result.is_err());
    }

    #[test]
    fn google_search_requires_google_credentials() {
        let tool = WebSearchTool::new().with_api_key(String::new());
        let error = tool
            .web_search(&WebSearchOptions {
                query: "rust programming".to_string(),
                engine: Some("google".to_string()),
                num_results: None,
                safe_search: None,
            })
            .unwrap_err();
        assert!(error.to_string().contains("Google search requires"));
    }

    #[test]
    fn test_web_search_disallowed_engine() {
        let tool = WebSearchTool::new();
        let result = tool.web_search(&WebSearchOptions {
            query: "test".to_string(),
            engine: Some("unsupported".to_string()),
            num_results: None,
            safe_search: None,
        });
        assert!(result.is_err());
    }

    #[test]
    fn keyless_default_respects_the_engine_allowlist() {
        let tool = WebSearchTool::new().with_allowed_engines(vec!["duckduckgo".to_string()]);
        let error = tool
            .web_search(&WebSearchOptions {
                query: "test".to_string(),
                engine: None,
                num_results: None,
                safe_search: None,
            })
            .unwrap_err();
        assert!(matches!(error, Error::PermissionDenied(_)));
        assert!(error.to_string().contains("bing"));
    }

    #[test]
    fn bing_feed_uses_primary_urls_respects_limits_and_surfaces_malformed_feeds() {
        let xml = r#"<rss xmlns:bing="http://www.bing.com/rss/">
          <channel><title>search</title>
            <item><title>Invalid URL</title><link>abc</link></item>
            <item><title>Rust &amp; Cargo</title><link>https://doc.rust-lang.org/cargo/</link>
              <description><![CDATA[Rust package manager]]></description><bing:News>ignored</bing:News></item>
            <item><title>Rust book</title><link>https://doc.rust-lang.org/book/</link></item>
          </channel></rss>"#;
        let results = parse_bing_feed(xml, 1).unwrap();
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].title, "Rust & Cargo");
        assert_eq!(results[0].domain, "doc.rust-lang.org");
        assert_eq!(results[0].snippet, "Rust package manager");
        assert!(parse_bing_feed("<html>Retry later</html>", 10).is_err());
    }
}
