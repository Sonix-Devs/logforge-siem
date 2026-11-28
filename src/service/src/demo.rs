//! Seeded deterministic synthetic data generator for `logforge demo load`.
//! Populates realistic hosts, users, sources, brute-force attacks, lateral movement sequences,
//! web path traversal/scanning bursts, firewall denies, background noise, alerts, and an active case.
//! Every synthetic record carries `is_demo = true` so `logforge demo clear` removes it cleanly.

use chrono::{DateTime, Duration, Utc};
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;

/// Seeded synthetic batch per demo source.
pub struct DemoSourceBatch {
    pub name: &'static str,
    pub location: &'static str,
    pub parser: logforge_core::ParserKind,
    pub lines: Vec<String>,
}

/// Generates deterministic, seeded synthetic log lines across multiple hosts, users, and attack scenarios.
pub fn generate_demo_batches(now: DateTime<Utc>, seed: u64) -> Vec<DemoSourceBatch> {
    let mut rng = ChaCha8Rng::seed_from_u64(seed);
    let base = now - Duration::minutes(45);

    // 1. Linux SSH syslog (RFC 5424): background logins + brute-force + compromise sequence + lateral movement
    let mut ssh_lines = Vec::new();
    let normal_users = ["alice", "bob", "charlie", "ops"];
    let internal_hosts = ["bastion01", "app01", "db01", "filesrv01"];

    for i in 0..80 {
        let ts = (base + Duration::seconds(i * 20)).to_rfc3339();
        let u = normal_users[rng.random_range(0..normal_users.len())];
        let h = internal_hosts[rng.random_range(0..internal_hosts.len())];
        let ip = format!("10.20.1.{}", rng.random_range(10..50));
        ssh_lines.push(format!(
            "<86>1 {ts} {h} sshd 2100 - - Accepted publickey for {u} from {ip} port 52000 ssh2"
        ));
    }

    // Brute force from 198.51.100.214 followed by compromise of account 'deploy'
    let attack_t0 = base + Duration::minutes(12);
    for attempt in 0..7 {
        let ts = (attack_t0 + Duration::seconds(attempt * 8)).to_rfc3339();
        ssh_lines.push(format!(
            "<38>1 {ts} bastion01 sshd 4412 - - Failed password for deploy from 198.51.100.214 port {} ssh2",
            49100 + attempt
        ));
    }
    let comp_ts = (attack_t0 + Duration::seconds(75)).to_rfc3339();
    ssh_lines.push(format!(
        "<86>1 {comp_ts} bastion01 sshd 4499 - - Accepted password for deploy from 198.51.100.214 port 49250 ssh2"
    ));

    // Lateral movement: 'deploy' authenticates across app01 and db01 within minutes, then escalates via sudo
    let lat1 = (attack_t0 + Duration::seconds(140)).to_rfc3339();
    let lat2 = (attack_t0 + Duration::seconds(210)).to_rfc3339();
    let priv_ts = (attack_t0 + Duration::seconds(260)).to_rfc3339();
    ssh_lines.push(format!(
        "<86>1 {lat1} app01 sshd 5102 - - Accepted publickey for deploy from 10.20.0.5 port 55100 ssh2"
    ));
    ssh_lines.push(format!(
        "<86>1 {lat2} db01 sshd 6201 - - Accepted publickey for deploy from 10.20.0.5 port 55110 ssh2"
    ));
    ssh_lines.push(format!(
        "<85>1 {priv_ts} db01 sudo 6240 - - user=deploy action=privilege_escalation outcome=success msg=\"COMMAND=/usr/bin/cat /etc/shadow\""
    ));

    // 2. Nginx combined access log: normal traffic + scanner 404 burst + path traversal probe
    let mut web_lines = Vec::new();
    let paths = [
        "/",
        "/health",
        "/static/app.css",
        "/login",
        "/api/v1/status",
    ];
    for i in 0..90 {
        let dt = (base + Duration::seconds(i * 18)).format("%d/%b/%Y:%H:%M:%S +0000");
        let path = paths[rng.random_range(0..paths.len())];
        let ip = format!("203.0.113.{}", rng.random_range(2..40));
        web_lines.push(format!(
            "{ip} - - [{dt}] \"GET {path} HTTP/1.1\" 200 1420 \"-\" \"Mozilla/5.0\""
        ));
    }
    let scan_t0 = base + Duration::minutes(22);
    let scan_paths = [
        "/.env",
        "/wp-login.php",
        "/phpmyadmin/",
        "/.git/config",
        "/admin.bak",
        "/backup.sql",
        "/server-status",
        "/config.php.bak",
        "/api/debug",
        "/../../etc/passwd",
    ];
    for (idx, p) in scan_paths.iter().enumerate() {
        let dt = (scan_t0 + Duration::seconds(idx as i64 * 3)).format("%d/%b/%Y:%H:%M:%S +0000");
        web_lines.push(format!(
            "198.51.100.77 - - [{dt}] \"GET {p} HTTP/1.1\" 404 289 \"-\" \"Nuclei/3.1\""
        ));
    }

    // 3. Windows-style JSON security log + perimeter firewall key=value denies
    let mut win_json_lines = Vec::new();
    for i in 0..30 {
        let ts = (base + Duration::seconds(i * 40)).to_rfc3339();
        let u = normal_users[rng.random_range(0..normal_users.len())];
        win_json_lines.push(format!(
            "{{\"ts\":\"{ts}\",\"host\":\"dc01\",\"user\":\"{u}\",\"src_ip\":\"10.20.2.15\",\"action\":\"logon\",\"outcome\":\"success\",\"process\":\"lsass\",\"severity\":\"informational\",\"event_id\":4624,\"message\":\"Account logged on\"}}"
        ));
    }
    for i in 0..6 {
        let ts = (base + Duration::minutes(30) + Duration::seconds(i * 10)).to_rfc3339();
        win_json_lines.push(format!(
            "{{\"ts\":\"{ts}\",\"host\":\"dc01\",\"user\":\"svc_sql\",\"src_ip\":\"10.20.9.99\",\"action\":\"logon\",\"outcome\":\"failure\",\"process\":\"lsass\",\"severity\":\"medium\",\"event_id\":4625,\"message\":\"Logon failure: unknown user name or bad password\"}}"
        ));
    }

    let mut fw_lines = Vec::new();
    for i in 0..14 {
        let ts = (base + Duration::minutes(18) + Duration::seconds(i * 4)).to_rfc3339();
        let dpt = 445 + (i % 4);
        fw_lines.push(format!(
            "ts={ts} host=fw01 src_ip=203.0.113.200 dst_ip=10.20.0.10 dst_port={dpt} action=deny outcome=denied process=nftables severity=medium msg=\"inbound smb/rpc blocked\""
        ));
    }

    vec![
        DemoSourceBatch {
            name: "demo-linux-ssh",
            location: "demo://linux-ssh.log",
            parser: logforge_core::ParserKind::Rfc5424,
            lines: ssh_lines,
        },
        DemoSourceBatch {
            name: "demo-web-access",
            location: "demo://nginx-access.log",
            parser: logforge_core::ParserKind::WebCombined,
            lines: web_lines,
        },
        DemoSourceBatch {
            name: "demo-windows-auth",
            location: "demo://windows-security.jsonl",
            parser: logforge_core::ParserKind::JsonLines,
            lines: win_json_lines,
        },
        DemoSourceBatch {
            name: "demo-perimeter-fw",
            location: "demo://firewall.kv.log",
            parser: logforge_core::ParserKind::KeyValue,
            lines: fw_lines,
        },
    ]
}
