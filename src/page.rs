use std::borrow::Cow;
use wry::{
    WebViewBuilder,
    http::{HeaderValue, Response, header::CONTENT_TYPE},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Panel,
    Settings,
}

impl Page {
    pub fn url(self) -> &'static str {
        match self {
            Self::Panel => "poppo://local/panel.html",
            Self::Settings => "poppo://local/settings.html",
        }
    }

    // WebKit reloads the URL. A page supplied via loadHTMLString has no
    // backing resource, so reloading about:blank would discard the UI.
    pub fn builder(self) -> WebViewBuilder<'static> {
        let html: &'static [u8] = match self {
            Self::Panel => include_bytes!("panel.html"),
            Self::Settings => include_bytes!("settings.html"),
        };
        WebViewBuilder::new()
            .with_custom_protocol("poppo".into(), move |_, request| {
                let mut reply = Response::new(Cow::Borrowed(html));
                reply.headers_mut().insert(
                    CONTENT_TYPE,
                    HeaderValue::from_static("text/html; charset=utf-8"),
                );
                if request.uri() != self.url() {
                    *reply.status_mut() = wry::http::StatusCode::NOT_FOUND;
                    *reply.body_mut() = Cow::Borrowed(b"");
                }
                reply
            })
            .with_url(self.url())
            .with_navigation_handler(move |url| url == self.url())
    }
}
