use std::io::{self, ErrorKind, Write};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use clap::Parser;
use tokio::net::TcpListener;
use tokio::sync::broadcast;

use crate::config::{self, Config};
use crate::error::io_message;
use crate::handoff::{self, Instance};
use crate::serve::{self, LIMITS};
use crate::server;
use crate::token::{kept_token, new_token};
use crate::watch::{self, EVENT_CAPACITY, Event};
use crate::workspace::Workspace;

const PORT_ATTEMPTS: usize = 10;
const DEFAULT_PORT: u16 = 4891;
const DEFAULT_HOST: IpAddr = IpAddr::V4(Ipv4Addr::LOCALHOST);

/// The browser uses the code of the URL that mdame opens at once.
pub const OPENED_CODE_LIFE: Duration = Duration::from_secs(60);
/// A person may open the URL that mdame prints later.
pub const PRINTED_CODE_LIFE: Duration = Duration::from_secs(600);

#[derive(Parser)]
#[command(version)]
pub struct Args {
    // No default_value: a port or an address that the command gives asks
    // for a new mdame, even the default one. The help names the defaults.
    /// Port to listen on; if it is in use, the next free one is taken
    /// [default: 4891]
    #[arg(short, long)]
    pub port: Option<u16>,

    /// Address to listen on [default: 127.0.0.1]
    #[arg(short = 'H', long)]
    pub host: Option<IpAddr>,

    /// Show debug logs
    #[arg(short, long)]
    pub verbose: bool,

    /// Print the URL and open no browser
    #[arg(long)]
    pub no_open: bool,

    /// Refuse every change to the files, and offer no editor
    #[arg(long)]
    pub read_only: bool,

    /// Only open the path in a mdame that runs already; fail if none serves
    /// it
    #[arg(long, conflicts_with_all = ["port", "host", "read_only"])]
    pub reuse: bool,

    /// Folder or file to open
    #[arg(default_value = ".")]
    pub path: PathBuf,
}

/// Stands for the token in a URL that mdame opens or prints, once and for
/// a short time: other accounts can read a browser's command line with
/// `ps`, and a click on a printed URL may start one.
pub struct OpenCode {
    pub code: String,
    pub made: Instant,
    pub life: Duration,
    /// A code leaves the address once used: a second use is a theft.
    pub used: bool,
}

impl OpenCode {
    pub fn new(code: String, life: Duration) -> OpenCode {
        OpenCode {
            code,
            made: Instant::now(),
            life,
            used: false,
        }
    }

    /// Within its life: unused, it still lets its holder in.
    pub fn is_live(&self) -> bool {
        self.made.elapsed() < self.life
    }
}

/// The token and its codes, under one lock: a theft replaces the token
/// while requests check it.
#[derive(Default)]
pub struct Access {
    /// Every request must carry it. `None` turns the check off: tests of
    /// other rules use that.
    pub token: Option<String>,
    pub open_codes: Vec<OpenCode>,
}

pub struct AppState {
    pub addr: SocketAddr,
    pub workspace: Workspace,
    pub access: Mutex<Access>,
    /// Where the token is kept, on loopback, if the file and its folders
    /// passed their checks: a new one goes there too.
    pub token_file: Option<PathBuf>,
    /// On 127.0.0.1 and ::1, where the commands hand paths to this mdame.
    pub instance: Option<Instance>,
    pub config: Config,
    pub themes_dir: PathBuf,
    pub events: broadcast::Sender<Event>,
    /// `--read-only`: the routes that write, and the preview and the
    /// revisions of the editor, answer 403. The source answers 413 over
    /// 1 MB.
    pub read_only: bool,
}

impl AppState {
    /// Whether `token` is still the current one: a theft replaces it.
    pub fn is_current(&self, token: Option<&str>) -> bool {
        let access = self.access.lock().unwrap_or_else(PoisonError::into_inner);
        access.token.as_deref() == token
    }
}

/// Opens `path` and watches it. Without the watcher, mdame still serves the
/// files, with no live updates.
pub fn open_workspace(path: &Path, events: broadcast::Sender<Event>) -> io::Result<Workspace> {
    let workspace = Workspace::open(path)?;
    if let Err(error) = watch::start(&workspace.root, events) {
        tracing::warn!("live updates are off: {error}");
    }
    Ok(workspace)
}

