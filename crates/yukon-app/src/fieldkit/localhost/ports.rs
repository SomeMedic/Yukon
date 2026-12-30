#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub(super) struct Listener {
    pub(super) pid: u32,
    pub(super) runtime: &'static str,
    pub(super) port: u16,
    pub(super) v6: bool,
}

pub(super) const COMMANDS: &[&str] = &[
    "node",
    "next-server",
    "deno",
    "bun",
    "vite",
    "python",
    "Python",
    "python3",
    "uvicorn",
    "gunicorn",
    "puma",
    "ruby",
    "php",
    "caddy",
    "httpd",
    "nginx",
    "hugo",
    "dotnet",
    "rails",
    "flask",
    "astro",
    "webpack",
];

impl Listener {
    pub(super) fn dev_port(self) -> bool {
        matches!(
            self.port,
            80 | 1234 | 1313 | 2468 | 3000..=3099 | 3333 | 4000..=4010 | 4100 | 4173..=4183
                | 4200..=4210 | 4321..=4331 | 5000..=5010 | 5050 | 5100 | 5173..=5183 | 5500
                | 6006 | 7000 | 7777 | 8000..=8099 | 8181 | 8501 | 8787..=8797 | 8888 | 9000..=9010
        )
    }
}

fn process(line: &str, user: u32) -> Option<(u32, &'static str)> {
    let mut fields = line.split_terminator('\0');
    let pid = fields.next()?.strip_prefix('p')?.parse::<u32>().ok()?;
    let mut runtime = None;
    let mut owner = None;
    for field in fields {
        if let Some(name) = field.strip_prefix('c') {
            runtime = COMMANDS.iter().copied().find(|&command| command == name);
        }
        if let Some(uid) = field.strip_prefix('u') {
            owner = uid.parse::<u32>().ok();
        }
    }
    (pid > 0 && owner == Some(user)).then_some((pid, runtime?))
}

fn socket(line: &str, pid: u32, runtime: &'static str) -> Option<Listener> {
    let mut v6 = None;
    let mut tcp = false;
    let mut listening = false;
    let mut endpoint = None;
    for field in line.split_terminator('\0') {
        match field {
            "tIPv6" => v6 = Some(true),
            "tIPv4" => v6 = Some(false),
            "PTCP" => tcp = true,
            "TST=LISTEN" => listening = true,
            _ if field.starts_with('n') => endpoint = field.strip_prefix('n'),
            _ => {}
        }
    }
    let v6 = v6?;
    let (host, number) = endpoint?.rsplit_once(':')?;
    let port = number.parse::<u16>().ok()?;
    let local = if v6 {
        matches!(host, "[::1]" | "[::]" | "*")
    } else {
        matches!(host, "127.0.0.1" | "0.0.0.0" | "*")
    };
    (port != 0 && local && tcp && listening).then_some(Listener {
        pid,
        runtime,
        port,
        v6,
    })
}

pub(super) fn parse(user: u32, data: &[u8]) -> Option<Vec<Listener>> {
    if user == 0 || (!data.is_empty() && !data.ends_with(b"\0\n")) {
        return None;
    }
    let text = std::str::from_utf8(data).ok()?;
    let mut owner = None;
    let mut listeners = Vec::new();
    for line in text.lines() {
        if line.starts_with('p') {
            owner = process(line, user);
        } else if line.starts_with('f') {
            if let Some((pid, runtime)) = owner
                && let Some(server) = socket(line, pid, runtime)
            {
                listeners.push(server);
            }
        } else {
            return None;
        }
    }
    listeners.sort_unstable_by_key(|s| (s.port, s.v6, s.pid, s.runtime));
    listeners.dedup();
    listeners.truncate(256);
    Some(listeners)
}

#[test]
fn only_owned_web_listeners_are_discovered() {
    let data = concat!(
        "p42\0cnode\0u501\0\n",
        "f15\0tIPv4\0PTCP\0n127.0.0.1:3000\0TST=LISTEN\0\n",
        "f16\0tIPv6\0PTCP\0n[::1]:5173\0TST=LISTEN\0\n",
        "f17\0tIPv4\0PTCP\0n192.168.1.1:3001\0TST=LISTEN\0\n",
        "f18\0tIPv4\0PUDP\0n127.0.0.1:3002\0TST=LISTEN\0\n",
        "f19\0tIPv4\0PTCP\0n127.0.0.1:3003\0TST=ESTABLISHED\0\n",
        "f20\0tIPv4\0PTCP\0n127.0.0.1:9229\0TST=LISTEN\0\n",
        "f21\0tIPv4\0PTCP\0n127.0.0.1:3000\0TST=LISTEN\0\n",
        "p43\0cnode-helper\0u501\0\n",
        "f11\0tIPv4\0PTCP\0n*:8000\0TST=LISTEN\0\n",
        "p44\0cnode\0u502\0\n",
        "f12\0tIPv4\0PTCP\0n*:8001\0TST=LISTEN\0\n",
        "p45\0cpython3\0u501\0\n",
        "f10\0tIPv4\0PTCP\0n*:8002\0TST=LISTEN\0\n",
        "f11\0tIPv6\0PTCP\0n127.0.0.1:8003\0TST=LISTEN\0\n"
    );
    let listeners = parse(501, data.as_bytes()).unwrap();
    assert_eq!(listeners.len(), 4);
    assert_eq!(
        listeners
            .into_iter()
            .filter(|s| s.dev_port())
            .map(|s| (s.port, s.v6, s.pid))
            .collect::<Vec<_>>(),
        [(3000, false, 42), (5173, true, 42), (8002, false, 45)]
    );
    assert!(parse(0, data.as_bytes()).is_none());
    assert!(parse(501, b"p1\0cnode\0u501\0\nf12\0tIPv4\0").is_none());
    assert!(parse(501, b"").unwrap().is_empty());
}
