//! What a link to the game looks like before anyone opens it: the title, text and picture
//! that Discord, Reddit, iMessage and search results show, and the files that tell search
//! engines what to read. An invite link (`/?room=K7MQX`) gets its own words, since the person
//! it lands on hasn't heard of the game yet and only knows a friend sent it.

use axum::extract::{Host, RawQuery};
use axum::http::{header, HeaderMap, Uri};
use axum::response::{IntoResponse, Redirect, Response};

const TITLE: &str = "A Journey in the Dark";
const DESCRIPTION: &str = "Explore freely until an orc spots you, then it's turns. \
Throw your friend into the fight. A co-op roguelike you play in your browser.";

const INVITE_TITLE: &str = "A dwarf wants you in their dungeon";
const INVITE_DESCRIPTION: &str = "Your friend went down into the dark and saved you a spot. \
Open the link and you're in. They'd rather not face the orcs alone.";

/// The page with its share tags filled in. Every address in them is whole (`https://...`),
/// because a site making a link preview doesn't work them out from the page's own address.
pub fn fill(page: &str, site: &str, invite: Option<&str>) -> String {
    let (title, description, url) = match invite {
        Some(room) => (INVITE_TITLE, INVITE_DESCRIPTION, format!("{site}/?room={room}")),
        None => (TITLE, DESCRIPTION, format!("{site}/")),
    };
    page.replace("{{SHARE_TITLE}}", title)
        .replace("{{SHARE_DESCRIPTION}}", description)
        .replace("{{SHARE_URL}}", &url)
        .replace("{{SITE_URL}}", site)
}

/// Where this server is being reached, as the request says: `starodub.me` when the website in
/// front of the game passes a player on, the service's own Railway address, `localhost` on a
/// laptop. `host` is axum's reading of it, which also finds it where HTTP/2 and proxies put it.
/// Players come over https, and the proxy in front says so in `X-Forwarded-Proto` (a list,
/// first proxy first, when there are several). Anything that isn't a plain host name falls
/// back to localhost rather than going onto the page.
pub fn site_url(host: Option<&str>, headers: &HeaderMap) -> String {
    let host = host
        .filter(|h| !h.is_empty() && h.len() <= 253)
        .filter(|h| h.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':' | '[' | ']')))
        .unwrap_or("localhost");
    let first_proto = headers
        .get("x-forwarded-proto")
        .and_then(|p| p.to_str().ok())
        .and_then(|p| p.split(',').next())
        .map(str::trim);
    let scheme = if first_proto == Some("https") { "https" } else { "http" };
    format!("{scheme}://{host}")
}

/// The folder the game lives in on its domain, from `BASE_PATH`: `/games/journey` when it is
/// one part of starodub.me, next to the website, empty when it has the whole address to itself
/// (a laptop). The website passes the folder on as it is, so the routes have to sit under it;
/// the page's links are relative to it, so the same build plays in either place.
pub fn base_path() -> &'static str {
    static BASE: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    BASE.get_or_init(|| {
        let raw = std::env::var("BASE_PATH").unwrap_or_default();
        normalize_base_path(&raw).unwrap_or_else(|| {
            eprintln!("[CONFIG] BASE_PATH {raw:?} isn't a folder like /games/journey; letters, digits, - _ . and / only.");
            std::process::exit(1);
        })
    })
}

/// `/games/journey`, `games/journey/` and ` /games/journey ` all mean the same folder; empty or
/// `/` means the root. Anything that isn't plain path segments is refused rather than guessed
/// at, since it would end up in the routes and on the page.
fn normalize_base_path(raw: &str) -> Option<String> {
    let trimmed = raw.trim().trim_matches('/');
    if trimmed.is_empty() {
        return Some(String::new());
    }
    let plain_segment = |s: &str| {
        !s.is_empty() && s != "." && s != ".."
            && s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    };
    trimmed.split('/').all(plain_segment).then(|| format!("/{trimmed}"))
}

