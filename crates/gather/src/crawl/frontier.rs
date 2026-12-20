use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HostScope {
    SameHost,
    SameDomain,
    AnyHost,
}

impl HostScope {
    pub fn as_key(self) -> &'static str {
        match self {
            HostScope::SameHost => "same_host",
            HostScope::SameDomain => "same_domain",
            HostScope::AnyHost => "any_host",
        }
    }

    pub fn from_key(key: &str) -> Option<HostScope> {
        match key {
            "same_host" => Some(HostScope::SameHost),
            "same_domain" => Some(HostScope::SameDomain),
            "any_host" => Some(HostScope::AnyHost),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            HostScope::SameHost => "Same host",
            HostScope::SameDomain => "Same domain",
            HostScope::AnyHost => "Any host",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct CrawlPolicy {
    pub max_depth: u32,
    pub max_pages: usize,
    pub max_fanout: usize,
    pub scope: HostScope,
    pub seed_sitemap: bool,
    pub max_requests: usize,
    pub max_response_bytes: usize,
    pub max_total_bytes: usize,
    pub polite_delay: Duration,
    pub request_timeout: Duration,
}

impl Default for CrawlPolicy {
    fn default() -> Self {
        Self {
            max_depth: 1,
            max_pages: 25,
            max_fanout: 20,
            scope: HostScope::SameHost,
            seed_sitemap: false,
            max_requests: 32,
            max_response_bytes: 256 * 1024,
            max_total_bytes: 2 * 1024 * 1024,
            polite_delay: Duration::from_secs(1),
            request_timeout: Duration::from_secs(30),
        }
    }
}

pub struct Frontier {
    policy: CrawlPolicy,
    seed_host: String,
    queue: VecDeque<(String, u32)>,
    seen: HashSet<String>,
    fetched: usize,
}

impl Frontier {
    pub fn new(seed_url: &str, policy: CrawlPolicy) -> Self {
        let seed = normalize(seed_url);
        let seed_host = host_of(&seed).unwrap_or_default();
        let mut seen = HashSet::new();
        let mut queue = VecDeque::new();
        if is_http(&seed) && policy.max_pages > 0 {
            seen.insert(seed.clone());
            queue.push_back((seed, 0));
        }
        Self {
            policy,
            seed_host,
            queue,
            seen,
            fetched: 0,
        }
    }

    pub fn next(&mut self) -> Option<(String, u32)> {
        if self.fetched >= self.policy.max_pages {
            return None;
        }
        let item = self.queue.pop_front()?;
        self.fetched += 1;
        Some(item)
    }

    pub fn enqueue(&mut self, links: &[String], depth: u32) -> usize {
        let Some(child_depth) = depth.checked_add(1) else {
            return 0;
        };
        if child_depth > self.policy.max_depth {
            return 0;
        }
        let mut added = 0;
        for link in links {
            if added >= self.policy.max_fanout || self.seen.len() >= self.policy.max_pages {
                break;
            }
            let url = normalize(link);
            if !is_http(&url) || !self.in_scope(&url) || self.seen.contains(&url) {
                continue;
            }
            self.seen.insert(url.clone());
            self.queue.push_back((url, child_depth));
            added += 1;
        }
        added
    }

    pub fn enqueue_seeds(&mut self, urls: &[String]) -> usize {
        self.enqueue(urls, 0)
    }

    pub fn fetched(&self) -> usize {
        self.fetched
    }

    fn in_scope(&self, url: &str) -> bool {
        match self.policy.scope {
            HostScope::AnyHost => true,
            HostScope::SameHost => host_of(url).as_deref() == Some(self.seed_host.as_str()),
            HostScope::SameDomain => {
                host_of(url).is_some_and(|h| same_registrable_domain(&h, &self.seed_host))
            },
        }
    }
}

pub(crate) fn host_of(url: &str) -> Option<String> {
    url::Url::parse(url)
        .ok()?
        .host_str()
        .map(|h| h.to_ascii_lowercase())
}

pub(crate) fn origin_of(url: &str) -> Option<String> {
    Some(url::Url::parse(url).ok()?.origin().ascii_serialization())
}

pub(crate) fn robots_url(page_url: &str) -> Option<String> {
    url::Url::parse(page_url)
        .ok()?
        .join("/robots.txt")
        .ok()
        .map(|u| u.to_string())
}

pub(crate) fn sitemap_url(page_url: &str) -> Option<String> {
    url::Url::parse(page_url)
        .ok()?
        .join("/sitemap.xml")
        .ok()
        .map(|u| u.to_string())
}

pub(crate) fn path_of(page_url: &str) -> String {
    url::Url::parse(page_url)
        .map(|u| match u.query() {
            Some(query) => format!("{}?{query}", u.path()),
            None => u.path().to_string(),
        })
        .unwrap_or_else(|_| "/".to_string())
}

pub(crate) fn normalize(url: &str) -> String {
    match url::Url::parse(url) {
        Ok(mut u) => {
            u.set_fragment(None);
            u.to_string()
        },
        Err(_) => url.trim().to_string(),
    }
}

pub(crate) fn is_http(url: &str) -> bool {
    url::Url::parse(url)
        .map(|u| {
            matches!(u.scheme(), "http" | "https")
                && u.host_str().is_some()
                && u.username().is_empty()
                && u.password().is_none()
        })
        .unwrap_or(false)
}

pub(crate) fn same_registrable_domain(host: &str, seed_host: &str) -> bool {
    host == seed_host || host.ends_with(&format!(".{seed_host}"))
}
