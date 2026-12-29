use objc2::{MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSAutoresizingMaskOptions, NSColor, NSVisualEffectBlendingMode, NSVisualEffectMaterial,
    NSVisualEffectState, NSVisualEffectView, NSWindowCollectionBehavior as Behavior,
    NSWindowOrderingMode,
};
use std::borrow::Cow;
use tao::dpi::LogicalSize;
use wry::{
    WebView, WebViewBuilder, WebViewExtMacOS,
    http::{HeaderValue, Response, header::CONTENT_TYPE},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Panel,
    Settings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PanelLayout {
    Compact,
    Bar,
    History,
}

impl PanelLayout {
    pub const fn size(self) -> LogicalSize<f64> {
        match self {
            Self::Compact => LogicalSize::new(340.0, 392.0),
            Self::Bar => LogicalSize::new(460.0, 304.0),
            Self::History => LogicalSize::new(568.0, 548.0),
        }
    }
}

impl Page {
    pub const fn size(self) -> LogicalSize<f64> {
        match self {
            Self::Panel => PanelLayout::Compact.size(),
            Self::Settings => LogicalSize::new(402.0, 692.0),
        }
    }

    // Wry installs its own content view at build time. Keep the backdrop
    // outside the document so a reload or a resize keeps the same material.
    pub fn style(self, view: &WebView, mtm: MainThreadMarker) {
        let window = view.ns_window();
        // Both windows are reused across Spaces. Set this before either one
        // takes focus so AppKit brings it to the user's current desktop.
        let mut behavior = window.collectionBehavior();
        behavior.remove(
            Behavior::CanJoinAllSpaces | Behavior::FullScreenPrimary | Behavior::FullScreenNone,
        );
        behavior.insert(Behavior::MoveToActiveSpace | Behavior::FullScreenAuxiliary);
        window.setCollectionBehavior(behavior);

        let Some(content) = window.contentView() else {
            return;
        };
        if matches!(self, Self::Panel) {
            window.setOpaque(false);
            window.setBackgroundColor(Some(&NSColor::clearColor()));
            window.setHasShadow(true);
            content.setWantsLayer(true);
            if let Some(layer) = content.layer() {
                // SAFETY: QuartzCore defines this immutable constant on macOS 10.15+.
                layer.setCornerCurve(unsafe { objc2_quartz_core::kCACornerCurveContinuous });
                layer.setCornerRadius(24.0);
                layer.setMasksToBounds(true);
            }
        }
        let material =
            NSVisualEffectView::initWithFrame(NSVisualEffectView::alloc(mtm), content.bounds());
        material.setMaterial(NSVisualEffectMaterial::Popover);
        material.setBlendingMode(NSVisualEffectBlendingMode::BehindWindow);
        material.setState(NSVisualEffectState::Active);
        material.setAutoresizingMask(
            NSAutoresizingMaskOptions::ViewWidthSizable
                | NSAutoresizingMaskOptions::ViewHeightSizable,
        );
        content.addSubview_positioned_relativeTo(&material, NSWindowOrderingMode::Below, None);
        // SAFETY: WKWebView is attached to this window on the main thread.
        // The public background color setter is available on macOS 12+.
        unsafe {
            view.webview()
                .setUnderPageBackgroundColor(Some(&NSColor::clearColor()))
        };
    }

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
                let (bytes, mime) = if request.uri() == self.url() {
                    (html, "text/html; charset=utf-8")
                } else if request.uri() == "poppo://local/surface.css" {
                    (
                        include_bytes!("surface.css").as_slice(),
                        "text/css; charset=utf-8",
                    )
                } else {
                    let mut missing = Response::new(Cow::Borrowed([].as_slice()));
                    *missing.status_mut() = wry::http::StatusCode::NOT_FOUND;
                    return missing;
                };
                let mut reply = Response::new(Cow::Borrowed(bytes));
                reply
                    .headers_mut()
                    .insert(CONTENT_TYPE, HeaderValue::from_static(mime));
                reply
            })
            .with_url(self.url())
            .with_navigation_handler(move |url| url == self.url())
    }
}
