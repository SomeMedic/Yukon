use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::task::{Context, Poll, Waker};
use std::time::{Duration, Instant};

use objc2::runtime::{AnyObject, Bool};
use objc2::{class, msg_send};
use objc2_app_kit::NSApplicationActivationPolicy;
use yukon_webkit::responsive::snapshot;

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    static kCFRunLoopDefaultMode: *const std::ffi::c_void;
    fn CFRunLoopRunInMode(mode: *const std::ffi::c_void, seconds: f64, one: bool) -> i32;
}

const PAGE: &str = r#"<!doctype html><meta charset=utf-8><style>
body{background:black}
@media (width:390px) and (height:844px){body{background:red}}
@media (width:768px) and (height:1024px){body{background:lime}}
@media (width:1440px) and (height:900px){body{background:blue}}
@media (width:844px) and (height:390px){body{background:cyan}}
@media (width:1024px) and (height:768px){body{background:magenta}}
</style><body><h1>Yukon</h1><iframe src="/blocked"></iframe>
<script>fetch('/blocked');document.body.style.background='yellow';window.open('/blocked')</script></body>"#;

struct Fixture {
    server: TcpListener,
    slow: Option<TcpStream>,
    requests: Vec<String>,
}

impl Fixture {
    fn pump(&mut self) {
        objc2::rc::autoreleasepool(|_| unsafe {
            CFRunLoopRunInMode(kCFRunLoopDefaultMode, 0.01, false);
        });
        while let Ok((mut stream, _)) = self.server.accept() {
            stream.set_nonblocking(false).unwrap();
            stream
                .set_read_timeout(Some(Duration::from_millis(100)))
                .unwrap();
            let mut buf = [0; 4096];
            let Ok(size) = stream.read(&mut buf) else {
                continue;
            };
            if size == 0 {
                continue;
            }
            let request = String::from_utf8_lossy(&buf[..size]).to_ascii_lowercase();
            assert!(request.starts_with("get /"));
            for header in ["\r\ncookie:", "\r\nauthorization:", "\r\nreferer:"] {
                assert!(!request.contains(header), "unexpected header {header}");
            }
            let path = request.split_whitespace().nth(1).unwrap();
            self.requests.push(path.to_owned());
            let response = match path {
                "/" => "200 OK",
                "/redirect" => "302 Found\r\nLocation: /blocked",
                "/auth" => "401 Unauthorized\r\nWWW-Authenticate: Basic realm=\"preview\"",
                "/download" => "200 OK\r\nContent-Disposition: attachment; filename=\"probe.html\"",
                "/slow" => {
                    self.slow = Some(stream);
                    continue;
                }
                _ => panic!("unexpected local request"),
            };
            write!(stream, "HTTP/1.1 {response}\r\nContent-Type: text/html\r\nContent-Length: {}\r\nSet-Cookie: preview=1; Path=/\r\nConnection: close\r\n\r\n{PAGE}", PAGE.len()).unwrap();
        }
    }

    fn drive<T>(&mut self, future: impl Future<Output = T>) -> T {
        let mut task = std::pin::pin!(future);
        let mut cx = Context::from_waker(Waker::noop());
        let start = Instant::now();
        loop {
            if let Poll::Ready(result) = task.as_mut().poll(&mut cx) {
                return result;
            }
            assert!(
                start.elapsed() < Duration::from_secs(12),
                "WebKit timed out"
            );
            self.pump();
        }
    }

    fn compare(&mut self, url: &str, views: &[(u32, u32, [u8; 4])]) {
        let pictures = self.drive(futures::future::join_all(
            views
                .iter()
                .map(|(width, height, _)| snapshot(url, *width, *height)),
        ));
        for ((width, height, expected), picture) in views.iter().copied().zip(pictures) {
            let pixels = picture.expect("snapshot").bgra().expect("pixels");
            assert_eq!(pixels.len(), (width * height * 4) as usize);
            let center = ((width / 2 + height / 2 * width) * 4) as usize;
            assert_eq!(&pixels[center..center + 4], &expected, "{width} × {height}");
        }
    }

    fn cancel(&mut self, url: &str) {
        let start = Instant::now();
        {
            let mut task = std::pin::pin!(snapshot(url, 390, 844));
            while self.slow.is_none() {
                assert!(start.elapsed() < Duration::from_secs(8));
                assert!(
                    task.as_mut()
                        .poll(&mut Context::from_waker(Waker::noop()))
                        .is_pending()
                );
                self.pump();
            }
        }
        let mut connection = self.slow.take().unwrap();
        connection.set_nonblocking(true).unwrap();
        let start = Instant::now();
        loop {
            self.pump();
            match connection.read(&mut [0; 1]) {
                Ok(0) => break,
                Err(error) if error.kind() == std::io::ErrorKind::ConnectionReset => break,
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {}
                _ => panic!("unexpected request after cancellation"),
            }
            assert!(
                start.elapsed() < Duration::from_secs(4),
                "request was not cancelled"
            );
        }
    }
}

pub(super) fn check() {
    unsafe {
        let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
        let policy: NSApplicationActivationPolicy = msg_send![app, activationPolicy];
        if policy == NSApplicationActivationPolicy::Regular {
            let hidden: Bool =
                msg_send![app, setActivationPolicy: NSApplicationActivationPolicy::Accessory];
            assert!(hidden.as_bool());
        }
    }
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    server.set_nonblocking(true).unwrap();
    let endpoint = format!("http://{}", server.local_addr().unwrap());
    let mut fixture = Fixture {
        server,
        slow: None,
        requests: Vec::new(),
    };
    let url = format!("{endpoint}/");
    fixture.compare(
        &url,
        &[
            (390, 844, [0, 0, 255, 255]),
            (768, 1024, [0, 255, 0, 255]),
            (1440, 900, [255, 0, 0, 255]),
        ],
    );
    fixture.compare(
        &url,
        &[
            (844, 390, [255, 255, 0, 255]),
            (1024, 768, [255, 0, 255, 255]),
        ],
    );
    for path in ["/redirect", "/auth", "/download"] {
        assert!(
            fixture
                .drive(snapshot(&format!("{endpoint}{path}"), 390, 844))
                .is_none()
        );
    }
    fixture.cancel(&format!("{endpoint}/slow"));
    assert_eq!(
        fixture.requests,
        [
            "/",
            "/",
            "/",
            "/",
            "/",
            "/redirect",
            "/auth",
            "/download",
            "/slow"
        ]
    );
    println!(
        "Responsive View passed five CSS viewport checks, session isolation, navigation policy and cancellation."
    );
}
