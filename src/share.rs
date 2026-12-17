//! What a link to the game looks like before anyone opens it: the title, text and picture
//! that Discord, Reddit, iMessage and search results show, and the files that tell search
//! engines what to read. An invite link (`/?room=K7MQX`) gets its own words, since the person
//! it lands on hasn't heard of the game yet and only knows a friend sent it.

use axum::http::{header, HeaderMap};
use axum::response::IntoResponse;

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
/// own domain once it points here, `localhost` on a laptop. Railway answers over https and
/// tells us in `X-Forwarded-Proto`. Anything that isn't a plain host name falls back to
/// localhost rather than going onto the page.
pub fn site_url(headers: &HeaderMap) -> String {
    let host = headers
        .get(header::HOST)
        .and_then(|h| h.to_str().ok())
        .filter(|h| !h.is_empty() && h.len() <= 253)
        .filter(|h| h.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':')))
        .unwrap_or("localhost");
    let scheme = match headers.get("x-forwarded-proto").and_then(|p| p.to_str().ok()) {
        Some("https") => "https",
        _ => "http",
    };
    format!("{scheme}://{host}")
}

/// Search engines may read the game's page; the bare copy of it under /client/ (with its
/// placeholders showing) and the JSON the game asks for aren't worth their time.
fn robots(site: &str) -> String {
    format!("User-agent: *\nDisallow: /api/\nDisallow: /client/index.html\n\nSitemap: {site}/sitemap.xml\n")
}

/// The one page there is to find. Invite links come and go with their games, so they stay out.
fn sitemap(site: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n  <url><loc>{site}/</loc></url>\n</urlset>\n"
    )
}

pub async fn robots_txt(headers: HeaderMap) -> impl IntoResponse {
    ([(header::CONTENT_TYPE, "text/plain; charset=utf-8")], robots(&site_url(&headers)))
}

pub async fn sitemap_xml(headers: HeaderMap) -> impl IntoResponse {
    ([(header::CONTENT_TYPE, "application/xml; charset=utf-8")], sitemap(&site_url(&headers)))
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
        let railway = headers(&[("host", "game.up.railway.app"), ("x-forwarded-proto", "https")]);
        assert_eq!(site_url(&railway), "https://game.up.railway.app");
        assert_eq!(site_url(&headers(&[("host", "localhost:3000")])), "http://localhost:3000");
    }

    #[test]
    fn a_strange_host_never_reaches_the_page() {
        let sneaky = headers(&[("host", "evil.example\"><script>")]);
        assert_eq!(site_url(&sneaky), "http://localhost");
        assert_eq!(site_url(&HeaderMap::new()), "http://localhost");
    }

    #[test]
    fn search_engines_are_pointed_at_the_sitemap_and_the_one_page() {
        assert!(robots("https://example.org").contains("Sitemap: https://example.org/sitemap.xml"));
        assert!(sitemap("https://example.org").contains("<loc>https://example.org/</loc>"));
    }
}
