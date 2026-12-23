pub(crate) const CA_CERT: &str = "files/certs/ca.der";

use std::fs;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

const SOCKET_FILE: &str = "php-fpm.sock";
const CONF_FILE: &str = "php-fpm.conf";
const PID_FILE: &str = "php-fpm.pid";
const ERROR_FILE: &str = "php-fpm.error.log";

pub struct FpmInstance {
    child: Child,
    path: PathBuf,
}

impl FpmInstance {
    pub fn start() -> Self {
        let dir = PathBuf::from(".");

        let path = std::fs::canonicalize(&dir).expect("full path");
        let socket_path = path.join(SOCKET_FILE);
        let conf_path = path.join(CONF_FILE);
        let conf = format!(
            "[global]\n\
             pid = {pid}\n\
             error_log = {log}\n\
             daemonize = no\n\
             [www]\n\
             listen = {sock}\n\
             pm = static\n\
             pm.max_children = 2\n\
             clear_env = no\n",
            pid = path.join(PID_FILE).display(),
            log = path.join(ERROR_FILE).display(),
            sock = socket_path.display(),
        );

        fs::write(&conf_path, conf).expect("write php-fpm.conf");

        let bin = std::env::var("PHP_FPM_BIN").unwrap_or_else(|_| "php-fpm".into());
        let child = Command::new(bin)
            .args(["--nodaemonize", "--fpm-config"])
            .arg(&conf_path)
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn php-fpm");

        wait_for_socket(&socket_path, Duration::from_secs(3));

        Self { child, path }
    }
}

impl Drop for FpmInstance {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_file(self.path.join(PID_FILE));
        let _ = std::fs::remove_file(self.path.join(SOCKET_FILE));
        let _ = std::fs::remove_file(self.path.join(ERROR_FILE));
        let _ = std::fs::remove_file(self.path.join(CONF_FILE));
    }
}

fn wait_for_socket(path: &Path, timeout: Duration) {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if path.exists() && UnixStream::connect(path).is_ok() {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("timed out waiting for php-fpm socket at {}", path.display());
}
