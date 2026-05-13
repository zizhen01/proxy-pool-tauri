use std::{fs, thread, time::Duration};

use anyhow::{Context, Result};
use regex::Regex;
use reqwest::blocking::Client;
use scraper::{Html, Selector};
use serde_json::Value;

#[derive(Debug, Clone)]
pub struct Source {
    pub id: String,
    pub tier: String,
    pub kind: String,
    pub cfg: Value,
}

pub fn load_sources(path: &str) -> Result<Vec<Source>> {
    let content =
        fs::read_to_string(path).with_context(|| format!("failed to read sources file: {path}"))?;
    let root: Value = serde_json::from_str(&content).context("invalid sources json")?;
    let sources = root
        .get("sources")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();

    let mut out = Vec::new();
    for item in sources {
        if !item.get("enabled").and_then(Value::as_bool).unwrap_or(true) {
            continue;
        }
        let id = item
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_string();
        if id.is_empty() {
            continue;
        }
        let tier = item
            .get("tier")
            .and_then(Value::as_str)
            .unwrap_or("free")
            .trim()
            .to_lowercase();
        let kind = item
            .get("kind")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_string();

        out.push(Source {
            id,
            tier: if tier == "paid" {
                "paid".to_string()
            } else {
                "free".to_string()
            },
            kind,
            cfg: item,
        });
    }
    Ok(out)
}

fn iter_urls(source: &Value) -> Vec<String> {
    if let Some(urls) = source.get("urls").and_then(Value::as_array) {
        return urls
            .iter()
            .filter_map(Value::as_str)
            .map(ToString::to_string)
            .collect();
    }

    let templates: Vec<String> = source
        .get("url_templates")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .map(ToString::to_string)
                .collect()
        })
        .unwrap_or_default();

    let page_start = source
        .get("page_start")
        .and_then(Value::as_i64)
        .unwrap_or(1)
        .max(1);
    let page_end = source
        .get("page_end")
        .and_then(Value::as_i64)
        .unwrap_or(page_start)
        .max(page_start);

    let mut urls = Vec::new();
    for page in page_start..=page_end {
        for t in &templates {
            urls.push(t.replace("{page}", &page.to_string()));
        }
    }
    urls
}

pub fn fetch_source(client: &Client, source: &Source) -> Result<Vec<String>> {
    match source.kind.as_str() {
        "regex" => fetch_regex(client, &source.cfg),
        "json" => fetch_json(client, &source.cfg),
        "xpath" => fetch_xpath(client, &source.cfg),
        _ => Ok(Vec::new()),
    }
}

fn parse_td_index(xpath: &str, default_index: usize) -> usize {
    let re = Regex::new(r"td\[(\d+)\]").expect("hardcoded regex must compile");
    re.captures(xpath)
        .and_then(|caps| caps.get(1))
        .and_then(|m| m.as_str().parse::<usize>().ok())
        .filter(|v| *v >= 1)
        .unwrap_or(default_index)
}

fn parse_row_xpath_hint(row_xpath: &str) -> (Option<usize>, Option<String>, bool) {
    let table_index = Regex::new(r"\(//table\)\[(\d+)\]")
        .expect("hardcoded regex must compile")
        .captures(row_xpath)
        .and_then(|caps| caps.get(1))
        .and_then(|m| m.as_str().parse::<usize>().ok())
        .filter(|v| *v >= 1);

    let table_class = Regex::new(r"//table\[@class='([^']+)'\]")
        .expect("hardcoded regex must compile")
        .captures(row_xpath)
        .and_then(|caps| caps.get(1))
        .map(|m| m.as_str().trim().to_string())
        .filter(|v| !v.is_empty());

    let skip_header = row_xpath.contains("position()>1");
    (table_index, table_class, skip_header)
}

