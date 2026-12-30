use std::cell::Cell;
use std::ffi::c_void;
use std::rc::Rc;

use block2::{DynBlock, RcBlock};
use futures::channel::oneshot;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject, NSObjectProtocol, ProtocolObject};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::NSImage;
use objc2_core_graphics::{CGColorSpace, CGImage, CGImageAlphaInfo, kCGColorSpaceSRGB};
use objc2_foundation::{
    NSError, NSHTTPURLResponse, NSNumber, NSPoint, NSRect, NSSize, NSString, NSURL,
};
use objc2_web_kit::{
    WKAudiovisualMediaTypes, WKNavigation, WKNavigationAction, WKNavigationActionPolicy,
    WKNavigationDelegate, WKNavigationResponse, WKNavigationResponsePolicy,
    WKSnapshotConfiguration, WKWebView, WKWebViewConfiguration, WKWebsiteDataStore,
};

use super::{
    FirstLoadSlot, FirstLoadTarget, begin_worker_load, shown_address, start_loading, still_idle,
};

pub const AVAILABLE: bool = true;

struct Load {
    address: String,
    started: Cell<bool>,
    accepted: Cell<bool>,
    reply: Cell<Option<oneshot::Sender<bool>>>,
}

impl Load {
    fn matches(&self, url: Option<Retained<NSURL>>) -> bool {
        url.and_then(|url| url.absoluteString())
            .is_some_and(|url| url.to_string() == self.address)
    }

    fn complete(&self, ok: bool) {
        if let Some(reply) = self.reply.take() {
            let _ = reply.send(ok);
        }
    }

    fn accepts(&self, nav: &WKNavigationResponse) -> bool {
        let response = unsafe { nav.response() };
        let Some(response) = response.downcast_ref::<NSHTTPURLResponse>() else {
            return false;
        };
        (200..300).contains(&response.statusCode())
            && self.matches(response.URL())
            && unsafe { nav.canShowMIMEType() }
            && response.MIMEType().is_some_and(|kind| {
                matches!(
                    kind.to_string().as_str(),
                    "text/html" | "application/xhtml+xml"
                )
            })
            && response
                .valueForHTTPHeaderField(&NSString::from_str("Content-Disposition"))
                .is_none_or(|value| {
                    value
                        .to_string()
                        .split(';')
                        .next()
                        .is_some_and(|v| v.trim().eq_ignore_ascii_case("inline"))
                })
    }
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "YukonResponsivePreview"]
    #[ivars = Load]
    struct Delegate;

    unsafe impl NSObjectProtocol for Delegate {}

    unsafe impl WKNavigationDelegate for Delegate {
        #[unsafe(method(webView:decidePolicyForNavigationAction:decisionHandler:))]
        fn navigate(
            &self,
            _web: &WKWebView,
            action: &WKNavigationAction,
            handler: &DynBlock<dyn Fn(WKNavigationActionPolicy)>,
        ) {
            let load = self.ivars();
            let main = unsafe {
                action
                    .targetFrame()
                    .is_some_and(|frame| frame.isMainFrame())
            };
            let request = unsafe { action.request() };
            let allowed = main
                && !load.started.replace(true)
                && load.matches(request.URL())
                && request
                    .HTTPMethod()
                    .is_some_and(|method| method.to_string() == "GET")
                && !unsafe { action.shouldPerformDownload() };
            if main && !allowed {
                load.complete(false);
            }
            handler.call((if allowed {
                WKNavigationActionPolicy::Allow
            } else {
                WKNavigationActionPolicy::Cancel
            },));
        }

        #[unsafe(method(webView:decidePolicyForNavigationResponse:decisionHandler:))]
        fn response(
            &self,
            _web: &WKWebView,
            nav: &WKNavigationResponse,
            handler: &DynBlock<dyn Fn(WKNavigationResponsePolicy)>,
        ) {
            let main = unsafe { nav.isForMainFrame() };
            let allowed = main && self.ivars().accepts(nav);
            if main {
                self.ivars().accepted.set(allowed);
                if !allowed {
                    self.ivars().complete(false);
                }
            }
            handler.call((if allowed {
                WKNavigationResponsePolicy::Allow
            } else {
                WKNavigationResponsePolicy::Cancel
            },));
        }

        #[unsafe(method(webView:didReceiveAuthenticationChallenge:completionHandler:))]
        fn challenge(
            &self,
            _web: &WKWebView,
            challenge: &AnyObject,
            handler: &DynBlock<dyn Fn(isize, *mut AnyObject)>,
        ) {
            let space: Option<Retained<AnyObject>> =
                unsafe { msg_send![challenge, performSelector: sel!(protectionSpace)] };
            let trust = space.is_some_and(|space| {
                let method: Retained<NSString> =
                    unsafe { msg_send![&*space, authenticationMethod] };
                method.to_string() == "NSURLAuthenticationMethodServerTrust"
            });
            let disposition = if trust { 1 } else { 2 };
            handler.call((disposition, std::ptr::null_mut()));
        }

        #[unsafe(method(webView:didReceiveServerRedirectForProvisionalNavigation:))]
        fn redirect(&self, web: &WKWebView, _navigation: Option<&WKNavigation>) {
            self.ivars().complete(false);
            unsafe { web.stopLoading() };
        }

        #[unsafe(method(webView:didFinishNavigation:))]
        fn finished(&self, web: &WKWebView, _navigation: Option<&WKNavigation>) {
            let load = self.ivars();
            load.complete(load.accepted.get() && load.matches(shown_address(web)));
        }

        #[unsafe(method(webView:didFailProvisionalNavigation:withError:))]
        fn early_failure(
            &self,
            _web: &WKWebView,
            _navigation: Option<&WKNavigation>,
            _error: &NSError,
        ) {
            self.ivars().complete(false);
        }

        #[unsafe(method(webView:didFailNavigation:withError:))]
        fn failure(&self, _web: &WKWebView, _navigation: Option<&WKNavigation>, _error: &NSError) {
            self.ivars().complete(false);
        }

        #[unsafe(method(webViewWebContentProcessDidTerminate:))]
        fn terminated(&self, _web: &WKWebView) {
            self.ivars().complete(false);
        }
    }
);