/// The game's one public address, from `PUBLIC_URL` (`https://starodub.me/games/journey/`).
/// Railway answers on its own address too, and to a search engine two addresses with the same
/// page are two pages fighting over one place in the results. With this set, every link on the
/// page names this address whoever asked, and the page on any other host sends the visitor
/// here. Left unset, the links follow the request's host, as on a laptop.
#[derive(Debug, PartialEq)]
pub struct PublicUrl {
    /// `https://starodub.me`, no folder and no slash
    origin: String,
    /// `starodub.me`, with the port when it has one: what a request for it says its host is
    host: String,
}

impl std::fmt::Display for PublicUrl {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{}{}/", self.origin, base_path())
    }
}

pub fn public_url() -> Option<&'static PublicUrl> {
    static PUBLIC: std::sync::OnceLock<Option<PublicUrl>> = std::sync::OnceLock::new();
    PUBLIC.get_or_init(|| {
        let raw = std::env::var("PUBLIC_URL").unwrap_or_default();
        parse_public_url(&raw, base_path()).unwrap_or_else(|why| {
            eprintln!("[CONFIG] PUBLIC_URL {raw:?}: {why}");
            std::process::exit(1);
        })
    }).as_ref()
}

/// Empty means unset. Its folder has to be the one the server serves from (`BASE_PATH`),
/// or every link on the page would lead somewhere the game isn't.
fn parse_public_url(raw: &str, base: &str) -> Result<Option<PublicUrl>, String> {
    let raw = raw.trim();
    if raw.is_empty() {
        return Ok(None);
    }
    let uri: Uri = raw.parse().map_err(|_| "isn't an address like https://starodub.me/games/journey/".to_string())?;
    let scheme = uri.scheme_str().filter(|s| matches!(*s, "http" | "https")).ok_or("needs to start with https://")?;
    let host = uri.authority().map(|a| without_default_port(&a.as_str().to_ascii_lowercase())).ok_or("has no domain in it")?;
    if host.contains('@') || !host.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':' | '[' | ']')) {
        return Err("has more than a domain before its folder".into());
    }
    if uri.query().is_some() {
        return Err("can't have a ?query in it".into());
    }
    let folder = normalize_base_path(uri.path()).ok_or("has a folder that isn't plain")?;
    if folder != base {
        return Err(format!("is in the folder {folder:?} but the server serves from BASE_PATH {base:?}; make them the same"));
    }
    Ok(Some(PublicUrl { origin: format!("{scheme}://{host}"), host }))
}

/// Where the game's page is, whole: the public address when there is one, otherwise the
/// address the request came in on; then the game's folder.
pub fn game_url(host: Option<&str>, headers: &HeaderMap) -> String {
    let site = match public_url() {
        Some(public) => public.origin.clone(),
        None => site_url(host, headers),
    };
    format!("{site}{}", base_path())
}

/// A request for a page on a host that isn't the public one goes there instead, to the same
/// page with the same invite. Railway's health check is left alone: it calls on its own host,
/// and a redirect would fail it and stop the deploy.
pub fn send_to_public_address(host: Option<&Host>, uri: &Uri) -> Option<Response> {
    let public = public_url()?;
    let host = without_default_port(&host?.0.to_ascii_lowercase());
    redirect_target(public, &host, uri).map(|to| Redirect::permanent(&to).into_response())
}

/// `starodub.me:443` and `starodub.me` are the same place. Comparing them as written would
/// send the domain's own visitors back to it, round and round.
fn without_default_port(host: &str) -> String {
    host.strip_suffix(":443").or_else(|| host.strip_suffix(":80")).unwrap_or(host).to_string()
}

fn redirect_target(public: &PublicUrl, host: &str, uri: &Uri) -> Option<String> {
    if host == public.host || host == "healthcheck.railway.app" {
        return None;
    }
    let path = uri.path_and_query().map_or("/", |p| p.as_str());
    Some(format!("{}{path}", public.origin))
}

/// `/games/journey` sends the player on to `/games/journey/`, invite and all: the page finds
/// its scripts and the game next to itself, which only works from inside the folder.
pub async fn into_game_folder(RawQuery(query): RawQuery) -> Redirect {
    // Straight to the public address when there is one, rather than one hop here and another there
    let origin = public_url().map_or("", |public| public.origin.as_str());
    let folder = format!("{origin}{}/", base_path());
    match query {
        Some(q) => Redirect::permanent(&format!("{folder}?{q}")),
        None => Redirect::permanent(&folder),
    }
}