pub async fn run(args: Args) -> Result<(), Box<dyn std::error::Error>> {
    let state_dir = config::state_dir().ok_or("set HOME or XDG_STATE_HOME: no home folder")?;
    if handoff::hand_off(&args, &state_dir)? {
        return Ok(());
    }
    let config_dir = config::config_dir().ok_or("set HOME or XDG_CONFIG_HOME: no home folder")?;
    let config = config::load(&config_dir.join("config.toml"))?;
    let host = args.host.unwrap_or(DEFAULT_HOST);
    let listener = bind_first_free(host, args.port.unwrap_or(DEFAULT_PORT), PORT_ATTEMPTS).await?;
    let addr = listener.local_addr()?;
    // On loopback, the token is kept, so that tabs and bookmarks survive a
    // restart. Beyond, its URL goes to other devices: it lasts one run.
    let kept = host
        .is_loopback()
        .then(|| kept_token(&state_dir))
        .and_then(|kept| {
            kept.inspect_err(|reason| tracing::warn!("the token lasts one run: {reason}"))
                .ok()
        });
    // A token file that failed a check takes no new token either.
    let (token, token_file) = match kept {
        Some((token, path)) => (token, Some(path)),
        None => (new_token()?, None),
    };
    let events = broadcast::channel(EVENT_CAPACITY).0;
    let workspace = open_workspace(&args.path, events.clone())
        .map_err(|error| format!("{}: {}", args.path.display(), io_message(&error)))?;
    // Beyond loopback, as for the token, a run leaves nothing in the state
    // folder: a share on the network takes no handoff.
    let instance = if host == Ipv4Addr::LOCALHOST || host == Ipv6Addr::LOCALHOST {
        Instance::new(&state_dir, addr, &workspace.dir)
            .inspect_err(|reason| {
                tracing::warn!("other mdame commands cannot open their files here: {reason}");
            })
            .ok()
    } else {
        None
    };
    let (opened, printed) = (new_token()?, new_token()?);
    let state = Arc::new(AppState {
        addr,
        workspace,
        // Every field named: a lost token line must not compile.
        access: Mutex::new(Access {
            token: Some(token.clone()),
            open_codes: vec![
                OpenCode::new(opened.clone(), OPENED_CODE_LIFE),
                OpenCode::new(printed.clone(), PRINTED_CODE_LIFE),
            ],
        }),
        token_file,
        instance,
        config,
        themes_dir: config_dir.join("themes"),
        events,
        read_only: args.read_only,
    });

    print_urls(addr, &printed, &token);
    if args.no_open {
        // The printed URL is enough.
    } else if can_show_browser() {
        open_browser(&code_url(addr, "", &opened));
    } else {
        tracing::info!("no display: open the URL above in a browser");
    }
    serve::serve(listener, server::router(state), LIMITS).await;
    Ok(())
}

async fn bind_first_free(ip: IpAddr, first: u16, attempts: usize) -> io::Result<TcpListener> {
    for port in (first..=u16::MAX).take(attempts) {
        match TcpListener::bind((ip, port)).await {
            Ok(listener) => return Ok(listener),
            Err(e) if e.kind() == ErrorKind::AddrInUse => continue,
            Err(e) => return Err(e),
        }
    }
    Err(io::Error::new(
        ErrorKind::AddrInUse,
        format!("no free port in the {attempts} ports from {first}"),
    ))
}

pub(crate) fn can_show_browser() -> bool {
    let linux = cfg!(target_os = "linux");
    has_display(linux, |name| std::env::var_os(name).is_some())
}

/// Whether the browser opened `url`.
pub(crate) fn open_browser(url: &str) -> bool {
    open::that_detached(url)
        .inspect_err(|error| tracing::warn!("could not open the browser: {error}"))
        .is_ok()
}

/// Without a display, as over SSH, no browser comes: the opened code would
/// only wait on a command line that other accounts can read. Only Linux
/// tells it by these variables.
fn has_display(linux: bool, is_set: impl Fn(&str) -> bool) -> bool {
    !linux || is_set("DISPLAY") || is_set("WAYLAND_DISPLAY")
}

/// The URL of `page` with an open code, for the browser on this machine.
pub(crate) fn code_url(addr: SocketAddr, page: &str, code: &str) -> String {
    format!("http://{}/{page}?c={code}", browser_addr(addr))
}

/// 0.0.0.0 and :: are not addresses to connect to, and some browsers refuse
/// them, so the browser on this machine goes through loopback instead.
fn browser_addr(addr: SocketAddr) -> SocketAddr {
    let loopback: IpAddr = match addr.ip() {
        ip if !ip.is_unspecified() => return addr,
        IpAddr::V4(_) => Ipv4Addr::LOCALHOST.into(),
        IpAddr::V6(_) => Ipv6Addr::LOCALHOST.into(),
    };
    SocketAddr::new(loopback, addr.port())
}

/// Prints the URLs of mdame, at start and after a theft. Not println: a
/// closed stdout must not stop the server.
pub(crate) fn print_urls(addr: SocketAddr, code: &str, token: &str) {
    let mut out = io::stdout();
    let _ = writeln!(out, "mdame on {}", printed_url(addr, code, token));
    if let Some(url) = other_devices_url(addr, token) {
        let _ = writeln!(out, "on another device: {url}");
    }
}