struct Session {
    web: Retained<WKWebView>,
    delegate: Retained<Delegate>,
    first_load: FirstLoadSlot,
}

impl Session {
    fn begin(self: &Rc<Self>, address: &str) {
        let target = Rc::downgrade(self);
        let report = target.clone();
        begin_worker_load(
            self.first_load.arm(),
            address.to_owned(),
            move || target.upgrade(),
            |run| crate::content_rules::when_ready(1.0, run),
            move |_, started| {
                if started.is_none()
                    && let Some(view) = report.upgrade()
                {
                    view.delegate.ivars().complete(false);
                }
            },
        );
    }
}

impl FirstLoadTarget for Rc<Session> {
    fn owned(&self) -> bool {
        unsafe { self.web.navigationDelegate() }
            .and_then(|delegate| delegate.downcast::<Delegate>().ok())
            .is_some_and(|delegate| std::ptr::eq(&*delegate, &*self.delegate))
    }
    fn armed(&self, ticket: u64) -> bool {
        self.first_load.holds(ticket)
    }
    fn idle(&self) -> bool {
        still_idle(&self.web)
    }
    fn disarm(&self) {
        self.first_load.disarm();
    }
    fn history_current(&self, _: u64) -> bool {
        false
    }
    fn restore(&self, _: &[u8]) -> bool {
        false
    }
    fn load(&self, url: &str) {
        if crate::content_rules::strict_blocks(url, None, "responsive")
            || start_loading(&self.web, url).is_none()
        {
            self.delegate.ivars().complete(false);
        }
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.first_load.disarm();
        self.delegate.ivars().reply.take();
        unsafe {
            self.web.stopLoading();
            self.web.setNavigationDelegate(None);
        }
    }
}