fn fetch_xpath(client: &Client, source: &Value) -> Result<Vec<String>> {
    let timeout_secs = source.get("timeout").and_then(Value::as_u64).unwrap_or(10);
    let sleep_secs = source.get("sleep").and_then(Value::as_f64).unwrap_or(0.0);
    let row_xpath = source
        .get("row_xpath")
        .and_then(Value::as_str)
        .unwrap_or("//table//tr");
    let ip_xpath = source
        .get("ip_xpath")
        .and_then(Value::as_str)
        .unwrap_or("./td[1]/text()");
    let port_xpath = source
        .get("port_xpath")
        .and_then(Value::as_str)
        .unwrap_or("./td[2]/text()");

    let ip_col = parse_td_index(ip_xpath, 1);
    let port_col = parse_td_index(port_xpath, 2);
    let (table_index, table_class, skip_header) = parse_row_xpath_hint(row_xpath);

    let table_selector = Selector::parse("table").expect("hardcoded selector must compile");
    let row_selector = Selector::parse("tr").expect("hardcoded selector must compile");
    let cell_selector = Selector::parse("td").expect("hardcoded selector must compile");

    let mut out = Vec::new();
    for url in iter_urls(source) {
        let html = client
            .get(&url)
            .timeout(Duration::from_secs(timeout_secs.max(1)))
            .send()
            .with_context(|| format!("request failed: {url}"))?
            .text()
            .with_context(|| format!("read body failed: {url}"))?;

        let doc = Html::parse_document(&html);

        let mut selected_tables = Vec::new();
        for table in doc.select(&table_selector) {
            if let Some(expected_class) = table_class.as_ref() {
                let class_attr = table.value().attr("class").unwrap_or("");
                let classes = class_attr.split_whitespace();
                if !classes.into_iter().any(|c| c == expected_class) {
                    continue;
                }
            }
            selected_tables.push(table);
        }

        let tables: Vec<_> = if let Some(idx) = table_index {
            selected_tables
                .into_iter()
                .nth(idx.saturating_sub(1))
                .into_iter()
                .collect()
        } else {
            selected_tables
        };

        for table in tables {
            for (row_idx, row) in table.select(&row_selector).enumerate() {
                if skip_header && row_idx == 0 {
                    continue;
                }
                let cells: Vec<_> = row.select(&cell_selector).collect();
                if cells.len() < ip_col.max(port_col) {
                    continue;
                }
                let ip = cells[ip_col - 1]
                    .text()
                    .collect::<String>()
                    .trim()
                    .to_string();
                let port = cells[port_col - 1]
                    .text()
                    .collect::<String>()
                    .trim()
                    .to_string();
                if !ip.is_empty() && !port.is_empty() {
                    out.push(format!("{ip}:{port}"));
                }
            }
        }

        if sleep_secs > 0.0 {
            thread::sleep(Duration::from_secs_f64(sleep_secs));
        }
    }

    Ok(out)
}

fn fetch_regex(client: &Client, source: &Value) -> Result<Vec<String>> {
    let pattern = source
        .get("pattern")
        .and_then(Value::as_str)
        .context("regex source missing pattern")?;
    let re = Regex::new(pattern).with_context(|| format!("invalid regex pattern: {pattern}"))?;

    let timeout_secs = source.get("timeout").and_then(Value::as_u64).unwrap_or(10);
    let sleep_secs = source.get("sleep").and_then(Value::as_f64).unwrap_or(0.0);

    let mut out = Vec::new();
    for url in iter_urls(source) {
        let text = client
            .get(&url)
            .timeout(Duration::from_secs(timeout_secs.max(1)))
            .send()
            .with_context(|| format!("request failed: {url}"))?
            .text()
            .with_context(|| format!("read body failed: {url}"))?;

        for caps in re.captures_iter(&text) {
            if let (Some(ip), Some(port)) = (caps.get(1), caps.get(2)) {
                out.push(format!("{}:{}", ip.as_str().trim(), port.as_str().trim()));
            }
        }
        if sleep_secs > 0.0 {
            thread::sleep(Duration::from_secs_f64(sleep_secs));
        }
    }
    Ok(out)
}

fn fetch_json(client: &Client, source: &Value) -> Result<Vec<String>> {
    let timeout_secs = source.get("timeout").and_then(Value::as_u64).unwrap_or(10);
    let sleep_secs = source.get("sleep").and_then(Value::as_f64).unwrap_or(0.0);
    let value_field = source
        .get("value_field")
        .and_then(Value::as_str)
        .context("json source missing value_field")?;

    let data_path: Vec<String> = source
        .get("data_path")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .map(ToString::to_string)
                .collect()
        })
        .unwrap_or_default();

    let mut out = Vec::new();
    for url in iter_urls(source) {
        let mut cursor: Value = client
            .get(&url)
            .timeout(Duration::from_secs(timeout_secs.max(1)))
            .send()
            .with_context(|| format!("request failed: {url}"))?
            .json()
            .with_context(|| format!("parse json failed: {url}"))?;

        for key in &data_path {
            cursor = match cursor.get(key) {
                Some(v) => v.clone(),
                None => Value::Null,
            };
            if cursor.is_null() {
                break;
            }
        }

        if let Some(items) = cursor.as_array() {
            for item in items {
                if let Some(v) = item.get(value_field).and_then(Value::as_str) {
                    let value = v.trim();
                    if !value.is_empty() {
                        out.push(value.to_string());
                    }
                }
            }
        }
        if sleep_secs > 0.0 {
            thread::sleep(Duration::from_secs_f64(sleep_secs));
        }
    }
    Ok(out)
}