/// The URL that mdame prints. Where this machine can use it, it carries a
/// one-time code: a click on the URL in a terminal may put it on a command
/// line. Otherwise other devices need the token itself.
fn printed_url(addr: SocketAddr, code: &str, token: &str) -> String {
    if addr.ip().is_loopback() || addr.ip().is_unspecified() {
        code_url(addr, "", code)
    } else {
        format!("http://{addr}/?t={token}")
    }
}

/// On 0.0.0.0 and ::, which name no address that another device can use,
/// the URL for other devices. It names no host, so that no click puts the
/// token on a command line.
fn other_devices_url(addr: SocketAddr, token: &str) -> Option<String> {
    let port = addr.port();
    addr.ip()
        .is_unspecified()
        .then(|| format!("http://<this machine>:{port}/?t={token}"))
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_opened_url_has_a_code_and_goes_through_loopback() {
        let cases = [
            ("127.0.0.1:4891", "http://127.0.0.1:4891/?c=x"),
            ("0.0.0.0:4891", "http://127.0.0.1:4891/?c=x"),
            ("[::]:4891", "http://[::1]:4891/?c=x"),
            ("192.168.1.5:4891", "http://192.168.1.5:4891/?c=x"),
        ];
        for (bound, expected) in cases {
            let bound: SocketAddr = bound.parse().unwrap();
            assert_eq!(code_url(bound, "", "x"), expected, "{bound}");
        }
    }

    #[test]
    fn the_printed_url_has_a_code_where_this_machine_uses_it() {
        let cases = [
            ("127.0.0.1:4891", "http://127.0.0.1:4891/?c=code"),
            ("[::1]:4891", "http://[::1]:4891/?c=code"),
            ("0.0.0.0:4891", "http://127.0.0.1:4891/?c=code"),
            ("192.168.1.5:4891", "http://192.168.1.5:4891/?t=token"),
        ];
        for (bound, expected) in cases {
            let bound: SocketAddr = bound.parse().unwrap();
            let printed = printed_url(bound, "code", "token");
            assert_eq!(printed, expected, "{bound}");
        }
    }

    #[test]
    fn other_devices_get_the_token_where_the_address_names_no_device() {
        let cases = [
            ("0.0.0.0:4891", Some("http://<this machine>:4891/?t=token")),
            ("[::]:4891", Some("http://<this machine>:4891/?t=token")),
            ("127.0.0.1:4891", None),
            ("192.168.1.5:4891", None),
        ];
        for (bound, expected) in cases {
            let bound: SocketAddr = bound.parse().unwrap();
            let url = other_devices_url(bound, "token");
            assert_eq!(url.as_deref(), expected, "{bound}");
        }
    }

    #[test]
    fn a_browser_opens_only_with_a_display_on_linux() {
        let cases = [
            (true, &[][..], false),
            (true, &["DISPLAY"][..], true),
            (true, &["WAYLAND_DISPLAY"][..], true),
            (false, &[][..], true),
        ];
        for (linux, set, expected) in cases {
            let display = has_display(linux, |name| set.contains(&name));
            assert_eq!(display, expected, "linux {linux}, {set:?}");
        }
    }

    #[test]
    fn args_are_consistent() {
        use clap::CommandFactory;
        Args::command().debug_assert();
    }

    const LOCALHOST: IpAddr = IpAddr::V4(Ipv4Addr::LOCALHOST);

    /// Holds a port that the OS picked as free, so the test knows it is busy.
    async fn busy_port() -> (TcpListener, u16) {
        let listener = TcpListener::bind((LOCALHOST, 0)).await.unwrap();
        let port = listener.local_addr().unwrap().port();
        (listener, port)
    }

    #[tokio::test]
    async fn busy_port_falls_back_to_a_later_one() {
        let (_held, busy) = busy_port().await;
        let listener = bind_first_free(LOCALHOST, busy, 10).await.unwrap();
        let port = listener.local_addr().unwrap().port();
        assert!(port > busy && port < busy + 10, "got {port}, busy {busy}");
    }

    #[tokio::test]
    async fn other_bind_error_stops_the_fallback() {
        // TEST-NET-1: no machine has this address.
        let foreign = IpAddr::V4(Ipv4Addr::new(192, 0, 2, 1));
        let error = bind_first_free(foreign, 4891, 10).await.unwrap_err();
        assert_eq!(error.kind(), ErrorKind::AddrNotAvailable);
    }

    #[tokio::test]
    async fn all_ports_busy_is_an_error() {
        let (_held, busy) = busy_port().await;
        let error = bind_first_free(LOCALHOST, busy, 1).await.unwrap_err();
        assert_eq!(error.kind(), ErrorKind::AddrInUse);
    }
}
