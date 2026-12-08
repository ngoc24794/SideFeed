use tauri::{webview::NewWindowResponse, AppHandle, Manager};
use tauri_plugin_opener::OpenerExt;
use url::Url;

const BLOCKED_SCHEMES: &[&str] = &["fb", "fb-messenger", "intent", "market", "itms-apps"];

const ALLOWED_HOSTS: &[&str] = &[
    "m.facebook.com",
    "touch.facebook.com",
    "www.facebook.com",
    "facebook.com",
    "m.messenger.com",
    "www.messenger.com",
    "messenger.com",
    "accounts.meta.com",
    "auth.meta.com",
];

const REDIRECTOR_HOSTS: &[&str] = &["l.facebook.com", "lm.facebook.com"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NavAction {
    Allow,
    Block,
    OpenExternal(String),
}

pub fn classify_url(url: &Url) -> NavAction {
    let scheme = url.scheme();

    if BLOCKED_SCHEMES.contains(&scheme) {
        return NavAction::Block;
    }

    if matches!(scheme, "about" | "blob" | "data") {
        return NavAction::Allow;
    }

    if scheme != "http" && scheme != "https" {
        return NavAction::Block;
    }

    let Some(host) = url.host_str().map(str::to_ascii_lowercase) else {
        return NavAction::Block;
    };

    if REDIRECTOR_HOSTS.contains(&host.as_str()) {
        return unwrap_facebook_redirect(url)
            .map(NavAction::OpenExternal)
            .unwrap_or(NavAction::Block);
    }

    if ALLOWED_HOSTS.contains(&host.as_str()) {
        return NavAction::Allow;
    }

    NavAction::OpenExternal(url.as_str().to_string())
}

fn unwrap_facebook_redirect(url: &Url) -> Option<String> {
    let (_, target) = url.query_pairs().find(|(k, _)| k == "u")?;
    let parsed = Url::parse(target.as_ref()).ok()?;
    if matches!(parsed.scheme(), "http" | "https") {
        Some(parsed.to_string())
    } else {
        None
    }
}

pub fn handle_navigation(app: &AppHandle, url: &Url) -> bool {
    match classify_url(url) {
        NavAction::Allow => true,
        NavAction::Block => false,
        NavAction::OpenExternal(target) => {
            let _ = app.opener().open_url(&target, None::<&str>);
            false
        }
    }
}

pub fn handle_new_window(app: &AppHandle, url: Url) -> NewWindowResponse<tauri::Wry> {
    match classify_url(&url) {
        NavAction::Allow => {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.navigate(url);
            }
            NewWindowResponse::Deny
        }
        NavAction::OpenExternal(target) => {
            let _ = app.opener().open_url(&target, None::<&str>);
            NewWindowResponse::Deny
        }
        NavAction::Block => NewWindowResponse::Deny,
    }
}

#[cfg(test)]
mod tests {
    use super::{classify_url, NavAction};
    use url::Url;

    fn classify(raw: &str) -> NavAction {
        let url = Url::parse(raw).expect("valid test url");
        classify_url(&url)
    }

    #[test]
    fn blocks_deep_link_schemes() {
        assert_eq!(classify("fb://profile/123"), NavAction::Block);
        assert_eq!(classify("fb-messenger://user/123"), NavAction::Block);
        assert_eq!(
            classify("intent://scan/#Intent;scheme=fb;end"),
            NavAction::Block
        );
        assert_eq!(classify("market://details?id=com.facebook.katana"), NavAction::Block);
        assert_eq!(classify("itms-apps://itunes.apple.com/app/id284882215"), NavAction::Block);
    }

    #[test]
    fn blocks_unknown_non_http_schemes() {
        assert_eq!(classify("tel:+1234567890"), NavAction::Block);
        assert_eq!(classify("mailto:test@example.com"), NavAction::Block);
        assert_eq!(classify("javascript:void(0)"), NavAction::Block);
    }

    #[test]
    fn allows_safe_internal_schemes() {
        assert_eq!(classify("about:blank"), NavAction::Allow);
        assert_eq!(classify("data:text/plain,hello"), NavAction::Allow);
        assert_eq!(
            classify("blob:https://m.facebook.com/550e8400-e29b-41d4-a716-446655440000"),
            NavAction::Allow
        );
    }

    #[test]
    fn allows_facebook_and_meta_hosts_case_insensitively() {
        let allowed = [
            "https://m.facebook.com/home.php",
            "https://M.FACEBOOK.COM/story.php",
            "https://touch.facebook.com/",
            "https://www.facebook.com/photo",
            "https://facebook.com/",
            "https://m.messenger.com/t/123",
            "https://www.messenger.com/",
            "https://messenger.com/",
            "https://accounts.meta.com/login",
            "https://auth.meta.com/authorize",
        ];
        for url in allowed {
            assert_eq!(classify(url), NavAction::Allow, "expected Allow for {url}");
        }
    }

    #[test]
    fn unwraps_facebook_outbound_redirectors() {
        let wrapped = "https://l.facebook.com/l.php?u=https%3A%2F%2Fexample.com%2Farticle%3Fa%3D1%26b%3D2&h=AT0";
        assert_eq!(
            classify(wrapped),
            NavAction::OpenExternal("https://example.com/article?a=1&b=2".to_string())
        );

        let lm_wrapped = "https://lm.facebook.com/l.php?u=http%3A%2F%2Frust-lang.org%2F";
        assert_eq!(
            classify(lm_wrapped),
            NavAction::OpenExternal("http://rust-lang.org/".to_string())
        );
    }

    #[test]
    fn blocks_invalid_or_unsafe_redirector_targets() {
        assert_eq!(classify("https://l.facebook.com/l.php?h=AT0"), NavAction::Block);
        assert_eq!(
            classify("https://l.facebook.com/l.php?u=javascript%3Aalert(1)"),
            NavAction::Block
        );
        assert_eq!(
            classify("https://lm.facebook.com/l.php?u=fb%3A%2F%2Ffeed"),
            NavAction::Block
        );
        assert_eq!(
            classify("https://l.facebook.com/l.php?u=not-a-valid-url"),
            NavAction::Block
        );
    }

    #[test]
    fn opens_other_http_urls_externally() {
        assert_eq!(
            classify("https://github.com/tauri-apps/tauri"),
            NavAction::OpenExternal("https://github.com/tauri-apps/tauri".to_string())
        );
        assert_eq!(
            classify("http://example.org/test"),
            NavAction::OpenExternal("http://example.org/test".to_string())
        );
    }
}
