use std::fs;
use std::path::PathBuf;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(rel: &str) -> String {
    fs::read_to_string(repo_root().join(rel)).unwrap_or_else(|err| panic!("read {rel}: {err}"))
}

#[test]
fn caddyfile_upgrades_websockets_and_sets_security_headers() {
    let caddy = read("infra/hardening/Caddyfile");
    for needle in [
        "reverse_proxy",
        "header_up Host",
        "header_up X-Forwarded-For",
        "header_up X-Forwarded-Proto",
        "Strict-Transport-Security",
        "Content-Security-Policy",
        "flush_interval -1",
        "127.0.0.1:3456",
    ] {
        assert!(caddy.contains(needle), "Caddyfile missing `{needle}`");
    }
}

#[test]
fn nginx_upgrades_websockets_and_sets_security_headers() {
    let nginx = read("infra/hardening/nginx.conf");
    for needle in [
        "proxy_http_version 1.1",
        "proxy_set_header Upgrade $http_upgrade",
        "proxy_set_header Connection $connection_upgrade",
        "proxy_set_header X-Forwarded-For $remote_addr",
        "proxy_read_timeout",
        "proxy_buffering off",
        "Strict-Transport-Security",
        "Content-Security-Policy",
        "limit_conn",
        "127.0.0.1:3456",
    ] {
        assert!(nginx.contains(needle), "nginx.conf missing `{needle}`");
    }
}