/// Search engines may read the game's page. The editor's JSON isn't worth their time, but the
/// config is: the page fetches it as it loads, and a search engine draws the page to read it.
fn robots(site: &str, base: &str) -> String {
    format!("User-agent: *\nAllow: {base}/api/config\nDisallow: {base}/api/\n\nSitemap: {site}/sitemap.xml\n")
}

/// The one page there is to find. Invite links come and go with their games, so they stay out.
fn sitemap(site: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n  <url><loc>{site}/</loc></url>\n</urlset>\n"
    )
}

pub async fn robots_txt(host: Option<Host>, uri: Uri, headers: HeaderMap) -> Response {
    if let Some(elsewhere) = send_to_public_address(host.as_ref(), &uri) {
        return elsewhere;
    }
    let site = game_url(host.as_ref().map(|Host(h)| h.as_str()), &headers);
    ([(header::CONTENT_TYPE, "text/plain; charset=utf-8")], robots(&site, base_path())).into_response()
}

pub async fn sitemap_xml(host: Option<Host>, uri: Uri, headers: HeaderMap) -> Response {
    if let Some(elsewhere) = send_to_public_address(host.as_ref(), &uri) {
        return elsewhere;
    }
    let site = game_url(host.as_ref().map(|Host(h)| h.as_str()), &headers);
    ([(header::CONTENT_TYPE, "application/xml; charset=utf-8")], sitemap(&site)).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn headers(pairs: &[(&'static str, &str)]) -> HeaderMap {
        let mut h = HeaderMap::new();
        for (k, v) in pairs {
            h.insert(*k, v.parse().unwrap());
        }
        h
    }

    const PAGE: &str = "<title>{{SHARE_TITLE}}</title><meta content=\"{{SHARE_DESCRIPTION}}\">\
<meta content=\"{{SHARE_URL}}\"><meta content=\"{{SITE_URL}}/client/share.png\">";

    #[test]
    fn a_link_to_the_game_shows_what_the_game_is() {
        let page = fill(PAGE, "https://example.org", None);
        assert!(page.contains(TITLE) && page.contains(DESCRIPTION));
        assert!(page.contains("\"https://example.org/\""));
        assert!(page.contains("https://example.org/client/share.png"), "the picture's address is whole");
        assert!(!page.contains("{{"), "no placeholder is left on the page");
    }

    #[test]
    fn an_invite_link_says_a_friend_is_waiting() {
        let page = fill(PAGE, "https://example.org", Some("K7MQX"));
        assert!(page.contains(INVITE_TITLE) && page.contains(INVITE_DESCRIPTION));
        assert!(page.contains("https://example.org/?room=K7MQX"));
    }

    #[test]
    fn the_links_use_the_address_the_player_came_in_on() {
        let https = headers(&[("x-forwarded-proto", "https")]);
        assert_eq!(site_url(Some("game.up.railway.app"), &https), "https://game.up.railway.app");
        assert_eq!(site_url(Some("localhost:3000"), &HeaderMap::new()), "http://localhost:3000");
        assert_eq!(site_url(Some("[::1]:3000"), &HeaderMap::new()), "http://[::1]:3000");
    }

    #[test]
    fn behind_more_than_one_proxy_the_first_says_whether_it_was_https() {
        let chain = headers(&[("x-forwarded-proto", "https, http")]);
        assert_eq!(site_url(Some("example.org"), &chain), "https://example.org");
    }

    #[test]
    fn a_strange_host_never_reaches_the_page() {
        assert_eq!(site_url(Some("evil.example\"><script>"), &HeaderMap::new()), "http://localhost");
        assert_eq!(site_url(None, &HeaderMap::new()), "http://localhost");
    }

    #[test]
    fn search_engines_are_pointed_at_the_sitemap_and_may_load_the_config() {
        let robots = robots("https://example.org", "");
        assert!(robots.contains("Sitemap: https://example.org/sitemap.xml"));
        assert!(robots.find("Allow: /api/config") < robots.find("Disallow: /api/"), "the config stays readable");
        assert!(sitemap("https://example.org").contains("<loc>https://example.org/</loc>"));
    }

    #[test]
    fn in_a_folder_robots_and_sitemap_name_the_folder() {
        let robots = robots("https://example.org/games/journey", "/games/journey");
        assert!(robots.contains("Allow: /games/journey/api/config"));
        assert!(robots.contains("Disallow: /games/journey/api/"));
        assert!(robots.contains("Sitemap: https://example.org/games/journey/sitemap.xml"));
    }

    #[test]
    fn served_at_the_domains_root_robots_closes_nothing_outside_the_game() {
        let robots = robots("https://example.org/games/journey", "/games/journey");
        let closed: Vec<&str> = robots.lines().filter_map(|l| l.strip_prefix("Disallow: ")).collect();
        assert_eq!(closed, ["/games/journey/api/"], "the rest of the domain stays open to search engines");
    }

    fn starodub() -> PublicUrl {
        parse_public_url("https://starodub.me/games/journey/", "/games/journey").unwrap().unwrap()
    }

    #[test]
    fn the_public_address_is_read_with_or_without_its_slash() {
        assert_eq!(parse_public_url("https://starodub.me/games/journey", "/games/journey").unwrap(), Some(starodub()));
        assert_eq!(starodub(), PublicUrl { origin: "https://starodub.me".into(), host: "starodub.me".into() });
        assert_eq!(parse_public_url("  ", "/games/journey").unwrap(), None, "unset");
        let at_root = parse_public_url("https://journeyinthedark.net/", "").unwrap().unwrap();
        assert_eq!(at_root.origin, "https://journeyinthedark.net");
    }

    #[test]
    fn a_public_address_that_would_lead_elsewhere_is_refused() {
        for bad in [
            "starodub.me/games/journey",                   // no https://
            "ftp://starodub.me/games/journey",
            "https://starodub.me/games/other",             // not the folder the server serves
            "https://starodub.me/",                        // the root, but the game is in a folder
            "https://starodub.me/games/journey/?ref=x",
            "https://me@starodub.me/games/journey/",
        ] {
            assert!(parse_public_url(bad, "/games/journey").is_err(), "{bad:?}");
        }
    }

    #[test]
    fn the_railway_address_sends_visitors_to_the_public_one_invite_and_all() {
        let uri: Uri = "/games/journey/?room=K7MQX".parse().unwrap();
        assert_eq!(
            redirect_target(&starodub(), "game-production-fab60a17.up.railway.app", &uri).as_deref(),
            Some("https://starodub.me/games/journey/?room=K7MQX")
        );
        assert_eq!(redirect_target(&starodub(), "starodub.me", &uri), None, "already there");
        assert_eq!(redirect_target(&starodub(), "healthcheck.railway.app", &uri), None, "deploys still pass their check");
    }

    #[test]
    fn a_default_port_never_sends_the_domain_back_to_itself() {
        let with_port = parse_public_url("https://starodub.me:443/games/journey/", "/games/journey").unwrap().unwrap();
        assert_eq!(with_port, starodub(), "the port that goes without saying is dropped");
        let uri: Uri = "/games/journey/".parse().unwrap();
        assert_eq!(redirect_target(&starodub(), &without_default_port("starodub.me:443"), &uri), None);
        let local = parse_public_url("http://localhost:3019/games/journey/", "/games/journey").unwrap().unwrap();
        assert_eq!(local.origin, "http://localhost:3019", "any other port is part of the address");
    }

    #[test]
    fn base_path_is_read_the_same_however_it_is_written() {
        for root in ["", "/", "  ", "//"] {
            assert_eq!(normalize_base_path(root).as_deref(), Some(""), "{root:?} is the root");
        }
        for folder in ["/games/journey", "games/journey", "/games/journey/", " /games/journey "] {
            assert_eq!(normalize_base_path(folder).as_deref(), Some("/games/journey"), "{folder:?}");
        }
    }

    #[test]
    fn a_base_path_that_isnt_a_plain_folder_is_refused() {
        for bad in ["/games//journey", "/games/../etc", "/games/{room}", "/a b", "/games?x=1", "/\"<x>"] {
            assert_eq!(normalize_base_path(bad), None, "{bad:?}");
        }
    }
}