pub async fn snapshot(address: &str, width: u32, height: u32) -> Option<Snapshot> {
    let mtm = MainThreadMarker::new()?;
    let parsed = url::Url::parse(address).ok()?;
    if !(1..=1600).contains(&width)
        || !(1..=1600).contains(&height)
        || !matches!(parsed.scheme(), "https" | "http")
        || !parsed.has_host()
        || !parsed.username().is_empty()
        || parsed.password().is_some()
        || parsed.fragment().is_some()
        || parsed.query().is_some()
        || parsed.as_str() != address
    {
        return None;
    }
    let (sender, receiver) = oneshot::channel();
    let delegate = Delegate::alloc(mtm).set_ivars(Load {
        address: address.to_owned(),
        started: Cell::new(false),
        accepted: Cell::new(false),
        reply: Cell::new(Some(sender)),
    });
    let delegate: Retained<Delegate> = unsafe { msg_send![super(delegate), init] };
    let web = unsafe {
        let config = WKWebViewConfiguration::new(mtm);
        config.setWebsiteDataStore(&WKWebsiteDataStore::nonPersistentDataStore(mtm));
        crate::content_rules::attach(&config.userContentController());
        crate::content_rules::configure(&config.defaultWebpagePreferences(), address);
        config
            .defaultWebpagePreferences()
            .setAllowsContentJavaScript(false);
        config
            .preferences()
            .setJavaScriptCanOpenWindowsAutomatically(false);
        config.setMediaTypesRequiringUserActionForPlayback(WKAudiovisualMediaTypes::All);
        config.setAllowsAirPlayForMediaPlayback(false);
        WKWebView::initWithFrame_configuration(
            WKWebView::alloc(mtm),
            viewport(width, height),
            &config,
        )
    };
    let session = Rc::new(Session {
        web,
        delegate,
        first_load: FirstLoadSlot::default(),
    });
    unsafe {
        session
            .web
            .setNavigationDelegate(Some(ProtocolObject::from_ref(&*session.delegate)));
    }
    session.begin(address);
    if !receiver.await.ok()? {
        return None;
    }
    let (sender, receiver) = oneshot::channel();
    let slot = Rc::new(Cell::new(Some(sender)));
    let weak = Rc::downgrade(&slot);
    let reply = RcBlock::new(move |image: *mut NSImage, error: *mut NSError| {
        let Some(sender) = weak.upgrade().and_then(|slot| slot.take()) else {
            return;
        };
        if error.is_null()
            && let Some(image) = unsafe { image.as_ref() }
            && let Some(image) = unsafe {
                image.CGImageForProposedRect_context_hints(std::ptr::null_mut(), None, None)
            }
        {
            let _ = sender.send(Snapshot {
                image,
                width,
                height,
            });
        }
    });
    unsafe {
        let config = WKSnapshotConfiguration::new(mtm);
        config.setSnapshotWidth(Some(&NSNumber::new_f64(f64::from(width))));
        config.setAfterScreenUpdates(true);
        session
            .web
            .takeSnapshotWithConfiguration_completionHandler(Some(&config), &reply);
    }
    let image = receiver.await.ok()?;
    session
        .delegate
        .ivars()
        .matches(shown_address(&session.web))
        .then_some(image)
}

fn viewport(width: u32, height: u32) -> NSRect {
    NSRect::new(
        NSPoint::new(0.0, 0.0),
        NSSize::new(f64::from(width), f64::from(height)),
    )
}

pub struct Snapshot {
    image: Retained<CGImage>,
    width: u32,
    height: u32,
}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGBitmapContextCreate(
        data: *mut c_void,
        width: usize,
        height: usize,
        bits: usize,
        bytes_per_row: usize,
        space: *mut c_void,
        info: u32,
    ) -> *mut c_void;
    fn CGContextDrawImage(context: *mut c_void, rect: NSRect, image: &CGImage);
    fn CGContextRelease(context: *mut c_void);
}

impl Snapshot {
    pub fn bgra(self) -> Option<Vec<u8>> {
        let width = self.width as usize;
        let height = self.height as usize;
        let w = CGImage::width(Some(&self.image));
        let h = CGImage::height(Some(&self.image));
        if w == 0
            || h == 0
            || w > 6400
            || h > 6400
            || (w * height).abs_diff(h * width) > width.max(height)
        {
            return None;
        }
        let space = CGColorSpace::with_name(Some(unsafe { kCGColorSpaceSRGB }))?;
        let mut pixels = vec![255; width * height * 4];
        unsafe {
            let context = CGBitmapContextCreate(
                pixels.as_mut_ptr().cast(),
                width,
                height,
                8,
                width * 4,
                std::ptr::from_ref(&*space).cast_mut().cast(),
                CGImageAlphaInfo::PremultipliedFirst.0 | (2 << 12),
            );
            if context.is_null() {
                return None;
            }
            CGContextDrawImage(context, viewport(self.width, self.height), &self.image);
            CGContextRelease(context);
        }
        Some(pixels)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn native_preview_matches_navigation_callbacks() {
        use objc2::ClassType as _;
        crate::platform::native_audit::assert_conforms(
            super::Delegate::class(),
            &[c"WKNavigationDelegate"],
        );
    }
}
