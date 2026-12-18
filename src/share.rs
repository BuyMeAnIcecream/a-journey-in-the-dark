//! What a link to the game looks like before anyone opens it: the title, text and picture
//! that Discord, Reddit, iMessage and search results show, and the files that tell search
//! engines what to read. An invite link (`/?room=K7MQX`) gets its own words, since the person
//! it lands on hasn't heard of the game yet and only knows a friend sent it.

use axum::extract::{Host, RawQuery};
use axum::http::{header, HeaderMap};
use axum::response::{IntoResponse, Redirect};

const TITLE: &str = "A Journey in the Dark";
const DESCRIPTION: &str = "A turn-based co-op roguelike in your browser. Take a dwarf, or two, \
down three depths of orcs, trolls and glowing fungus to the Orc Warchief.";

const INVITE_TITLE: &str = "A dwarf wants you in their dungeon";
const INVITE_DESCRIPTION: &str = "Your friend has kept you a seat in their party. Open the link \
and you're in: a turn-based co-op roguelike in the browser, with plenty of orcs to share.";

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

/// Where this server is being reached, as the request says: the Railway address today, our
/// own domain once it points here, `localhost` on a laptop. `host` is axum's reading of it,
/// which also finds it where HTTP/2 and proxies put it. Railway answers over https and says so
/// in `X-Forwarded-Proto` (a list, first proxy first, when there are several). Anything that
/// isn't a plain host name falls back to localhost rather than going onto the page.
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
/// one game among others on starodub.me, empty when it has the whole domain to itself (a
/// laptop, Railway's own address). Every route sits under it and the page's links are
/// relative to it, so the same build plays in either place.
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

/// Where the game's page is, whole: `site_url` and then the game's folder.
pub fn game_url(host: Option<&str>, headers: &HeaderMap) -> String {
    format!("{}{}", site_url(host, headers), base_path())
}

/// `/games/journey` sends the player on to `/games/journey/`, invite and all: the page finds
/// its scripts and the game next to itself, which only works from inside the folder.
pub async fn into_game_folder(RawQuery(query): RawQuery) -> Redirect {
    let folder = format!("{}/", base_path());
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

pub async fn robots_txt(host: Option<Host>, headers: HeaderMap) -> impl IntoResponse {
    let site = game_url(host.as_ref().map(|Host(h)| h.as_str()), &headers);
    ([(header::CONTENT_TYPE, "text/plain; charset=utf-8")], robots(&site, base_path()))
}

pub async fn sitemap_xml(host: Option<Host>, headers: HeaderMap) -> impl IntoResponse {
    let site = game_url(host.as_ref().map(|Host(h)| h.as_str()), &headers);
    ([(header::CONTENT_TYPE, "application/xml; charset=utf-8")], sitemap(&site))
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
