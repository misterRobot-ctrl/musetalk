use crate::storage::{ProxyPool, SubscriptionNode};
use base64::Engine as _;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::time::Duration;
use url::Url;

const MAX_PARSED_NODES: usize = 200;
const MAX_ACTIVE_NODES_PER_POOL: usize = 40;

fn stable_node_id(protocol: &str, server: &str, port: u16, name: &str) -> String {
  let mut hasher = Sha256::new();
  hasher.update(protocol.as_bytes());
  hasher.update(b":");
  hasher.update(server.as_bytes());
  hasher.update(b":");
  hasher.update(port.to_string().as_bytes());
  hasher.update(b":");
  hasher.update(name.as_bytes());
  let digest = hasher.finalize();
  format!(
    "sb_{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
    digest[0], digest[1], digest[2], digest[3], digest[4], digest[5]
  )
}

fn decode_base64_flexible(raw: &str) -> Option<String> {
  let cleaned: String = raw
    .trim()
    .chars()
    .filter(|c| !c.is_ascii_whitespace())
    .collect();
  if cleaned.is_empty() {
    return None;
  }
  let std_normalized = cleaned.replace('-', "+").replace('_', "/");
  let pad_len = (4 - (std_normalized.len() % 4)) % 4;
  let padded = format!("{std_normalized}{}", "=".repeat(pad_len));
  let bytes = base64::engine::general_purpose::STANDARD
    .decode(padded.as_bytes())
    .or_else(|_| base64::engine::general_purpose::STANDARD_NO_PAD.decode(std_normalized.as_bytes()))
    .or_else(|_| base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(cleaned.as_bytes()))
    .ok()?;
  String::from_utf8(bytes).ok()
}

fn percent_decode(raw: &str) -> String {
  percent_decode_bytes(raw.as_bytes())
}

fn percent_decode_bytes(bytes: &[u8]) -> String {
  let mut out = Vec::with_capacity(bytes.len());
  let mut i = 0;
  while i < bytes.len() {
    if bytes[i] == b'%' && i + 2 < bytes.len() {
      let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).ok();
      if let Some(h) = hex {
        if let Ok(val) = u8::from_str_radix(h, 16) {
          out.push(val);
          i += 3;
          continue;
        }
      }
    } else if bytes[i] == b'+' {
      out.push(b' ');
      i += 1;
      continue;
    }
    out.push(bytes[i]);
    i += 1;
  }
  String::from_utf8_lossy(&out).to_string()
}

fn val_as_str(v: &Value) -> Option<String> {
  match v {
    Value::String(s) => {
      let t = s.trim();
      if t.is_empty() {
        None
      } else {
        Some(t.to_string())
      }
    }
    Value::Number(n) => Some(n.to_string()),
    _ => None,
  }
}

fn val_as_u16(v: &Value) -> Option<u16> {
  match v {
    Value::Number(n) => n.as_u64().and_then(|x| u16::try_from(x).ok()),
    Value::String(s) => {
      let t = s.trim();
      if let Ok(p) = t.parse::<u16>() {
        return Some(p);
      }
      let first = t.split([',', '-', '/']).next()?.trim();
      first.parse::<u16>().ok()
    }
    _ => None,
  }
}

fn val_as_bool(v: &Value) -> Option<bool> {
  match v {
    Value::Bool(b) => Some(*b),
    Value::Number(n) => n.as_i64().map(|x| x != 0),
    Value::String(s) => match s.trim().to_ascii_lowercase().as_str() {
      "1" | "true" | "yes" | "tls" => Some(true),
      "0" | "false" | "no" | "none" | "" => Some(false),
      _ => None,
    },
    _ => None,
  }
}

fn build_tls_object(
  enabled: bool,
  server_name: Option<String>,
  insecure: bool,
  alpn: Vec<String>,
  fingerprint: Option<String>,
  reality_pk: Option<String>,
  reality_sid: Option<String>,
) -> Option<Value> {
  if !enabled && reality_pk.is_none() {
    return None;
  }
  let mut tls = serde_json::Map::new();
  tls.insert("enabled".to_string(), json!(true));
  if let Some(sni) = server_name.filter(|s| !s.is_empty()) {
    tls.insert("server_name".to_string(), json!(sni));
  }
  if insecure {
    tls.insert("insecure".to_string(), json!(true));
  }
  if !alpn.is_empty() {
    tls.insert("alpn".to_string(), json!(alpn));
  }
  if let Some(fp) = fingerprint.filter(|s| !s.is_empty()) {
    tls.insert(
      "utls".to_string(),
      json!({ "enabled": true, "fingerprint": fp }),
    );
  }
  if let Some(pk) = reality_pk.filter(|s| !s.is_empty()) {
    let mut reality = serde_json::Map::new();
    reality.insert("enabled".to_string(), json!(true));
    reality.insert("public_key".to_string(), json!(pk));
    if let Some(sid) = reality_sid.filter(|s| !s.is_empty()) {
      reality.insert("short_id".to_string(), json!(sid));
    }
    tls.insert("reality".to_string(), Value::Object(reality));
  }
  Some(Value::Object(tls))
}

fn build_transport_object(
  net: Option<&str>,
  path: Option<String>,
  host: Option<String>,
  service_name: Option<String>,
) -> Option<Value> {
  let kind = net?.trim().to_ascii_lowercase();
  match kind.as_str() {
    "ws" => {
      let mut obj = serde_json::Map::new();
      obj.insert("type".to_string(), json!("ws"));
      if let Some(p) = path.filter(|s| !s.is_empty()) {
        obj.insert("path".to_string(), json!(p));
      }
      if let Some(h) = host.filter(|s| !s.is_empty()) {
        obj.insert("headers".to_string(), json!({ "Host": h }));
      }
      Some(Value::Object(obj))
    }
    "grpc" => {
      let mut obj = serde_json::Map::new();
      obj.insert("type".to_string(), json!("grpc"));
      if let Some(sn) = service_name.or(path).filter(|s| !s.is_empty()) {
        obj.insert("service_name".to_string(), json!(sn));
      }
      Some(Value::Object(obj))
    }
    "h2" | "http" => {
      let mut obj = serde_json::Map::new();
      obj.insert("type".to_string(), json!("http"));
      if let Some(p) = path.filter(|s| !s.is_empty()) {
        obj.insert("path".to_string(), json!(p));
      }
      if let Some(h) = host.filter(|s| !s.is_empty()) {
        let hosts: Vec<String> = h
          .split(',')
          .map(str::trim)
          .filter(|s| !s.is_empty())
          .map(ToString::to_string)
          .collect();
        if !hosts.is_empty() {
          obj.insert("host".to_string(), json!(hosts));
        }
      }
      Some(Value::Object(obj))
    }
    _ => None,
  }
}

fn make_node(protocol: &str, name: String, server: String, port: u16, outbound: Value) -> SubscriptionNode {
  let clean_name = if name.trim().is_empty() {
    format!("{server}:{port}")
  } else {
    name.trim().to_string()
  };
  let id = stable_node_id(protocol, &server, port, &clean_name);
  SubscriptionNode {
    id,
    name: clean_name,
    protocol: protocol.to_string(),
    server,
    port,
    outbound,
    enabled: true,
  }
}

fn convert_clash_proxy_to_node(obj: &Value) -> Option<SubscriptionNode> {
  let raw_type = obj.get("type").and_then(val_as_str)?.to_ascii_lowercase();
  let server = obj.get("server").and_then(val_as_str)?;
  let port = obj.get("port").and_then(val_as_u16).filter(|p| *p > 0)?;
  let name = obj
    .get("name")
    .and_then(val_as_str)
    .unwrap_or_else(|| format!("{server}:{port}"));

  let skip_cert = obj
    .get("skip-cert-verify")
    .and_then(val_as_bool)
    .unwrap_or(false);
  let fp = obj
    .get("client-fingerprint")
    .or_else(|| obj.get("fingerprint"))
    .and_then(val_as_str);
  let alpn: Vec<String> = obj
    .get("alpn")
    .and_then(|v| v.as_array())
    .map(|arr| {
      arr
        .iter()
        .filter_map(val_as_str)
        .collect::<Vec<_>>()
    })
    .unwrap_or_default();

  let net = obj.get("network").and_then(val_as_str);
  let ws_opts = obj.get("ws-opts");
  let grpc_opts = obj.get("grpc-opts");
  let h2_opts = obj.get("h2-opts");

  let transport = match net.as_deref() {
    Some("ws") => {
      let path = ws_opts.and_then(|w| w.get("path")).and_then(val_as_str);
      let host = ws_opts
        .and_then(|w| w.get("headers"))
        .and_then(|h| h.get("Host").or_else(|| h.get("host")))
        .and_then(val_as_str);
      build_transport_object(Some("ws"), path, host, None)
    }
    Some("grpc") => {
      let sn = grpc_opts
        .and_then(|g| g.get("grpc-service-name"))
        .and_then(val_as_str);
      build_transport_object(Some("grpc"), None, None, sn)
    }
    Some("h2") | Some("http") => {
      let path = h2_opts.and_then(|h| h.get("path")).and_then(val_as_str);
      let host = h2_opts
        .and_then(|h| h.get("host"))
        .and_then(|v| v.as_array())
        .and_then(|arr| arr.first())
        .and_then(val_as_str);
      build_transport_object(Some("http"), path, host, None)
    }
    _ => None,
  };

  match raw_type.as_str() {
    "ss" | "shadowsocks" => {
      let method = obj.get("cipher").and_then(val_as_str)?;
      let password = obj.get("password").and_then(val_as_str)?;
      let outbound = json!({
        "type": "shadowsocks",
        "server": server,
        "server_port": port,
        "method": method,
        "password": password,
      });
      Some(make_node("ss", name, server, port, outbound))
    }
    "vmess" => {
      let uuid = obj.get("uuid").and_then(val_as_str)?;
      let security = obj
        .get("cipher")
        .and_then(val_as_str)
        .unwrap_or_else(|| "auto".to_string());
      let alter_id = obj
        .get("alterId")
        .or_else(|| obj.get("alter_id"))
        .and_then(val_as_u16)
        .unwrap_or(0);
      let tls_enabled = obj.get("tls").and_then(val_as_bool).unwrap_or(false);
      let sni = obj
        .get("servername")
        .or_else(|| obj.get("sni"))
        .and_then(val_as_str);
      let mut out = serde_json::Map::new();
      out.insert("type".to_string(), json!("vmess"));
      out.insert("server".to_string(), json!(server));
      out.insert("server_port".to_string(), json!(port));
      out.insert("uuid".to_string(), json!(uuid));
      out.insert("security".to_string(), json!(security));
      out.insert("alter_id".to_string(), json!(alter_id));
      if let Some(tls) = build_tls_object(tls_enabled, sni, skip_cert, alpn, fp, None, None) {
        out.insert("tls".to_string(), tls);
      }
      if let Some(tr) = transport {
        out.insert("transport".to_string(), tr);
      }
      Some(make_node("vmess", name, server, port, Value::Object(out)))
    }
    "vless" => {
      let uuid = obj.get("uuid").and_then(val_as_str)?;
      let flow = obj.get("flow").and_then(val_as_str);
      let tls_enabled = obj.get("tls").and_then(val_as_bool).unwrap_or(false);
      let sni = obj
        .get("servername")
        .or_else(|| obj.get("sni"))
        .and_then(val_as_str);
      let reality = obj.get("reality-opts");
      let r_pk = reality.and_then(|r| r.get("public-key")).and_then(val_as_str);
      let r_sid = reality.and_then(|r| r.get("short-id")).and_then(val_as_str);
      let mut out = serde_json::Map::new();
      out.insert("type".to_string(), json!("vless"));
      out.insert("server".to_string(), json!(server));
      out.insert("server_port".to_string(), json!(port));
      out.insert("uuid".to_string(), json!(uuid));
      if let Some(fl) = flow {
        out.insert("flow".to_string(), json!(fl));
      }
      if let Some(tls) = build_tls_object(tls_enabled || r_pk.is_some(), sni, skip_cert, alpn, fp, r_pk, r_sid) {
        out.insert("tls".to_string(), tls);
      }
      if let Some(tr) = transport {
        out.insert("transport".to_string(), tr);
      }
      Some(make_node("vless", name, server, port, Value::Object(out)))
    }
    "trojan" => {
      let password = obj.get("password").and_then(val_as_str)?;
      let sni = obj
        .get("sni")
        .or_else(|| obj.get("servername"))
        .and_then(val_as_str)
        .unwrap_or_else(|| server.clone());
      let mut out = serde_json::Map::new();
      out.insert("type".to_string(), json!("trojan"));
      out.insert("server".to_string(), json!(server));
      out.insert("server_port".to_string(), json!(port));
      out.insert("password".to_string(), json!(password));
      if let Some(tls) = build_tls_object(true, Some(sni), skip_cert, alpn, fp, None, None) {
        out.insert("tls".to_string(), tls);
      }
      if let Some(tr) = transport {
        out.insert("transport".to_string(), tr);
      }
      Some(make_node("trojan", name, server, port, Value::Object(out)))
    }
    "hysteria2" => {
      let password = obj.get("password").and_then(val_as_str)?;
      let sni = obj
        .get("sni")
        .or_else(|| obj.get("servername"))
        .and_then(val_as_str)
        .unwrap_or_else(|| server.clone());
      let mut out = serde_json::Map::new();
      out.insert("type".to_string(), json!("hysteria2"));
      out.insert("server".to_string(), json!(server));
      out.insert("server_port".to_string(), json!(port));
      out.insert("password".to_string(), json!(password));
      if let Some(obfs) = obj.get("obfs").and_then(val_as_str) {
        let mut obfs_obj = serde_json::Map::new();
        obfs_obj.insert("type".to_string(), json!(obfs));
        if let Some(obfs_pw) = obj.get("obfs-password").and_then(val_as_str) {
          obfs_obj.insert("password".to_string(), json!(obfs_pw));
        }
        out.insert("obfs".to_string(), Value::Object(obfs_obj));
      }
      if let Some(tls) = build_tls_object(true, Some(sni), skip_cert, alpn, None, None, None) {
        out.insert("tls".to_string(), tls);
      }
      Some(make_node("hysteria2", name, server, port, Value::Object(out)))
    }
    "tuic" => {
      let uuid = obj.get("uuid").and_then(val_as_str)?;
      let password = obj.get("password").and_then(val_as_str).unwrap_or_default();
      let sni = obj
        .get("sni")
        .or_else(|| obj.get("servername"))
        .and_then(val_as_str)
        .unwrap_or_else(|| server.clone());
      let cc = obj
        .get("congestion-controller")
        .and_then(val_as_str)
        .unwrap_or_else(|| "bbr".to_string());
      let mut out = serde_json::Map::new();
      out.insert("type".to_string(), json!("tuic"));
      out.insert("server".to_string(), json!(server));
      out.insert("server_port".to_string(), json!(port));
      out.insert("uuid".to_string(), json!(uuid));
      if !password.is_empty() {
        out.insert("password".to_string(), json!(password));
      }
      out.insert("congestion_control".to_string(), json!(cc));
      if let Some(tls) = build_tls_object(true, Some(sni), skip_cert, alpn, None, None, None) {
        out.insert("tls".to_string(), tls);
      }
      Some(make_node("tuic", name, server, port, Value::Object(out)))
    }
    "wireguard" => {
      // Clash Meta wireguard: ip / ipv6 are the local tunnel addresses.
      let private_key = obj.get("private-key").and_then(val_as_str)?;
      let public_key = obj.get("public-key").and_then(val_as_str)?;
      let mut local_address: Vec<String> = Vec::new();
      if let Some(ip) = obj.get("ip").and_then(val_as_str) {
        local_address.push(if ip.contains('/') { ip } else { format!("{ip}/32") });
      }
      if let Some(ip6) = obj.get("ipv6").and_then(val_as_str) {
        local_address.push(if ip6.contains('/') { ip6 } else { format!("{ip6}/128") });
      }
      if local_address.is_empty() {
        return None;
      }
      let mut out = serde_json::Map::new();
      out.insert("type".to_string(), json!("wireguard"));
      out.insert("server".to_string(), json!(server));
      out.insert("server_port".to_string(), json!(port));
      out.insert("private_key".to_string(), json!(private_key));
      out.insert("peer_public_key".to_string(), json!(public_key));
      if let Some(psk) = obj.get("pre-shared-key").and_then(val_as_str).filter(|s| !s.is_empty()) {
        out.insert("pre_shared_key".to_string(), json!(psk));
      }
      out.insert("local_address".to_string(), json!(local_address));
      if let Some(m) = obj.get("mtu").and_then(val_as_u16).filter(|m| *m > 0) {
        out.insert("mtu".to_string(), json!(m));
      }
      if let Some(reserved) = obj.get("reserved").and_then(|v| v.as_array()) {
        let parsed: Vec<u64> = reserved.iter().filter_map(|v| v.as_u64()).collect();
        if parsed.len() == 3 {
          out.insert("reserved".to_string(), json!(parsed));
        }
      }
      // Same app-internal metadata as the .conf importer (stripped by the
      // config builders): Clash Meta `dns` / `allowed-ips` for this peer.
      let wg_dns: Vec<String> = match obj.get("dns") {
        Some(Value::Array(items)) => items
          .iter()
          .filter_map(val_as_str)
          .filter(|s| s.trim().parse::<std::net::IpAddr>().is_ok())
          .map(|s| s.trim().to_string())
          .collect(),
        Some(v) => val_as_str(v)
          .filter(|s| s.trim().parse::<std::net::IpAddr>().is_ok())
          .map(|s| vec![s.trim().to_string()])
          .unwrap_or_default(),
        None => Vec::new(),
      };
      if !wg_dns.is_empty() {
        out.insert("_wg_dns".to_string(), json!(wg_dns));
      }
      if let Some(items) = obj.get("allowed-ips").and_then(|v| v.as_array()) {
        let mut allowed_ips = Vec::new();
        for item in items {
          // Malformed AllowedIPs: drop the node rather than guess scope.
          allowed_ips.push(normalize_wg_allowed_ip(&val_as_str(item)?)?);
        }
        if !allowed_ips.is_empty() {
          out.insert("_wg_allowed_ips".to_string(), json!(allowed_ips));
        }
      }
      Some(make_node("wireguard", name, server, port, Value::Object(out)))
    }
    "socks5" | "socks" => {
      let mut out = serde_json::Map::new();
      out.insert("type".to_string(), json!("socks"));
      out.insert("server".to_string(), json!(server));
      out.insert("server_port".to_string(), json!(port));
      out.insert("version".to_string(), json!("5"));
      if let Some(u) = obj.get("username").and_then(val_as_str) {
        out.insert("username".to_string(), json!(u));
      }
      if let Some(p) = obj.get("password").and_then(val_as_str) {
        out.insert("password".to_string(), json!(p));
      }
      Some(make_node("socks5", name, server, port, Value::Object(out)))
    }
    "http" => {
      let mut out = serde_json::Map::new();
      out.insert("type".to_string(), json!("http"));
      out.insert("server".to_string(), json!(server));
      out.insert("server_port".to_string(), json!(port));
      if let Some(u) = obj.get("username").and_then(val_as_str) {
        out.insert("username".to_string(), json!(u));
      }
      if let Some(p) = obj.get("password").and_then(val_as_str) {
        out.insert("password".to_string(), json!(p));
      }
      if obj.get("tls").and_then(val_as_bool).unwrap_or(false) {
        let sni = obj.get("sni").and_then(val_as_str);
        if let Some(tls) = build_tls_object(true, sni, skip_cert, alpn, None, None, None) {
          out.insert("tls".to_string(), tls);
        }
      }
      Some(make_node("http", name, server, port, Value::Object(out)))
    }
    _ => None,
  }
}

fn parse_query_map(url: &Url) -> std::collections::HashMap<String, String> {
  url
    .query_pairs()
    .map(|(k, v)| (k.to_ascii_lowercase(), v.to_string()))
    .collect()
}

fn parse_uri_line(raw_line: &str) -> Option<SubscriptionNode> {
  let line = raw_line.trim();
  if line.is_empty() || line.starts_with('#') {
    return None;
  }
  if let Some(rest) = line.strip_prefix("vmess://") {
    let decoded = decode_base64_flexible(rest)?;
    let v: Value = serde_json::from_str(&decoded).ok()?;
    let server = v.get("add").and_then(val_as_str)?;
    let port = v.get("port").and_then(val_as_u16).filter(|p| *p > 0)?;
    let uuid = v.get("id").and_then(val_as_str)?;
    let name = v
      .get("ps")
      .and_then(val_as_str)
      .unwrap_or_else(|| format!("{server}:{port}"));
    let alter_id = v.get("aid").and_then(val_as_u16).unwrap_or(0);
    let security = v
      .get("scy")
      .and_then(val_as_str)
      .unwrap_or_else(|| "auto".to_string());
    let net = v.get("net").and_then(val_as_str);
    let host = v.get("host").and_then(val_as_str);
    let path = v.get("path").and_then(val_as_str);
    let tls_enabled = v.get("tls").and_then(val_as_bool).unwrap_or(false);
    let sni = v.get("sni").and_then(val_as_str).or_else(|| host.clone());
    let fp = v.get("fp").and_then(val_as_str);
    let skip_cert = v
      .get("skip-cert-verify")
      .and_then(val_as_bool)
      .unwrap_or(false);
    let mut out = serde_json::Map::new();
    out.insert("type".to_string(), json!("vmess"));
    out.insert("server".to_string(), json!(server));
    out.insert("server_port".to_string(), json!(port));
    out.insert("uuid".to_string(), json!(uuid));
    out.insert("security".to_string(), json!(security));
    out.insert("alter_id".to_string(), json!(alter_id));
    if let Some(tls) = build_tls_object(tls_enabled, sni, skip_cert, vec![], fp, None, None) {
      out.insert("tls".to_string(), tls);
    }
    if let Some(tr) = build_transport_object(net.as_deref(), path, host.clone(), None) {
      out.insert("transport".to_string(), tr);
    }
    return Some(make_node("vmess", name, server, port, Value::Object(out)));
  }

  if let Some(rest) = line.strip_prefix("ss://") {
    let (main_part, frag) = match rest.split_once('#') {
      Some((a, b)) => (a, Some(percent_decode(b))),
      None => (rest, None),
    };
    let (without_q, _) = main_part.split_once('?').unwrap_or((main_part, ""));
    let (creds, host_port) = if let Some((left, right)) = without_q.split_once('@') {
      let decoded = decode_base64_flexible(left).unwrap_or_else(|| percent_decode(left));
      (decoded, right.to_string())
    } else {
      let decoded = decode_base64_flexible(without_q)?;
      let (left, right) = decoded.rsplit_once('@')?;
      (left.to_string(), right.to_string())
    };
    let (method, password) = creds.split_once(':')?;
    let (server, port_str) = host_port.trim_end_matches('/').rsplit_once(':')?;
    let clean_server = server.trim_matches(['[', ']']).to_string();
    let port: u16 = port_str.parse().ok().filter(|p| *p > 0)?;
    let name = frag.unwrap_or_else(|| format!("{clean_server}:{port}"));
    let outbound = json!({
      "type": "shadowsocks",
      "server": clean_server,
      "server_port": port,
      "method": method,
      "password": password,
    });
    return Some(make_node("ss", name, clean_server, port, outbound));
  }

  let parsed = Url::parse(line).ok()?;
  let scheme = parsed.scheme().to_ascii_lowercase();
  let server = parsed.host_str()?.trim_matches(['[', ']']).to_string();
  let port = parsed.port()?;
  let name = parsed
    .fragment()
    .map(percent_decode)
    .filter(|s| !s.is_empty())
    .unwrap_or_else(|| format!("{server}:{port}"));
  let q = parse_query_map(&parsed);
  let insecure = q
    .get("insecure")
    .or_else(|| q.get("allowinsecure"))
    .or_else(|| q.get("skip-cert-verify"))
    .is_some_and(|v| v == "1" || v.eq_ignore_ascii_case("true"));
  let sni = q
    .get("sni")
    .or_else(|| q.get("peer"))
    .cloned()
    .filter(|s| !s.is_empty());
  let fp = q.get("fp").cloned().filter(|s| !s.is_empty());
  let alpn: Vec<String> = q
    .get("alpn")
    .map(|v| {
      v.split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .collect()
    })
    .unwrap_or_default();

  match scheme.as_str() {
    "vless" => {
      let uuid = percent_decode(parsed.username());
      if uuid.is_empty() {
        return None;
      }
      let flow = q.get("flow").cloned().filter(|s| !s.is_empty());
      let sec = q.get("security").map(|s| s.to_ascii_lowercase()).unwrap_or_default();
      let r_pk = q.get("pbk").cloned().filter(|s| !s.is_empty());
      let r_sid = q.get("sid").cloned().filter(|s| !s.is_empty());
      let tls_enabled = sec == "tls" || sec == "reality" || r_pk.is_some();
      let net = q.get("type").map(String::as_str);
      let tr = build_transport_object(
        net,
        q.get("path").cloned(),
        q.get("host").cloned(),
        q.get("servicename").cloned(),
      );
      let mut out = serde_json::Map::new();
      out.insert("type".to_string(), json!("vless"));
      out.insert("server".to_string(), json!(server));
      out.insert("server_port".to_string(), json!(port));
      out.insert("uuid".to_string(), json!(uuid));
      if let Some(fl) = flow {
        out.insert("flow".to_string(), json!(fl));
      }
      if let Some(tls) = build_tls_object(tls_enabled, sni, insecure, alpn, fp, r_pk, r_sid) {
        out.insert("tls".to_string(), tls);
      }
      if let Some(t) = tr {
        out.insert("transport".to_string(), t);
      }
      Some(make_node("vless", name, server, port, Value::Object(out)))
    }
    "trojan" => {
      let password = percent_decode(parsed.username());
      if password.is_empty() {
        return None;
      }
      let net = q.get("type").map(String::as_str);
      let tr = build_transport_object(
        net,
        q.get("path").cloned(),
        q.get("host").cloned(),
        q.get("servicename").cloned(),
      );
      let mut out = serde_json::Map::new();
      out.insert("type".to_string(), json!("trojan"));
      out.insert("server".to_string(), json!(server));
      out.insert("server_port".to_string(), json!(port));
      out.insert("password".to_string(), json!(password));
      if let Some(tls) = build_tls_object(true, sni.or_else(|| Some(server.clone())), insecure, alpn, fp, None, None) {
        out.insert("tls".to_string(), tls);
      }
      if let Some(t) = tr {
        out.insert("transport".to_string(), t);
      }
      Some(make_node("trojan", name, server, port, Value::Object(out)))
    }
    "hysteria2" | "hy2" => {
      let password = percent_decode(parsed.username());
      if password.is_empty() {
        return None;
      }
      let mut out = serde_json::Map::new();
      out.insert("type".to_string(), json!("hysteria2"));
      out.insert("server".to_string(), json!(server));
      out.insert("server_port".to_string(), json!(port));
      out.insert("password".to_string(), json!(password));
      if let Some(obfs) = q.get("obfs").filter(|s| !s.is_empty()) {
        let mut o = serde_json::Map::new();
        o.insert("type".to_string(), json!(obfs));
        if let Some(pw) = q.get("obfs-password").filter(|s| !s.is_empty()) {
          o.insert("password".to_string(), json!(pw));
        }
        out.insert("obfs".to_string(), Value::Object(o));
      }
      if let Some(tls) = build_tls_object(true, sni.or_else(|| Some(server.clone())), insecure, alpn, None, None, None) {
        out.insert("tls".to_string(), tls);
      }
      Some(make_node("hysteria2", name, server, port, Value::Object(out)))
    }
    "tuic" => {
      let uuid = percent_decode(parsed.username());
      if uuid.is_empty() {
        return None;
      }
      let password = parsed.password().map(percent_decode).unwrap_or_default();
      let cc = q
        .get("congestion_control")
        .or_else(|| q.get("congestion-controller"))
        .cloned()
        .unwrap_or_else(|| "bbr".to_string());
      let mut out = serde_json::Map::new();
      out.insert("type".to_string(), json!("tuic"));
      out.insert("server".to_string(), json!(server));
      out.insert("server_port".to_string(), json!(port));
      out.insert("uuid".to_string(), json!(uuid));
      if !password.is_empty() {
        out.insert("password".to_string(), json!(password));
      }
      out.insert("congestion_control".to_string(), json!(cc));
      if let Some(tls) = build_tls_object(true, sni.or_else(|| Some(server.clone())), insecure, alpn, None, None, None) {
        out.insert("tls".to_string(), tls);
      }
      Some(make_node("tuic", name, server, port, Value::Object(out)))
    }
    "socks5" | "socks5h" | "socks" => {
      let mut out = serde_json::Map::new();
      out.insert("type".to_string(), json!("socks"));
      out.insert("server".to_string(), json!(server));
      out.insert("server_port".to_string(), json!(port));
      out.insert("version".to_string(), json!("5"));
      let u = percent_decode(parsed.username());
      if !u.is_empty() {
        out.insert("username".to_string(), json!(u));
      }
      if let Some(p) = parsed.password().map(percent_decode).filter(|s| !s.is_empty()) {
        out.insert("password".to_string(), json!(p));
      }
      Some(make_node("socks5", name, server, port, Value::Object(out)))
    }
    "http" | "https" => {
      let mut out = serde_json::Map::new();
      out.insert("type".to_string(), json!("http"));
      out.insert("server".to_string(), json!(server));
      out.insert("server_port".to_string(), json!(port));
      let u = percent_decode(parsed.username());
      if !u.is_empty() {
        out.insert("username".to_string(), json!(u));
      }
      if let Some(p) = parsed.password().map(percent_decode).filter(|s| !s.is_empty()) {
        out.insert("password".to_string(), json!(p));
      }
      if scheme == "https" {
        if let Some(tls) = build_tls_object(true, sni.or_else(|| Some(server.clone())), insecure, vec![], None, None, None) {
          out.insert("tls".to_string(), tls);
        }
      }
      Some(make_node("http", name, server, port, Value::Object(out)))
    }
    _ => None,
  }
}

fn push_unique_node(
  nodes: &mut Vec<SubscriptionNode>,
  seen_ids: &mut HashSet<String>,
  n: SubscriptionNode,
) {
  if nodes.len() < MAX_PARSED_NODES && seen_ids.insert(n.id.clone()) {
    nodes.push(n);
  }
}

/// Append a default CIDR prefix to a bare WireGuard tunnel address, mirroring
/// the Clash import path: /32 for IPv4, /128 for IPv6. sing-box rejects a
/// bare address such as "10.8.0.2" with a fatal decode error.
fn normalize_wg_address(addr: &str) -> String {
  if addr.contains('/') {
    addr.to_string()
  } else if addr.contains(':') {
    format!("{addr}/128")
  } else {
    format!("{addr}/32")
  }
}

/// Split a WireGuard endpoint ("host:port" or "[ipv6]:port") into (server, port).
fn parse_wg_endpoint(endpoint: &str) -> Option<(String, u16)> {
  if let Some(rest) = endpoint.strip_prefix('[') {
    let (host, tail) = rest.split_once(']')?;
    let port = tail.strip_prefix(':')?.parse::<u16>().ok().filter(|p| *p > 0)?;
    Some((host.to_string(), port))
  } else {
    let (host, port_s) = endpoint.rsplit_once(':')?;
    let port = port_s.parse::<u16>().ok().filter(|p| *p > 0)?;
    Some((host.to_string(), port))
  }
}

/// One [Peer] section of a WireGuard .conf file.
#[derive(Default)]
struct WgPeer {
  public_key: Option<String>,
  pre_shared_key: Option<String>,
  endpoint: Option<String>,
  reserved: Option<Vec<u64>>,
  /// AllowedIPs CIDRs for this peer (normalized, validated). Stored on the
  /// node outbound as `_wg_allowed_ips` metadata and turned into route
  /// rules by the config builder; empty means the .conf did not restrict
  /// destinations (treated as full tunnel).
  allowed_ips: Vec<String>,
  /// PersistentKeepalive parsed from this peer (or the [Interface] fallback).
  /// Validated here (0..=65535) but intentionally NOT emitted into the
  /// outbound: sing-box 1.11.4's wireguard outbound has no keepalive field
  /// in either format, verified with `sing-box check` (persistent_keepalive,
  /// persistent_keepalive_interval, keepalive and keep_alive are all
  /// rejected as unknown fields, at outbound and peers[] level). Keepalive
  /// only exists in the wireguard *endpoint* format
  /// (endpoints[].peers[].persistent_keepalive_interval), which is the
  /// deferred legacy-format migration. Emitting any of those names would
  /// make the generated config fail `sing-box check`. The value is kept so
  /// the migration can use it.
  keepalive: Option<u16>,
}

/// Validate/normalize one AllowedIPs entry: "10.0.0.0/8", "::/0", or a bare
/// IP (normalized to /32 or /128 like interface addresses). Returns None
/// for malformed entries so the import can fail loudly instead of silently
/// widening or narrowing the tunnel scope.
fn normalize_wg_allowed_ip(raw: &str) -> Option<String> {
  let raw = raw.trim();
  if raw.is_empty() {
    return None;
  }
  match raw.split_once('/') {
    Some((ip, prefix)) => {
      let addr: std::net::IpAddr = ip.trim().parse().ok()?;
      let prefix: u32 = prefix.trim().parse().ok()?;
      let max = if addr.is_ipv4() { 32 } else { 128 };
      if prefix > max {
        return None;
      }
      Some(format!("{addr}/{prefix}"))
    }
    None => {
      let addr: std::net::IpAddr = raw.parse().ok()?;
      Some(normalize_wg_address(&addr.to_string()))
    }
  }
}

/// Parse a WireGuard `.conf` file ([Interface]/[Peer] INI format) into one
/// sing-box wireguard outbound node per [Peer] section. sing-box 1.11 still
/// accepts the `wireguard` outbound type, so the nodes plug into the
/// existing pool pipeline (mixed inbound on 127.0.0.1 -> wireguard outbound)
/// unchanged. This is per-account proxying through WireGuard, NOT a
/// system-wide TUN VPN.
///
/// Returns an empty vec when the file is unusable (missing PrivateKey /
/// Address, no [Peer] section, a malformed keepalive, or any [Peer] section
/// missing PublicKey / Endpoint). Failing the whole import is deliberate: a
/// peer must never be dropped silently.
fn parse_wireguard_conf(raw: &str) -> Vec<SubscriptionNode> {
  // Pasting a multi-line .conf into a single-line <input> strips newlines in
  // browsers; when the text arrives flattened (no line breaks at all),
  // re-insert breaks before known headers/keys. Real file text (with
  // newlines) is parsed untouched so base64 keys can never be corrupted.
  let flattened;
  let raw = if raw.contains('\n') {
    raw
  } else {
    let mut s = raw.to_string();
    for marker in [
      "[Interface]",
      "[Peer]",
      "PrivateKey",
      "Address",
      "ListenPort",
      "MTU",
      "DNS",
      "PublicKey",
      "PresharedKey",
      "Endpoint",
      "AllowedIPs",
      "PersistentKeepalive",
    ] {
      s = s.replace(marker, &format!("\n{marker}"));
    }
    flattened = s;
    flattened.as_str()
  };

  let mut section = String::new();
  let mut private_key: Option<String> = None;
  let mut addresses: Vec<String> = Vec::new();
  // [Interface] DNS servers (IP literals only; search domains are dropped).
  // Stored on each node outbound as `_wg_dns` metadata so the config
  // builder can route this account's DNS through the tunnel to the
  // .conf-specified resolver instead of leaking to the local ISP.
  let mut dns_servers: Vec<String> = Vec::new();
  let mut mtu: Option<u64> = None;
  let mut interface_keepalive: Option<u16> = None;
  let mut keepalive_invalid = false;
  let mut allowed_ips_invalid = false;
  let mut peers: Vec<WgPeer> = Vec::new();
  let mut current_peer: Option<WgPeer> = None;

  for line in raw.lines() {
    let line = line.trim();
    if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
      continue;
    }
    if line.starts_with('[') && line.ends_with(']') {
      let next = line[1..line.len() - 1].trim().to_ascii_lowercase();
      if next == "peer" {
        // Starting a new [Peer] section finalizes the previous one.
        if let Some(peer) = current_peer.take() {
          peers.push(peer);
        }
        current_peer = Some(WgPeer::default());
      }
      section = next;
      continue;
    }
    let Some((key, value)) = line.split_once('=') else {
      continue;
    };
    let key = key.trim().to_ascii_lowercase();
    let value = value.trim().to_string();
    match (section.as_str(), key.as_str()) {
      ("interface", "privatekey") => private_key = Some(value),
      ("interface", "address") => {
        addresses = value
          .split(',')
          .map(|s| s.trim().to_string())
          .filter(|s| !s.is_empty())
          .collect();
      }
      ("interface", "mtu") => mtu = value.parse::<u64>().ok(),
      ("interface", "dns") => {
        dns_servers = value
          .split(',')
          .map(|s| s.trim())
          .filter(|s| s.parse::<std::net::IpAddr>().is_ok())
          .map(|s| s.to_string())
          .collect();
      }
      ("interface", "persistentkeepalive") => match value.parse::<u16>() {
        Ok(v) => interface_keepalive = Some(v),
        Err(_) => keepalive_invalid = true,
      },
      ("peer", "publickey") => {
        current_peer.get_or_insert_with(WgPeer::default).public_key = Some(value);
      }
      ("peer", "presharedkey") => {
        current_peer.get_or_insert_with(WgPeer::default).pre_shared_key = Some(value);
      }
      ("peer", "endpoint") => {
        current_peer.get_or_insert_with(WgPeer::default).endpoint = Some(value);
      }
      ("peer", "allowedips") => {
        let mut parsed = Vec::new();
        for entry in value.split(',').map(str::trim).filter(|s| !s.is_empty()) {
          match normalize_wg_allowed_ip(entry) {
            Some(cidr) => parsed.push(cidr),
            None => allowed_ips_invalid = true,
          }
        }
        current_peer.get_or_insert_with(WgPeer::default).allowed_ips = parsed;
      }
      ("peer", "reserved") => {
        let parsed: Vec<u64> = value
          .split(',')
          .filter_map(|s| s.trim().parse::<u64>().ok())
          .collect();
        if parsed.len() == 3 {
          current_peer.get_or_insert_with(WgPeer::default).reserved = Some(parsed);
        }
      }
      ("peer", "persistentkeepalive") => match value.parse::<u16>() {
        Ok(v) => {
          current_peer.get_or_insert_with(WgPeer::default).keepalive = Some(v);
        }
        Err(_) => keepalive_invalid = true,
      },
      _ => {}
    }
  }

  if let Some(peer) = current_peer.take() {
    peers.push(peer);
  }

  // A malformed keepalive means the pasted file is mangled: fail the whole
  // import instead of silently importing a tunnel with wrong settings.
  // Same for malformed AllowedIPs: guessing the intended tunnel scope
  // could silently widen or narrow which traffic enters the tunnel.
  if keepalive_invalid || allowed_ips_invalid {
    return Vec::new();
  }
  let private_key = match private_key.filter(|s| !s.is_empty()) {
    Some(k) => k,
    None => return Vec::new(),
  };
  if addresses.is_empty() || peers.is_empty() {
    return Vec::new();
  }
  let addresses: Vec<String> = addresses.iter().map(|a| normalize_wg_address(a)).collect();

  // Validate every peer before building any node: a peer without a public
  // key or a usable endpoint cannot become a node, and dropping it quietly
  // would leave the user with fewer tunnels than the file promised.
  let mut valid: Vec<(
    String,
    Option<String>,
    String,
    u16,
    Option<Vec<u64>>,
    Vec<String>,
  )> = Vec::new();
  for mut peer in peers {
    // A peer-level keepalive wins; an [Interface] keepalive is the fallback.
    if peer.keepalive.is_none() {
      peer.keepalive = interface_keepalive;
    }
    let public_key = match peer.public_key.filter(|s| !s.is_empty()) {
      Some(k) => k,
      None => return Vec::new(),
    };
    let endpoint = match peer.endpoint.filter(|s| !s.is_empty()) {
      Some(e) => e,
      None => return Vec::new(),
    };
    let (server, port) = match parse_wg_endpoint(&endpoint) {
      Some(v) => v,
      None => return Vec::new(),
    };
    valid.push((
      public_key,
      peer.pre_shared_key.filter(|s| !s.is_empty()),
      server,
      port,
      peer.reserved,
      peer.allowed_ips,
    ));
  }

  let multi = valid.len() > 1;
  let mut nodes = Vec::new();
  for (i, (public_key, pre_shared_key, server, port, reserved, allowed_ips)) in
    valid.into_iter().enumerate()
  {
    let mut out = serde_json::Map::new();
    out.insert("type".to_string(), json!("wireguard"));
    out.insert("server".to_string(), json!(server));
    out.insert("server_port".to_string(), json!(port));
    out.insert("private_key".to_string(), json!(&private_key));
    out.insert("peer_public_key".to_string(), json!(public_key));
    if let Some(psk) = pre_shared_key {
      out.insert("pre_shared_key".to_string(), json!(psk));
    }
    out.insert("local_address".to_string(), json!(&addresses));
    if let Some(m) = mtu.filter(|m| *m > 0) {
      out.insert("mtu".to_string(), json!(m));
    }
    if let Some(r) = reserved {
      out.insert("reserved".to_string(), json!(r));
    }
    // App-internal metadata (stripped by the config builders before the
    // outbound reaches sing-box, which rejects unknown fields): the .conf
    // DNS servers and AllowedIPs scope for this peer.
    if !dns_servers.is_empty() {
      out.insert("_wg_dns".to_string(), json!(&dns_servers));
    }
    if !allowed_ips.is_empty() {
      out.insert("_wg_allowed_ips".to_string(), json!(&allowed_ips));
    }
    // NOTE: no keepalive field is emitted here on purpose; see the
    // `keepalive` field on WgPeer for why sing-box 1.11.4 has none.
    let name = if multi {
      format!("WireGuard {server}:{port} #{}", i + 1)
    } else {
      format!("WireGuard {server}:{port}")
    };
    nodes.push(make_node("wireguard", name, server, port, Value::Object(out)));
  }
  nodes
}

pub fn parse_subscription_content(raw: &str) -> Result<Vec<SubscriptionNode>, String> {
  let trimmed = raw.trim();
  if trimmed.is_empty() {
    return Err("订阅内容为空".to_string());
  }

  let mut nodes = Vec::new();
  let mut seen_ids = HashSet::new();

  // WireGuard .conf import (one node per [Peer] section).
  let lower_head = trimmed.to_ascii_lowercase();
  if lower_head.contains("[interface]") && lower_head.contains("[peer]") {
    let nodes = parse_wireguard_conf(trimmed);
    if nodes.is_empty() {
      return Err("WireGuard 配置解析失败：缺少 PrivateKey / Address，或某个 [Peer] 缺少 PublicKey / Endpoint".to_string());
    }
    return Ok(nodes);
  }

  if trimmed.starts_with('{') {
    if let Ok(json_val) = serde_json::from_str::<Value>(trimmed) {
      if let Some(outbounds) = json_val.get("outbounds").and_then(|v| v.as_array()) {
        for ob in outbounds {
          let Some(proto) = ob.get("type").and_then(val_as_str) else {
            continue;
          };
          let lower = proto.to_ascii_lowercase();
          if !matches!(
            lower.as_str(),
            "vmess" | "vless" | "shadowsocks" | "trojan" | "hysteria2" | "tuic" | "socks" | "http" | "wireguard"
          ) {
            continue;
          }
          let Some(server) = ob.get("server").and_then(val_as_str) else {
            continue;
          };
          let Some(port) = ob.get("server_port").and_then(val_as_u16).filter(|p| *p > 0) else {
            continue;
          };
          let name = ob
            .get("tag")
            .and_then(val_as_str)
            .unwrap_or_else(|| format!("{server}:{port}"));
          let proto_label = if lower == "shadowsocks" { "ss" } else { lower.as_str() };
          push_unique_node(
            &mut nodes,
            &mut seen_ids,
            make_node(proto_label, name, server, port, ob.clone()),
          );
        }
        if !nodes.is_empty() {
          return Ok(nodes);
        }
      }
    }
  }

  if trimmed.contains("proxies:") {
    if let Ok(yaml_val) = serde_yaml::from_str::<Value>(trimmed) {
      if let Some(proxies) = yaml_val.get("proxies").and_then(|v| v.as_array()) {
        for p in proxies {
          if let Some(node) = convert_clash_proxy_to_node(p) {
            push_unique_node(&mut nodes, &mut seen_ids, node);
          }
        }
        if !nodes.is_empty() {
          return Ok(nodes);
        }
      }
    }
  }

  let candidate_text = if trimmed.contains("://") {
    trimmed.to_string()
  } else {
    decode_base64_flexible(trimmed).unwrap_or_else(|| trimmed.to_string())
  };

  for line in candidate_text.lines() {
    if let Some(node) = parse_uri_line(line) {
      push_unique_node(&mut nodes, &mut seen_ids, node);
    }
  }

  if nodes.is_empty() {
    return Err("未能从订阅内容中解析出支持的节点（支持 Clash YAML / Base64 URI / sing-box JSON / WireGuard .conf）".to_string());
  }
  Ok(nodes)
}

fn format_error_chain(err: &(dyn std::error::Error + 'static)) -> String {
  let mut parts = vec![err.to_string()];
  let mut cur = err.source();
  while let Some(src) = cur {
    let s = src.to_string();
    if !parts.last().is_some_and(|p| p == &s) {
      parts.push(s);
    }
    cur = src.source();
  }
  parts.join(": ")
}

async fn send_subscription_get(
  url: &str,
  no_proxy: bool,
) -> Result<reqwest::Response, reqwest::Error> {
  // TLS certificate verification is always on: a subscription response
  // carries proxy credentials/endpoints, so accepting invalid certs (or
  // curl -k) would let a MITM inject attacker-controlled nodes.
  let mut builder = reqwest::Client::builder()
    .timeout(Duration::from_secs(30))
    .http1_only()
    .no_gzip()
    .no_deflate()
    .user_agent("clash-verge/v2.0.0");
  if no_proxy {
    builder = builder.no_proxy();
  }
  let client = builder.build()?;
  client
    .get(url)
    .header(reqwest::header::ACCEPT, "*/*")
    .header(reqwest::header::ACCEPT_ENCODING, "identity")
    .header(reqwest::header::CONNECTION, "close")
    .send()
    .await
}

async fn fetch_via_reqwest(
  url: &str,
  no_proxy: bool,
) -> Result<Vec<SubscriptionNode>, String> {
  let mut resp = send_subscription_get(url, no_proxy)
    .await
    .map_err(|e| format!("拉取订阅失败: {}", format_error_chain(&e)))?;
  let status = resp.status();
  if !status.is_success() {
    return Err(format!("订阅服务器返回异常状态 HTTP {}", status.as_u16()));
  }
  let mut buf: Vec<u8> = Vec::new();
  let mut read_err: Option<String> = None;
  loop {
    match resp.chunk().await {
      Ok(Some(chunk)) => {
        buf.extend_from_slice(&chunk);
        if buf.len() > 10 * 1024 * 1024 {
          return Err("订阅内容过大（超过 10MB）".to_string());
        }
      }
      Ok(None) => break,
      Err(e) => {
        read_err = Some(format!("读取订阅响应内容失败: {}", format_error_chain(&e)));
        break;
      }
    }
  }
  if buf.is_empty() {
    if let Some(err) = read_err {
      return Err(err);
    }
    return Err("订阅服务器返回空内容".to_string());
  }
  let body = String::from_utf8_lossy(&buf);
  let clean_body = body.strip_prefix('\u{feff}').unwrap_or(&body);
  match parse_subscription_content(clean_body) {
    Ok(nodes) => Ok(nodes),
    Err(parse_err) => Err(read_err.unwrap_or(parse_err)),
  }
}

#[cfg(desktop)]
async fn fetch_via_system_curl(url: &str) -> Result<Vec<SubscriptionNode>, String> {
  let target = url.to_string();
  let out = tokio::task::spawn_blocking(move || {
    let mut cmd = std::process::Command::new("curl");
    cmd
      .args([
        // No -k: curl must verify the TLS certificate (see
        // send_subscription_get for why).
        "-sSL",
        "--compressed",
        "--max-time",
        "25",
        "-A",
        "clash-verge/v2.0.0",
        "--",
        &target,
      ])
      .stdin(std::process::Stdio::null())
      .stdout(std::process::Stdio::piped())
      .stderr(std::process::Stdio::piped());
    #[cfg(windows)]
    {
      use std::os::windows::process::CommandExt;
      const CREATE_NO_WINDOW: u32 = 0x0800_0000;
      cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd.output()
  })
  .await
  .map_err(|e| format!("curl 调用失败: {e}"))?
  .map_err(|e| format!("执行 curl 失败: {e}"))?;

  if !out.status.success() && out.stdout.is_empty() {
    let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
    return Err(if err.is_empty() {
      format!("curl 请求失败 ({})", out.status)
    } else {
      format!("curl 请求失败: {err}")
    });
  }
  let body = String::from_utf8_lossy(&out.stdout);
  let clean_body = body.strip_prefix('\u{feff}').unwrap_or(&body);
  parse_subscription_content(clean_body)
}

pub async fn fetch_subscription_nodes(source: &str) -> Result<Vec<SubscriptionNode>, String> {
  let trimmed = source.trim();
  if trimmed.is_empty() {
    return Err("请输入订阅链接或节点分享内容".to_string());
  }
  if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
    // Fallbacks only vary proxy usage, never TLS verification: fail closed
    // on invalid certificates instead of accepting injected nodes.
    let first_err = match fetch_via_reqwest(trimmed, false).await {
      Ok(nodes) => return Ok(nodes),
      Err(err) => err,
    };
    if let Ok(nodes) = fetch_via_reqwest(trimmed, true).await {
      return Ok(nodes);
    }
    #[cfg(desktop)]
    {
      if let Ok(nodes) = fetch_via_system_curl(trimmed).await {
        return Ok(nodes);
      }
    }
    return Err(first_err);
  }
  parse_subscription_content(trimmed)
}

#[cfg(any(desktop, test))]
fn is_virtual_tun_iface(name: &str) -> bool {
  let low = name.trim().to_ascii_lowercase();
  if low.is_empty() {
    return true;
  }
  const PREFIXES: &[&str] = &[
    "utun",
    "tun",
    "tap",
    "ppp",
    "ipsec",
    "feth",
    "bridge",
    "gif",
    "stf",
    "wg",
    "tailscale",
    "zt",
    "lo",
  ];
  if PREFIXES.iter().any(|p| low.starts_with(p)) {
    return true;
  }
  const KEYWORDS: &[&str] = &[
    "wintun",
    "clash",
    "mihomo",
    "sing-box",
    "shadowrocket",
    "wireguard",
    "tailscale",
    "zerotier",
    "vpn",
    "nekoray",
    "v2ray",
    "tap-windows",
    "virtual",
    "loopback",
  ];
  KEYWORDS.iter().any(|k| low.contains(k))
}

#[cfg(any(all(desktop, target_os = "macos"), test))]
pub fn parse_macos_bypass_interface(netstat_output: &str) -> Option<String> {
  let mut default_routes: Vec<(&str, &str)> = Vec::new();
  for line in netstat_output.lines() {
    let cols: Vec<&str> = line.split_whitespace().collect();
    if cols.len() >= 4 && cols[0] == "default" {
      default_routes.push((cols[1], cols[3]));
    }
  }
  let (_, primary_if) = *default_routes.first()?;
  if !is_virtual_tun_iface(primary_if) {
    return None;
  }
  for (gw, iface) in default_routes.into_iter().skip(1) {
    if is_virtual_tun_iface(iface) {
      continue;
    }
    if let Ok(ip) = gw.parse::<std::net::Ipv4Addr>() {
      if !ip.is_unspecified() {
        return Some(iface.to_string());
      }
    }
  }
  None
}

#[cfg(any(all(desktop, target_os = "windows"), test))]
pub fn parse_windows_bypass_interface(json_output: &str) -> Option<String> {
  let trimmed = json_output.trim();
  if trimmed.is_empty() {
    return None;
  }
  let val: Value = serde_json::from_str(trimmed).ok()?;
  let items: Vec<&Value> = match &val {
    Value::Array(arr) => arr.iter().collect(),
    Value::Object(_) => vec![&val],
    _ => return None,
  };
  let is_virtual_item = |item: &Value| -> bool {
    let name = item.get("Name").and_then(|v| v.as_str()).unwrap_or("");
    let desc = item.get("Desc").and_then(|v| v.as_str()).unwrap_or("");
    let is_virt = item.get("Virtual").and_then(|v| v.as_bool()).unwrap_or(false);
    is_virt || is_virtual_tun_iface(name) || is_virtual_tun_iface(desc)
  };
  let first = *items.first()?;
  if !is_virtual_item(first) {
    return None;
  }
  for item in items.into_iter().skip(1) {
    if is_virtual_item(item) {
      continue;
    }
    let name = item.get("Name").and_then(|v| v.as_str()).map(str::trim).unwrap_or("");
    let gw = item.get("Gw").and_then(|v| v.as_str()).map(str::trim).unwrap_or("");
    if name.is_empty() {
      continue;
    }
    if let Ok(ip) = gw.parse::<std::net::Ipv4Addr>() {
      if !ip.is_unspecified() {
        return Some(name.to_string());
      }
    }
  }
  None
}

/// Encrypted bootstrap resolver, used as the DNS `final` server for
/// resolving proxy endpoint hostnames (which cannot go through the tunnel
/// they bootstrap). This replaces the previous plaintext DNS to hardcoded
/// 223.5.5.5 / 119.29.29.29 (Alibaba/Tencent) via the physical interface,
/// which leaked every query. Account destination DNS is routed per
/// inbound through each account's own outbound (see the config builders),
/// so it never touches the local ISP resolver either.
#[cfg(any(desktop, test, target_os = "android"))]
const BOOTSTRAP_DOH_URL: &str = "https://1.1.1.1/dns-query";

/// Extract and remove app-internal WireGuard metadata (`_wg_dns`,
/// `_wg_allowed_ips`) from a node outbound before it reaches sing-box,
/// which rejects unknown outbound fields.
#[cfg(any(desktop, test, target_os = "android"))]
fn take_wg_metadata(ob: &mut serde_json::Map<String, Value>) -> (Vec<String>, Vec<String>) {
  fn take_string_list(ob: &mut serde_json::Map<String, Value>, key: &str) -> Vec<String> {
    match ob.remove(key) {
      Some(Value::Array(items)) => items
        .iter()
        .filter_map(|v| v.as_str().map(str::to_string))
        .collect(),
      _ => Vec::new(),
    }
  }
  (
    take_string_list(ob, "_wg_dns"),
    take_string_list(ob, "_wg_allowed_ips"),
  )
}

/// True when AllowedIPs does not restrict destinations (absent, or a /0
/// default route). Split-tunnel scopes get ip_cidr route rules + block.
#[cfg(any(desktop, test, target_os = "android"))]
fn wg_full_tunnel(allowed_ips: &[String]) -> bool {
  allowed_ips.is_empty()
    || allowed_ips
      .iter()
      .any(|cidr| cidr == "0.0.0.0/0" || cidr == "::/0")
}

/// DNS server for one account outbound: the WireGuard .conf resolver when
/// present (queried through the tunnel), otherwise encrypted DoH through
/// the account's proxy/tunnel.
#[cfg(any(desktop, test, target_os = "android"))]
fn account_dns_server(tag: &str, wg_dns: &[String], detour: &str) -> Value {
  let address = wg_dns
    .first()
    .cloned()
    .unwrap_or_else(|| BOOTSTRAP_DOH_URL.to_string());
  json!({ "tag": tag, "address": address, "detour": detour })
}

#[derive(Debug, Clone)]
#[cfg_attr(not(desktop), allow(dead_code))]
pub struct RelayOutboundSpec {
  pub outbound: Value,
  pub bypass_tun: bool,
  pub label: String,
}

#[derive(Debug, Clone)]
#[cfg_attr(not(desktop), allow(dead_code))]
pub struct ChainedAccountSpec {
  pub account_uuid: String,
  pub landing_url: String,
}

pub fn build_manual_proxy_outbound(
  raw_url: &str,
  tag: &str,
  detour: Option<&str>,
  bind_interface: Option<&str>,
) -> Result<Value, String> {
  let parsed = crate::platform::parse_account_proxy(raw_url)?
    .ok_or_else(|| "代理地址不能为空".to_string())?;
  let server = parsed
    .host_str()
    .map(str::trim)
    .filter(|s| !s.is_empty())
    .ok_or_else(|| "代理地址缺少主机名".to_string())?
    .trim_matches(['[', ']'])
    .to_string();
  let port = parsed
    .port_or_known_default()
    .ok_or_else(|| "代理地址缺少端口".to_string())?;

  let mut out = serde_json::Map::new();
  out.insert("tag".to_string(), json!(tag));
  out.insert("server".to_string(), json!(server));
  out.insert("server_port".to_string(), json!(port));

  match parsed.scheme().to_ascii_lowercase().as_str() {
    "http" => {
      out.insert("type".to_string(), json!("http"));
    }
    "https" => {
      out.insert("type".to_string(), json!("http"));
      out.insert("tls".to_string(), json!({ "enabled": true }));
    }
    "socks" | "socks5" | "socks5h" => {
      out.insert("type".to_string(), json!("socks"));
      out.insert("version".to_string(), json!("5"));
    }
    other => return Err(format!("不支持的链式代理协议: {other}")),
  }

  let user = percent_decode(parsed.username());
  if !user.is_empty() {
    out.insert("username".to_string(), json!(user));
  }
  if let Some(pass_raw) = parsed.password() {
    let pass = percent_decode(pass_raw);
    if !pass.is_empty() {
      out.insert("password".to_string(), json!(pass));
    }
  }

  if let Some(d) = detour.map(str::trim).filter(|s| !s.is_empty()) {
    out.insert("detour".to_string(), json!(d));
  } else if let Some(iface) = bind_interface.map(str::trim).filter(|s| !s.is_empty()) {
    out.insert("bind_interface".to_string(), json!(iface));
  }

  Ok(Value::Object(out))
}

pub fn resolve_relay_outbound(
  relay: &crate::storage::RelayProxyConfig,
  pools: &[ProxyPool],
) -> Option<RelayOutboundSpec> {
  if !relay.enabled {
    return None;
  }
  if let Some(pid) = relay.pool_id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
    let pool = pools.iter().find(|p| p.id == pid)?;
    let bypass = relay.bypass_tun && pool.bypass_tun;
    let pref = relay.node_id.as_deref().map(str::trim).filter(|s| !s.is_empty());

    if let Some(pref_id) = pref {
      if let Some(node) = pool.subscription_nodes.iter().find(|n| n.enabled && n.id == pref_id) {
        return Some(RelayOutboundSpec {
          outbound: node.outbound.clone(),
          bypass_tun: bypass,
          label: format!("{} / {}", pool.name, node.name),
        });
      }
      if let Some(manual_raw) = pref_id.strip_prefix("manual:") {
        if let Ok(ob) = build_manual_proxy_outbound(manual_raw, "out_relay", None, None) {
          return Some(RelayOutboundSpec {
            outbound: ob,
            bypass_tun: bypass,
            label: format!("{} / {}", pool.name, manual_raw),
          });
        }
      }
    }

    if let Some(node) = pool.subscription_nodes.iter().find(|n| n.enabled) {
      return Some(RelayOutboundSpec {
        outbound: node.outbound.clone(),
        bypass_tun: bypass,
        label: format!("{} / {}", pool.name, node.name),
      });
    }
    if let Some(first_proxy) = pool.proxies.first() {
      if let Ok(ob) = build_manual_proxy_outbound(first_proxy, "out_relay", None, None) {
        return Some(RelayOutboundSpec {
          outbound: ob,
          bypass_tun: bypass,
          label: format!("{} / {}", pool.name, first_proxy),
        });
      }
    }
    return None;
  }

  let manual = relay
    .manual_url
    .as_deref()
    .map(str::trim)
    .filter(|s| !s.is_empty())?;
  let ob = build_manual_proxy_outbound(manual, "out_relay", None, None).ok()?;
  Some(RelayOutboundSpec {
    outbound: ob,
    bypass_tun: relay.bypass_tun,
    label: manual.to_string(),
  })
}

#[cfg(any(desktop, test, target_os = "android"))]
#[allow(dead_code)]
pub fn build_singbox_config(
  entries: &[(u16, &SubscriptionNode, bool)],
  bypass_iface: Option<&str>,
) -> Value {
  build_singbox_config_full(entries, None, None, &[], bypass_iface)
}

#[cfg(any(desktop, test, target_os = "android"))]
pub fn build_singbox_config_full(
  entries: &[(u16, &SubscriptionNode, bool)],
  relay: Option<&RelayOutboundSpec>,
  relay_port: Option<u16>,
  chained: &[(u16, &ChainedAccountSpec)],
  bypass_iface: Option<&str>,
) -> Value {
  let mut inbounds = Vec::with_capacity(entries.len() + chained.len() + 1);
  let mut outbounds = Vec::with_capacity(entries.len() + chained.len() + 4);
  let mut rules = Vec::with_capacity(entries.len() + chained.len() + 1);
  // DNS: every account inbound resolves through its own outbound (the
  // WireGuard .conf resolver when present, otherwise DoH via the tunnel),
  // so destination domains never leak to the local ISP resolver. The
  // `final` bootstrap server only resolves proxy endpoint hostnames,
  // over encrypted DoH, via the physical interface when bypassing a
  // system TUN.
  let use_bypass = bypass_iface.is_some()
    && (entries.iter().any(|(_, _, bypass_tun)| *bypass_tun)
      || relay.is_some_and(|spec| spec.bypass_tun));
  let mut dns_servers = vec![json!({
    "tag": "dns_bootstrap",
    "address": BOOTSTRAP_DOH_URL,
    "detour": if use_bypass { "direct_bypass" } else { "direct" },
  })];
  let mut dns_rules = Vec::with_capacity(entries.len() + chained.len() + 1);
  let mut need_block = false;

  for (idx, (port, node, bypass_tun)) in entries.iter().enumerate() {
    let in_tag = format!("in_{idx}");
    let out_tag = format!("out_{idx}");
    let dns_tag = format!("dns_{idx}");
    inbounds.push(json!({
      "type": "mixed",
      "tag": in_tag,
      "listen": "127.0.0.1",
      "listen_port": port,
    }));
    let mut ob = match node.outbound.clone() {
      Value::Object(map) => map,
      _ => serde_json::Map::new(),
    };
    let (wg_dns, wg_allowed_ips) = take_wg_metadata(&mut ob);
    ob.insert("tag".to_string(), json!(out_tag));
    if *bypass_tun {
      if let Some(iface) = bypass_iface {
        ob.insert("bind_interface".to_string(), json!(iface));
      }
    }
    outbounds.push(Value::Object(ob));
    dns_servers.push(account_dns_server(&dns_tag, &wg_dns, &out_tag));
    dns_rules.push(json!({
      "inbound": [in_tag],
      "server": dns_tag,
    }));
    if wg_full_tunnel(&wg_allowed_ips) {
      rules.push(json!({
        "inbound": [in_tag],
        "outbound": out_tag,
      }));
    } else {
      // Split-tunnel WireGuard: honor AllowedIPs fail-closed. Destinations
      // inside the scope go through the tunnel; anything else is blocked
      // rather than leaking out the direct connection with the real IP.
      need_block = true;
      rules.push(json!({
        "inbound": [in_tag],
        "ip_cidr": wg_allowed_ips,
        "outbound": out_tag,
      }));
      rules.push(json!({
        "inbound": [in_tag],
        "outbound": "block",
      }));
    }
  }

  if let Some(relay_spec) = relay {
    let mut ob = match relay_spec.outbound.clone() {
      Value::Object(map) => map,
      _ => serde_json::Map::new(),
    };
    let (relay_wg_dns, _relay_allowed_ips) = take_wg_metadata(&mut ob);
    ob.insert("tag".to_string(), json!("out_relay"));
    ob.remove("detour");
    if relay_spec.bypass_tun {
      if let Some(iface) = bypass_iface {
        ob.insert("bind_interface".to_string(), json!(iface));
      }
    }
    outbounds.push(Value::Object(ob));
    dns_servers.push(account_dns_server("dns_relay", &relay_wg_dns, "out_relay"));

    if let Some(rp) = relay_port {
      inbounds.push(json!({
        "type": "mixed",
        "tag": "in_relay",
        "listen": "127.0.0.1",
        "listen_port": rp,
      }));
      rules.push(json!({
        "inbound": ["in_relay"],
        "outbound": "out_relay",
      }));
      dns_rules.push(json!({
        "inbound": ["in_relay"],
        "server": "dns_relay",
      }));
    }

    for (idx, (port, spec)) in chained.iter().enumerate() {
      let in_tag = format!("in_chain_{idx}");
      let out_tag = format!("out_chain_{idx}");
      let dns_tag = format!("dns_chain_{idx}");
      if let Ok(ob_val) = build_manual_proxy_outbound(&spec.landing_url, &out_tag, Some("out_relay"), None) {
        inbounds.push(json!({
          "type": "mixed",
          "tag": in_tag,
          "listen": "127.0.0.1",
          "listen_port": port,
        }));
        outbounds.push(ob_val);
        dns_servers.push(account_dns_server(&dns_tag, &[], &out_tag));
        dns_rules.push(json!({
          "inbound": [in_tag],
          "server": dns_tag,
        }));
        rules.push(json!({
          "inbound": [in_tag],
          "outbound": out_tag,
        }));
      }
    }
  }

  outbounds.push(json!({
    "type": "direct",
    "tag": "direct",
  }));
  if use_bypass {
    if let Some(iface) = bypass_iface {
      outbounds.push(json!({
        "type": "direct",
        "tag": "direct_bypass",
        "bind_interface": iface,
      }));
    }
  }
  if need_block {
    outbounds.push(json!({
      "type": "block",
      "tag": "block",
    }));
  }

  json!({
    "log": { "level": "error" },
    "dns": {
      "servers": dns_servers,
      "rules": dns_rules,
      "final": "dns_bootstrap",
      "strategy": "ipv4_only",
    },
    "inbounds": inbounds,
    "outbounds": outbounds,
    "route": {
      "rules": rules,
      "final": "direct",
    }
  })
}

#[cfg(any(desktop, test, target_os = "android"))]
pub fn build_singbox_test_config(
  nodes: &[&SubscriptionNode],
  clash_api_port: u16,
  bypass_iface: Option<&str>,
) -> Value {
  let mut outbounds = Vec::with_capacity(nodes.len() + 2);
  // Same DNS policy as the runtime config: per-node resolver through the
  // node outbound, encrypted DoH bootstrap as final. No inbounds here, so
  // no per-inbound DNS rules.
  let mut dns_servers = vec![json!({
    "tag": "dns_bootstrap",
    "address": BOOTSTRAP_DOH_URL,
    "detour": if bypass_iface.is_some() { "direct_bypass" } else { "direct" },
  })];
  for (idx, node) in nodes.iter().enumerate() {
    let out_tag = format!("out_{idx}");
    let dns_tag = format!("dns_{idx}");
    let mut ob = match node.outbound.clone() {
      Value::Object(map) => map,
      _ => serde_json::Map::new(),
    };
    let (wg_dns, _wg_allowed_ips) = take_wg_metadata(&mut ob);
    ob.insert("tag".to_string(), json!(out_tag));
    if let Some(iface) = bypass_iface {
      ob.insert("bind_interface".to_string(), json!(iface));
    }
    outbounds.push(Value::Object(ob));
    dns_servers.push(account_dns_server(&dns_tag, &wg_dns, &out_tag));
  }
  outbounds.push(json!({
    "type": "direct",
    "tag": "direct",
  }));
  if let Some(iface) = bypass_iface {
    outbounds.push(json!({
      "type": "direct",
      "tag": "direct_bypass",
      "bind_interface": iface,
    }));
  }

  let route = match bypass_iface {
    Some(iface) => json!({
      "default_interface": iface,
      "final": "direct",
    }),
    None => json!({
      "final": "direct",
    }),
  };

  json!({
    "log": { "level": "error" },
    "dns": {
      "servers": dns_servers,
      "final": "dns_bootstrap",
      "strategy": "ipv4_only",
    },
    "inbounds": [],
    "outbounds": outbounds,
    "route": route,
    "experimental": {
      "clash_api": {
        "external_controller": format!("127.0.0.1:{clash_api_port}"),
      }
    }
  })
}

pub fn collect_active_pool_nodes<'a>(pool: &'a ProxyPool) -> Vec<&'a SubscriptionNode> {
  pool
    .subscription_nodes
    .iter()
    .filter(|n| n.enabled)
    .take(MAX_ACTIVE_NODES_PER_POOL)
    .collect()
}

#[derive(Debug, Clone)]
pub struct PoolLocalNode {
  pub node_id: String,
  pub name: String,
  pub url: Url,
}

// The in-app sing-box runtime. It runs on desktop and on Android with the
// exact same semantics: the sing-box core is spawned as a child process
// (`sing-box run -c <config>`) serving localhost `mixed` inbounds, one per
// pool node, which the app's own sessions use as their proxy. No TUN, no
// VpnService, no system traffic. On Android the binary comes from the
// account-session plugin (extracted from the APK assets); see
// `ensure_mobile_singbox_binary`.
#[cfg(any(desktop, target_os = "android"))]
mod desktop_runtime {
  use super::*;
  use std::collections::HashMap;
  use std::path::PathBuf;
  use std::process::{Child, Command, Stdio};
  use std::sync::{Mutex, OnceLock};
  use tauri::{AppHandle, Manager};

  struct ManagedChild {
    config_hash: String,
    child: Child,
  }

  static CHILD_STATE: OnceLock<Mutex<Option<ManagedChild>>> = OnceLock::new();
  static POOL_LOCAL_URLS: OnceLock<std::sync::RwLock<HashMap<String, Vec<PoolLocalNode>>>> =
    OnceLock::new();
  static CHAINED_ACCOUNT_URLS: OnceLock<std::sync::RwLock<HashMap<String, Url>>> =
    OnceLock::new();
  static RELAY_LOCAL_URL: OnceLock<std::sync::RwLock<Option<Url>>> = OnceLock::new();

  /// Cached path of the extracted sing-box core on Android (see
  /// `ensure_mobile_singbox_binary`). The plugin call is async, so the
  /// path is resolved once by the async entry points and cached for the
  /// sync `resolve_singbox_binary`.
  #[cfg(target_os = "android")]
  static MOBILE_SINGBOX_BIN: OnceLock<Mutex<Option<PathBuf>>> = OnceLock::new();

  #[cfg(target_os = "android")]
  fn mobile_singbox_binary_path() -> Option<PathBuf> {
    MOBILE_SINGBOX_BIN
      .get()?
      .lock()
      .ok()?
      .clone()
      .filter(|p| p.is_file())
  }

  #[cfg(target_os = "android")]
  pub async fn ensure_mobile_singbox_binary(app: &AppHandle) -> Result<PathBuf, String> {
    if let Some(path) = mobile_singbox_binary_path() {
      return Ok(path);
    }
    let path = crate::platform::mobile::ensure_sing_box_binary(app).await?;
    if !path.is_file() {
      return Err("内置 sing-box 核心安装后未找到可执行文件".to_string());
    }
    let slot = MOBILE_SINGBOX_BIN.get_or_init(|| Mutex::new(None));
    if let Ok(mut guard) = slot.lock() {
      *guard = Some(path.clone());
    }
    Ok(path)
  }

  pub fn resolve_singbox_binary() -> Result<PathBuf, String> {
    // Android: the core is extracted from the APK assets by the Kotlin
    // plugin and cached by `ensure_mobile_singbox_binary` (called by the
    // async entry points before resolving). There is no exe-neighborhood
    // or PATH lookup on mobile.
    #[cfg(target_os = "android")]
    {
      if let Some(path) = mobile_singbox_binary_path() {
        return Ok(path);
      }
      return Err("内置 sing-box 核心未安装，请重试同步代理池".to_string());
    }

    #[cfg(windows)]
    let exe_name = "sing-box.exe";
    #[cfg(not(windows))]
    let exe_name = "sing-box";

    if let Ok(cur_exe) = std::env::current_exe() {
      if let Some(dir) = cur_exe.parent() {
        let bundled = dir.join(exe_name);
        if bundled.is_file() {
          return Ok(bundled);
        }
      }
    }

    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let target_triple = if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
      "aarch64-apple-darwin"
    } else if cfg!(all(target_os = "macos", target_arch = "x86_64")) {
      "x86_64-apple-darwin"
    } else if cfg!(all(target_os = "windows", target_arch = "x86_64")) {
      "x86_64-pc-windows-msvc"
    } else {
      ""
    };
    if !target_triple.is_empty() {
      let dev_name = if cfg!(windows) {
        format!("sing-box-{target_triple}.exe")
      } else {
        format!("sing-box-{target_triple}")
      };
      let dev_path = manifest_dir.join("binaries").join(&dev_name);
      if dev_path.is_file() {
        return Ok(dev_path);
      }
    }

    if which_in_path(exe_name).is_some() {
      return Ok(PathBuf::from(exe_name));
    }

    Err("未找到内置 sing-box 核心可执行文件，请检查安装完整性或运行 scripts/fetch-sing-box.mjs".to_string())
  }

  fn which_in_path(bin: &str) -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
      let cand = dir.join(bin);
      if cand.is_file() {
        return Some(cand);
      }
    }
    None
  }

  fn allocate_free_ports(count: usize) -> Result<Vec<u16>, String> {
    let mut held = Vec::with_capacity(count);
    let mut ports = Vec::with_capacity(count);
    for _ in 0..count {
      let l = std::net::TcpListener::bind("127.0.0.1:0")
        .map_err(|e| format!("分配本地代理端口失败: {e}"))?;
      let port = l
        .local_addr()
        .map_err(|e| format!("读取本地代理端口失败: {e}"))?
        .port();
      ports.push(port);
      held.push(l);
    }
    drop(held);
    Ok(ports)
  }

  fn spawn_singbox_process(bin: &PathBuf, config_path: &PathBuf) -> Result<Child, String> {
    let mut cmd = Command::new(bin);
    cmd
      .arg("run")
      .arg("-c")
      .arg(config_path)
      .stdin(Stdio::null())
      .stdout(Stdio::null())
      .stderr(Stdio::piped());
    #[cfg(windows)]
    {
      use std::os::windows::process::CommandExt;
      const CREATE_NO_WINDOW: u32 = 0x0800_0000;
      cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
      .spawn()
      .map_err(|e| format!("启动 sing-box 内核失败: {e}"))
  }

  async fn wait_port_ready(port: u16, child: &mut Child) -> Result<(), String> {
    let addr = format!("127.0.0.1:{port}");
    for _ in 0..25 {
      if let Ok(Some(status)) = child.try_wait() {
        let mut stderr_msg = String::new();
        if let Some(mut err) = child.stderr.take() {
          use std::io::Read;
          let _ = err.read_to_string(&mut stderr_msg);
        }
        let detail = stderr_msg.trim();
        return Err(if detail.is_empty() {
          format!("sing-box 启动后异常退出 ({status})")
        } else {
          format!("sing-box 启动失败: {}", detail.chars().take(240).collect::<String>())
        });
      }
      if tokio::net::TcpStream::connect(&addr).await.is_ok() {
        return Ok(());
      }
      tokio::time::sleep(Duration::from_millis(100)).await;
    }
    Err("等待 sing-box 本地端口就绪超时".to_string())
  }

  pub fn shutdown_all() {
    if let Some(lock) = CHILD_STATE.get() {
      if let Ok(mut guard) = lock.lock() {
        if let Some(mut managed) = guard.take() {
          let _ = managed.child.kill();
          let _ = managed.child.wait();
        }
      }
    }
    if let Some(map) = POOL_LOCAL_URLS.get() {
      if let Ok(mut w) = map.write() {
        w.clear();
      }
    }
    if let Some(map) = CHAINED_ACCOUNT_URLS.get() {
      if let Ok(mut w) = map.write() {
        w.clear();
      }
    }
    if let Some(lock) = RELAY_LOCAL_URL.get() {
      if let Ok(mut w) = lock.write() {
        *w = None;
      }
    }
  }

  pub fn get_pool_local_nodes(pool_id: &str) -> Vec<PoolLocalNode> {
    POOL_LOCAL_URLS
      .get()
      .and_then(|m| m.read().ok())
      .and_then(|r| r.get(pool_id).cloned())
      .unwrap_or_default()
  }

  pub fn get_pool_local_proxies(pool_id: &str) -> Vec<Url> {
    get_pool_local_nodes(pool_id)
      .into_iter()
      .map(|n| n.url)
      .collect()
  }

  pub fn get_chained_account_proxy(account_uuid: &str) -> Option<Url> {
    CHAINED_ACCOUNT_URLS
      .get()
      .and_then(|m| m.read().ok())
      .and_then(|r| r.get(account_uuid).cloned())
  }

  #[allow(dead_code)]
  pub fn get_relay_local_proxy() -> Option<Url> {
    RELAY_LOCAL_URL
      .get()
      .and_then(|m| m.read().ok())
      .and_then(|r| r.clone())
  }

  fn runtime_dir(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app
      .path()
      .app_data_dir()
      .map_err(|e| format!("获取应用数据目录失败: {e}"))?;
    std::fs::create_dir_all(&dir).map_err(|e| format!("创建数据目录失败: {e}"))?;
    Ok(dir)
  }

  fn detect_physical_bypass_interface() -> Option<String> {
    #[cfg(target_os = "macos")]
    {
      let out = Command::new("netstat")
        .args(["-rn", "-f", "inet"])
        .stdin(Stdio::null())
        .output()
        .ok()?;
      if !out.status.success() {
        return None;
      }
      let stdout = String::from_utf8_lossy(&out.stdout);
      return parse_macos_bypass_interface(&stdout);
    }
    #[cfg(target_os = "windows")]
    {
      use std::os::windows::process::CommandExt;
      const CREATE_NO_WINDOW: u32 = 0x0800_0000;
      let script = r#"
        $routes = Get-NetRoute -AddressFamily IPv4 -DestinationPrefix '0.0.0.0/0' -ErrorAction SilentlyContinue | Sort-Object RouteMetric, InterfaceMetric
        $adapters = @{}
        Get-NetAdapter -ErrorAction SilentlyContinue | ForEach-Object { $adapters[$_.ifIndex] = $_ }
        $items = @()
        foreach ($r in $routes) {
          $a = $adapters[$r.InterfaceIndex]
          if ($null -ne $a) {
            $items += [PSCustomObject]@{
              Name = [string]$a.Name
              Desc = [string]$a.InterfaceDescription
              Virtual = [bool]$a.Virtual
              Gw = [string]$r.NextHop
            }
          }
        }
        $items | ConvertTo-Json -Compress
      "#;
      let out = Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .output()
        .ok()?;
      if !out.status.success() {
        return None;
      }
      let stdout = String::from_utf8_lossy(&out.stdout);
      return parse_windows_bypass_interface(&stdout);
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
      None
    }
  }

  #[allow(dead_code)]
  pub async fn sync_pools(app: &AppHandle, pools: &[ProxyPool]) -> Result<(), String> {
    sync_runtime(
      app,
      pools,
      &crate::storage::RelayProxyConfig::default(),
      &[],
    )
    .await
  }

  pub async fn sync_runtime(
    app: &AppHandle,
    pools: &[ProxyPool],
    relay: &crate::storage::RelayProxyConfig,
    accounts: &[crate::storage::AccountRecord],
  ) -> Result<(), String> {
    let mut flat_items: Vec<(String, &SubscriptionNode, bool)> = Vec::new();
    for pool in pools {
      for node in collect_active_pool_nodes(pool) {
        flat_items.push((pool.id.clone(), node, pool.bypass_tun));
      }
    }

    let relay_spec = resolve_relay_outbound(relay, pools);
    let chained_specs: Vec<ChainedAccountSpec> = if relay_spec.is_some() {
      accounts
        .iter()
        .filter(|a| a.proxy_pool_id.is_none() && a.proxy_via_relay)
        .filter_map(|a| {
          let raw = a.proxy_url.as_deref()?.trim();
          if raw.is_empty() {
            return None;
          }
          let resolved = crate::platform::resolve_proxy_url_template(
            raw,
            a.provider_id.as_str(),
            &a.uuid,
            Some(&a.alias),
          );
          if build_manual_proxy_outbound(&resolved, "check", Some("out_relay"), None).is_err() {
            return None;
          }
          Some(ChainedAccountSpec {
            account_uuid: a.uuid.clone(),
            landing_url: resolved,
          })
        })
        .collect()
    } else {
      Vec::new()
    };

    if flat_items.is_empty() && relay_spec.is_none() {
      shutdown_all();
      return Ok(());
    }

    let any_bypass = flat_items.iter().any(|(_, _, bypass)| *bypass)
      || relay_spec.as_ref().is_some_and(|r| r.bypass_tun);
    let bypass_iface = if any_bypass {
      detect_physical_bypass_interface()
    } else {
      None
    };

    let mut hasher = Sha256::new();
    hasher.update(bypass_iface.as_deref().unwrap_or("").as_bytes());
    hasher.update(b"\n");
    for (pid, node, bypass) in &flat_items {
      hasher.update(pid.as_bytes());
      hasher.update(b"|");
      hasher.update(node.id.as_bytes());
      hasher.update(b"|");
      hasher.update(if *bypass { b"1" } else { b"0" });
      hasher.update(b"|");
      hasher.update(node.outbound.to_string().as_bytes());
      hasher.update(b"\n");
    }
    if let Some(ref rs) = relay_spec {
      hasher.update(b"RELAY|");
      hasher.update(if rs.bypass_tun { b"1" } else { b"0" });
      hasher.update(b"|");
      hasher.update(rs.outbound.to_string().as_bytes());
      hasher.update(b"\n");
      for cs in &chained_specs {
        hasher.update(b"CHAIN|");
        hasher.update(cs.account_uuid.as_bytes());
        hasher.update(b"|");
        hasher.update(cs.landing_url.as_bytes());
        hasher.update(b"\n");
      }
    }
    let next_hash = format!("{:x}", hasher.finalize());

    {
      let lock = CHILD_STATE.get_or_init(|| Mutex::new(None));
      if let Ok(mut guard) = lock.lock() {
        if let Some(ref mut existing) = *guard {
          if existing.config_hash == next_hash && matches!(existing.child.try_wait(), Ok(None)) {
            return Ok(());
          }
          let _ = existing.child.kill();
          let _ = existing.child.wait();
          *guard = None;
        }
      }
    }

    let total_ports = flat_items.len()
      + if relay_spec.is_some() { 1 } else { 0 }
      + chained_specs.len();
    #[cfg(target_os = "android")]
    ensure_mobile_singbox_binary(app).await?;
    let bin = resolve_singbox_binary()?;
    let ports = allocate_free_ports(total_ports)?;

    let pool_ports = &ports[..flat_items.len()];
    let mut cursor = flat_items.len();
    let relay_port = if relay_spec.is_some() {
      let p = ports[cursor];
      cursor += 1;
      Some(p)
    } else {
      None
    };
    let chain_ports = &ports[cursor..];

    let cfg_entries: Vec<(u16, &SubscriptionNode, bool)> = pool_ports
      .iter()
      .zip(flat_items.iter())
      .map(|(p, (_, n, bypass))| (*p, *n, *bypass))
      .collect();
    let chained_entries: Vec<(u16, &ChainedAccountSpec)> = chain_ports
      .iter()
      .zip(chained_specs.iter())
      .map(|(p, s)| (*p, s))
      .collect();
    let cfg_json = build_singbox_config_full(
      &cfg_entries,
      relay_spec.as_ref(),
      relay_port,
      &chained_entries,
      bypass_iface.as_deref(),
    );
    let cfg_path = runtime_dir(app)?.join("sing-box-runtime.json");
    let cfg_bytes =
      serde_json::to_vec_pretty(&cfg_json).map_err(|e| format!("序列化 sing-box 配置失败: {e}"))?;
    std::fs::write(&cfg_path, cfg_bytes)
      .map_err(|e| format!("写入 sing-box 配置失败: {e}"))?;

    let mut child = spawn_singbox_process(&bin, &cfg_path)?;
    if let Err(err) = wait_port_ready(ports[0], &mut child).await {
      let _ = child.kill();
      let _ = child.wait();
      return Err(err);
    }

    let mut next_map: HashMap<String, Vec<PoolLocalNode>> = HashMap::new();
    for ((pid, node, _), port) in flat_items.iter().zip(pool_ports.iter()) {
      if let Ok(u) = Url::parse(&format!("http://127.0.0.1:{port}")) {
        next_map.entry(pid.clone()).or_default().push(PoolLocalNode {
          node_id: node.id.clone(),
          name: node.name.clone(),
          url: u,
        });
      }
    }

    let next_relay_url = relay_port.and_then(|p| Url::parse(&format!("http://127.0.0.1:{p}")).ok());
    let mut next_chained_map: HashMap<String, Url> = HashMap::new();
    for (spec, port) in chained_specs.iter().zip(chain_ports.iter()) {
      if let Ok(u) = Url::parse(&format!("http://127.0.0.1:{port}")) {
        next_chained_map.insert(spec.account_uuid.clone(), u);
      }
    }

    let url_lock = POOL_LOCAL_URLS.get_or_init(|| std::sync::RwLock::new(HashMap::new()));
    if let Ok(mut w) = url_lock.write() {
      *w = next_map;
    }
    let relay_lock = RELAY_LOCAL_URL.get_or_init(|| std::sync::RwLock::new(None));
    if let Ok(mut w) = relay_lock.write() {
      *w = next_relay_url;
    }
    let chain_lock = CHAINED_ACCOUNT_URLS.get_or_init(|| std::sync::RwLock::new(HashMap::new()));
    if let Ok(mut w) = chain_lock.write() {
      *w = next_chained_map;
    }

    let child_lock = CHILD_STATE.get_or_init(|| Mutex::new(None));
    if let Ok(mut guard) = child_lock.lock() {
      *guard = Some(ManagedChild {
        config_hash: next_hash,
        child,
      });
    }

    Ok(())
  }

  pub async fn probe_chained_proxy_temp(
    app: &AppHandle,
    relay_spec: &RelayOutboundSpec,
    landing_url: &str,
    entry_url: &str,
  ) -> Result<crate::platform::ProxyTestResult, String> {
    let _ = build_manual_proxy_outbound(landing_url, "out_chain_0", Some("out_relay"), None)?;
    #[cfg(target_os = "android")]
    ensure_mobile_singbox_binary(app).await?;
    let bin = resolve_singbox_binary()?;
    let port = *allocate_free_ports(1)?
      .first()
      .ok_or_else(|| "分配本地链式测速端口失败".to_string())?;
    let bypass_iface = if relay_spec.bypass_tun {
      detect_physical_bypass_interface()
    } else {
      None
    };
    let chain_spec = ChainedAccountSpec {
      account_uuid: "probe".to_string(),
      landing_url: landing_url.to_string(),
    };
    let chained = [(port, &chain_spec)];
    let cfg_json = build_singbox_config_full(
      &[],
      Some(relay_spec),
      None,
      &chained,
      bypass_iface.as_deref(),
    );
    let cfg_path = runtime_dir(app)?.join("sing-box-chain-test.json");
    let cfg_bytes =
      serde_json::to_vec_pretty(&cfg_json).map_err(|e| format!("序列化链式测速配置失败: {e}"))?;
    std::fs::write(&cfg_path, cfg_bytes)
      .map_err(|e| format!("写入链式测速配置失败: {e}"))?;

    let mut child = match spawn_singbox_process(&bin, &cfg_path) {
      Ok(c) => c,
      Err(err) => {
        let _ = std::fs::remove_file(&cfg_path);
        return Err(err);
      }
    };
    if let Err(err) = wait_port_ready(port, &mut child).await {
      let _ = child.kill();
      let _ = child.wait();
      let _ = std::fs::remove_file(&cfg_path);
      return Err(err);
    }

    let local_proxy = format!("http://127.0.0.1:{port}");
    let (res, exit_info) = tokio::join!(
      crate::platform::test_account_proxy(entry_url, &local_proxy),
      crate::platform::probe_proxy_exit_ip(&local_proxy)
    );

    let _ = child.kill();
    let _ = child.wait();
    let _ = std::fs::remove_file(&cfg_path);

    let mut result = res?;
    let route_tag = format!("中转({}) → 落地代理", relay_spec.label);
    result.route_label = Some(route_tag.clone());
    if let Some((ip, loc)) = exit_info {
      let loc_part = loc
        .as_ref()
        .map(|l| format!(" ({l})"))
        .unwrap_or_default();
      result.exit_ip = Some(ip.clone());
      result.exit_location = loc;
      result.message = format!("{route_tag} · {} · 出口 {ip}{loc_part}", result.message);
    } else {
      result.message = format!("{route_tag} · {}", result.message);
    }
    Ok(result)
  }

  pub async fn test_subscription_nodes_temp(
    app: &AppHandle,
    nodes: &[SubscriptionNode],
    bypass_tun: bool,
  ) -> Result<Vec<(String, String, Result<(u64, String), String>)>, String> {
    let active: Vec<&SubscriptionNode> = nodes
      .iter()
      .filter(|n| n.enabled)
      .collect();
    if active.is_empty() {
      return Ok(Vec::new());
    }

    #[cfg(target_os = "android")]
    ensure_mobile_singbox_binary(app).await?;
    let bin = resolve_singbox_binary()?;
    let clash_api_port = *allocate_free_ports(1)?
      .first()
      .ok_or_else(|| "分配本地测速端口失败".to_string())?;
    let bypass_iface = if bypass_tun {
      detect_physical_bypass_interface()
    } else {
      None
    };
    let cfg_json = build_singbox_test_config(&active, clash_api_port, bypass_iface.as_deref());
    let cfg_path = runtime_dir(app)?.join("sing-box-test.json");
    let cfg_bytes =
      serde_json::to_vec_pretty(&cfg_json).map_err(|e| format!("序列化测速配置失败: {e}"))?;
    std::fs::write(&cfg_path, cfg_bytes)
      .map_err(|e| format!("写入测速配置失败: {e}"))?;

    let mut child = spawn_singbox_process(&bin, &cfg_path)?;
    if let Err(err) = wait_port_ready(clash_api_port, &mut child).await {
      let _ = child.kill();
      let _ = child.wait();
      let _ = std::fs::remove_file(&cfg_path);
      return Err(err);
    }

    let client = crate::platform::new_reqwest_client_builder()
      .no_proxy()
      .connect_timeout(Duration::from_secs(2))
      .timeout(Duration::from_secs(6))
      .build()
      .map_err(|e| format!("初始化测速客户端失败: {e}"))?;

    let sem = std::sync::Arc::new(tokio::sync::Semaphore::new(12));
    let mut tasks = Vec::with_capacity(active.len());
    let bypass_tag = if bypass_iface.is_some() {
      "（已绕过 TUN）"
    } else {
      ""
    };
    for (idx, node) in active.iter().enumerate() {
      let node_id = node.id.clone();
      let label = format!("[{}] {}", node.protocol.to_ascii_uppercase(), node.name);
      let api_url = format!(
        "http://127.0.0.1:{clash_api_port}/proxies/out_{idx}/delay?url=http%3A%2F%2Fwww.gstatic.com%2Fgenerate_204&timeout=5000"
      );
      let cli = client.clone();
      let permit_sem = std::sync::Arc::clone(&sem);
      let suffix = bypass_tag.to_string();
      tasks.push(tokio::spawn(async move {
        let _permit = permit_sem.acquire_owned().await;
        let res = match cli.get(&api_url).send().await {
          Ok(resp) => {
            let status = resp.status();
            let body: Value = resp.json().await.unwrap_or(Value::Null);
            if status.is_success() {
              if let Some(delay) = body.get("delay").and_then(|v| v.as_u64()).filter(|d| *d > 0) {
                Ok((delay, format!("节点连通 · 延迟 {delay}ms{suffix}")))
              } else {
                Err("测速未返回有效延迟".to_string())
              }
            } else {
              let msg = body
                .get("message")
                .and_then(|v| v.as_str())
                .unwrap_or("");
              if status.as_u16() == 504 || msg.eq_ignore_ascii_case("Timeout") {
                Err("节点连接超时".to_string())
              } else if !msg.is_empty() {
                Err(format!("节点不可用: {msg}"))
              } else {
                Err(format!("节点不可用 (HTTP {})", status.as_u16()))
              }
            }
          }
          Err(err) => Err(format!("测速请求失败: {err}")),
        };
        (node_id, label, res)
      }));
    }

    let mut results = Vec::with_capacity(tasks.len());
    for t in tasks {
      if let Ok(item) = t.await {
        results.push(item);
      }
    }

    let _ = child.kill();
    let _ = child.wait();
    let _ = std::fs::remove_file(&cfg_path);
    Ok(results)
  }
}

#[cfg(any(desktop, target_os = "android"))]
#[allow(unused_imports)]
pub use desktop_runtime::{
  get_chained_account_proxy, get_pool_local_nodes, get_pool_local_proxies, get_relay_local_proxy,
  probe_chained_proxy_temp, shutdown_all, sync_pools, sync_runtime, test_subscription_nodes_temp,
};

#[cfg(not(any(desktop, target_os = "android")))]
pub fn get_pool_local_nodes(_pool_id: &str) -> Vec<PoolLocalNode> {
  Vec::new()
}

#[cfg(not(any(desktop, target_os = "android")))]
pub fn get_pool_local_proxies(_pool_id: &str) -> Vec<Url> {
  Vec::new()
}

#[cfg(not(any(desktop, target_os = "android")))]
pub fn get_chained_account_proxy(_account_uuid: &str) -> Option<Url> {
  None
}

#[cfg(not(any(desktop, target_os = "android")))]
#[allow(dead_code)]
pub fn get_relay_local_proxy() -> Option<Url> {
  None
}

#[cfg(not(any(desktop, target_os = "android")))]
pub async fn probe_chained_proxy_temp(
  _app: &tauri::AppHandle,
  _relay_spec: &RelayOutboundSpec,
  _landing_url: &str,
  _entry_url: &str,
) -> Result<crate::platform::ProxyTestResult, String> {
  Err("当前平台不支持内置 sing-box 二级链式代理测试".to_string())
}

#[cfg(not(any(desktop, target_os = "android")))]
pub fn shutdown_all() {}

#[cfg(all(test, desktop))]
mod tests {
  use super::*;

  #[test]
  fn parse_wireguard_conf_builds_singbox_outbound() {
    let conf = "[Interface]\nPrivateKey = aGVsbG8td29ybGQtdGVzdC1wcml2YXRlLWtleS0xMjM0NTY=\nAddress = 10.8.0.2/32\nMTU = 1280\n\n[Peer]\nPublicKey = dGVzdC1wdWJsaWMta2V5LWZvci13aXJlZ3VhcmQtMTIzNDU=\nPresharedKey = cHNrLXRlc3QtMTIzNDU2Nzg5MDEyMzQ1Njc4OTA=\nEndpoint = wg.example.com:51820\nAllowedIPs = 0.0.0.0/0\n";
    let nodes = parse_subscription_content(conf).expect("wireguard conf should parse");
    assert_eq!(nodes.len(), 1);
    let node = &nodes[0];
    assert_eq!(node.protocol, "wireguard");
    assert_eq!(node.server, "wg.example.com");
    assert_eq!(node.port, 51820);
    assert_eq!(node.outbound["type"], json!("wireguard"));
    assert_eq!(node.outbound["local_address"], json!(["10.8.0.2/32"]));
    assert_eq!(node.outbound["mtu"], json!(1280));
    assert!(node.outbound.get("pre_shared_key").is_some());

    // Flattened paste (newlines stripped by a single-line input) must parse too.
    let flat = conf.replace('\n', " ");
    let flat_nodes = parse_subscription_content(&flat).expect("flattened conf should parse");
    assert_eq!(flat_nodes.len(), 1);
    assert_eq!(flat_nodes[0].server, "wg.example.com");
  }

  /// Run `sing-box check` on a generated config when the binary resolves.
  /// Prints whether the check ran so a silently skipped check is visible.
  fn assert_singbox_check(cfg: &Value, label: &str) {
    if let Ok(bin) = desktop_runtime::resolve_singbox_binary() {
      eprintln!("sing-box check ({label}): running with {}", bin.display());
      let tmp = std::env::temp_dir().join(format!("singbox-test-{}.json", uuid::Uuid::new_v4()));
      std::fs::write(&tmp, serde_json::to_vec_pretty(cfg).unwrap()).unwrap();
      let status = std::process::Command::new(&bin)
        .arg("check")
        .arg("-c")
        .arg(&tmp)
        .status()
        .unwrap();
      let _ = std::fs::remove_file(&tmp);
      assert!(status.success(), "sing-box check failed for {label}");
    } else {
      eprintln!("sing-box check ({label}): skipped (binary not found)");
    }
  }

  #[test]
  fn parse_wireguard_conf_normalizes_bare_address() {
    let conf = "[Interface]\nPrivateKey = aGVsbG8td29ybGQtdGVzdC1wcml2YXRlLWtleS0xMjM0NTY=\nAddress = 10.8.0.2, 2001:db8::2\nMTU = 1280\n\n[Peer]\nPublicKey = dGVzdC1wdWJsaWMta2V5LWZvci13aXJlZ3VhcmQtMTIzNDU=\nEndpoint = wg.example.com:51820\n";
    let nodes = parse_subscription_content(conf).expect("bare-address conf should parse");
    assert_eq!(nodes.len(), 1);
    assert_eq!(
      nodes[0].outbound["local_address"],
      json!(["10.8.0.2/32", "2001:db8::2/128"])
    );
    let cfg = build_singbox_config(&[(18000, &nodes[0], true)], None);
    assert_singbox_check(&cfg, "bare address");
  }

  #[test]
  fn parse_wireguard_conf_keepalive_conf_stays_valid() {
    let conf = "[Interface]\nPrivateKey = aGVsbG8td29ybGQtdGVzdC1wcml2YXRlLWtleS0xMjM0NTY=\nAddress = 10.8.0.2/32\n\n[Peer]\nPublicKey = dGVzdC1wdWJsaWMta2V5LWZvci13aXJlZ3VhcmQtMTIzNDU=\nEndpoint = wg.example.com:51820\nPersistentKeepalive = 25\n";
    let nodes = parse_subscription_content(conf).expect("keepalive conf should parse");
    assert_eq!(nodes.len(), 1);
    // sing-box 1.11.4 has no keepalive field in the wireguard outbound: the
    // value must NOT be emitted, or the generated config fails `sing-box check`.
    assert!(nodes[0].outbound.get("persistent_keepalive").is_none());
    assert!(nodes[0].outbound.get("persistent_keepalive_interval").is_none());
    assert!(nodes[0].outbound.get("keepalive").is_none());
    let cfg = build_singbox_config(&[(18000, &nodes[0], true)], None);
    assert_singbox_check(&cfg, "keepalive conf");
    // A malformed keepalive must fail the import instead of slipping through.
    let bad = conf.replace("PersistentKeepalive = 25", "PersistentKeepalive = abc");
    assert!(
      parse_subscription_content(&bad).is_err(),
      "non-numeric keepalive should fail the import"
    );
  }

  #[test]
  fn parse_wireguard_conf_multi_peer_returns_one_node_per_peer() {
    let conf = "[Interface]\nPrivateKey = aGVsbG8td29ybGQtdGVzdC1wcml2YXRlLWtleS0xMjM0NTY=\nAddress = 10.8.0.2/32\nMTU = 1280\n\n[Peer]\nPublicKey = dGVzdC1wdWJsaWMta2V5LWZvci13aXJlZ3VhcmQtMTIzNDU=\nEndpoint = wg1.example.com:51820\n\n[Peer]\nPublicKey = cGVlci0yLXB1YmxpYy1rZXktdGVzdC0xMjM0NTY3ODkw\nPresharedKey = cGVlci0yLXBza3Rlc3QxMjM0NTY3ODkwYWJjZGVmZ2hpag==\nEndpoint = [2001:db8::1]:51821\nPersistentKeepalive = 25\n";
    let nodes = parse_subscription_content(conf).expect("multi-peer conf should parse");
    assert_eq!(nodes.len(), 2);
    assert_eq!(nodes[0].name, "WireGuard wg1.example.com:51820 #1");
    assert_eq!(nodes[0].server, "wg1.example.com");
    assert_eq!(nodes[0].port, 51820);
    assert_eq!(nodes[1].name, "WireGuard 2001:db8::1:51821 #2");
    assert_eq!(nodes[1].server, "2001:db8::1");
    assert_eq!(nodes[1].port, 51821);
    assert_eq!(
      nodes[1].outbound["peer_public_key"],
      json!("cGVlci0yLXB1YmxpYy1rZXktdGVzdC0xMjM0NTY3ODkw")
    );
    assert!(nodes[1].outbound.get("pre_shared_key").is_some());
    let cfg = build_singbox_config(
      &nodes
        .iter()
        .enumerate()
        .map(|(i, n)| (18000 + i as u16, n, true))
        .collect::<Vec<_>>(),
      None,
    );
    assert_singbox_check(&cfg, "multi-peer conf");
    // A conf whose second peer lacks an endpoint must fail loudly, not
    // silently import only the first peer.
    let broken = conf.replace("Endpoint = [2001:db8::1]:51821\n", "");
    assert!(
      parse_subscription_content(&broken).is_err(),
      "incomplete second peer should fail the import"
    );
  }

  #[test]
  fn wireguard_conf_dns_and_allowed_ips_route_through_tunnel() {
    let conf = "[Interface]\nPrivateKey = aGVsbG8td29ybGQtdGVzdC1wcml2YXRlLWtleS0xMjM0NTY=\nAddress = 10.8.0.2/32\nDNS = 10.8.0.1, 10.8.0.53\n\n[Peer]\nPublicKey = dGVzdC1wdWJsaWMta2V5LWZvci13aXJlZ3VhcmQtMTIzNDU=\nEndpoint = wg.example.com:51820\nAllowedIPs = 0.0.0.0/0, ::/0\n";
    let nodes = parse_subscription_content(conf).expect("conf with DNS should parse");
    assert_eq!(nodes[0].outbound["_wg_dns"], json!(["10.8.0.1", "10.8.0.53"]));
    assert_eq!(nodes[0].outbound["_wg_allowed_ips"], json!(["0.0.0.0/0", "::/0"]));

    let cfg = build_singbox_config(&[(18000, &nodes[0], true)], Some("en0"));
    // Metadata must never reach sing-box (unknown outbound fields).
    assert!(cfg["outbounds"][0].get("_wg_dns").is_none());
    assert!(cfg["outbounds"][0].get("_wg_allowed_ips").is_none());
    // Account DNS = .conf resolver through the tunnel; bootstrap = DoH
    // via the physical interface; no plaintext hardcoded DNS anywhere.
    assert_eq!(cfg["dns"]["final"], json!("dns_bootstrap"));
    assert_eq!(cfg["dns"]["servers"][0]["detour"], json!("direct_bypass"));
    assert_eq!(cfg["dns"]["servers"][1]["address"], json!("10.8.0.1"));
    assert_eq!(cfg["dns"]["servers"][1]["detour"], json!("out_0"));
    assert_eq!(cfg["dns"]["rules"][0]["inbound"], json!(["in_0"]));
    assert_eq!(cfg["dns"]["rules"][0]["server"], json!("dns_0"));
    let cfg_text = cfg.to_string();
    assert!(!cfg_text.contains("223.5.5.5"));
    assert!(!cfg_text.contains("119.29.29.29"));
    // Full tunnel keeps the single inbound -> outbound route rule.
    assert_eq!(cfg["route"]["rules"].as_array().unwrap().len(), 1);
    assert_singbox_check(&cfg, "wireguard conf dns full tunnel");
  }

  #[test]
  fn wireguard_split_tunnel_allowed_ips_fail_closed() {
    let conf = "[Interface]\nPrivateKey = aGVsbG8td29ybGQtdGVzdC1wcml2YXRlLWtleS0xMjM0NTY=\nAddress = 10.8.0.2/32\nDNS = 10.8.0.1\n\n[Peer]\nPublicKey = dGVzdC1wdWJsaWMta2V5LWZvci13aXJlZ3VhcmQtMTIzNDU=\nEndpoint = wg.example.com:51820\nAllowedIPs = 10.0.0.0/8, 192.168.0.0/16\n";
    let nodes = parse_subscription_content(conf).expect("split-tunnel conf should parse");
    let cfg = build_singbox_config(&[(18000, &nodes[0], false)], None);
    let rules = cfg["route"]["rules"].as_array().unwrap();
    assert_eq!(rules.len(), 2);
    assert_eq!(rules[0]["ip_cidr"], json!(["10.0.0.0/8", "192.168.0.0/16"]));
    assert_eq!(rules[0]["outbound"], json!("out_0"));
    // Out-of-scope destinations are blocked, never sent direct.
    assert_eq!(rules[1]["outbound"], json!("block"));
    assert!(
      cfg["outbounds"]
        .as_array()
        .unwrap()
        .iter()
        .any(|ob| ob["tag"] == json!("block")),
      "block outbound must exist"
    );
    assert_singbox_check(&cfg, "wireguard split tunnel");

    // Malformed AllowedIPs fails the import instead of guessing scope.
    let broken = conf.replace("10.0.0.0/8", "not-a-cidr");
    assert!(parse_subscription_content(&broken).is_err());
  }

  #[test]
  fn account_dns_defaults_to_doh_through_outbound() {
    let nodes =
      parse_subscription_content("ss://YWVzLTEyOC1nY206cGFzcw@hk.example.com:8388#HK").unwrap();
    let cfg = build_singbox_config(&[(18000, &nodes[0], false)], None);
    assert_eq!(cfg["dns"]["servers"][0]["tag"], json!("dns_bootstrap"));
    assert_eq!(cfg["dns"]["servers"][0]["detour"], json!("direct"));
    assert_eq!(
      cfg["dns"]["servers"][1]["address"],
      json!("https://1.1.1.1/dns-query")
    );
    assert_eq!(cfg["dns"]["servers"][1]["detour"], json!("out_0"));
    assert_singbox_check(&cfg, "doh through outbound");
  }

  #[test]
  fn parse_clash_yaml_supports_all_major_protocols() {
    let yaml = r#"
proxies:
  - name: "美国-VLESS"
    type: vless
    server: us.example.com
    port: 443
    uuid: 11111111-2222-3333-4444-555555555555
    tls: true
    servername: sni.example.com
    client-fingerprint: chrome
    reality-opts:
      public-key: AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA
      short-id: abcd
  - name: "日本-VMess"
    type: vmess
    server: jp.example.com
    port: 8443
    uuid: 22222222-2222-3333-4444-555555555555
    alterId: 0
    cipher: auto
    tls: true
    network: ws
    ws-opts:
      path: /ws
      headers:
        Host: jp.example.com
  - name: "香港-SS"
    type: ss
    server: hk.example.com
    port: 8388
    cipher: aes-256-gcm
    password: secret
  - name: "新加坡-Trojan"
    type: trojan
    server: sg.example.com
    port: 443
    password: tpass
    sni: sg.example.com
  - name: "美西-HY2"
    type: hysteria2
    server: hy.example.com
    port: 443
    password: hpass
    sni: hy.example.com
  - name: "韩国-TUIC"
    type: tuic
    server: kr.example.com
    port: 443
    uuid: 33333333-2222-3333-4444-555555555555
    password: kpass
    sni: kr.example.com
"#;
    let nodes = parse_subscription_content(yaml).unwrap();
    assert_eq!(nodes.len(), 6);
    assert_eq!(nodes[0].protocol, "vless");
    assert_eq!(nodes[1].protocol, "vmess");
    assert_eq!(nodes[2].protocol, "ss");
    assert_eq!(nodes[3].protocol, "trojan");
    assert_eq!(nodes[4].protocol, "hysteria2");
    assert_eq!(nodes[5].protocol, "tuic");

    let cfg = build_singbox_config(
      &nodes
        .iter()
        .enumerate()
        .map(|(i, n)| (18000 + i as u16, n, true))
        .collect::<Vec<_>>(),
      None,
    );
    assert_eq!(cfg["inbounds"].as_array().unwrap().len(), 6);
    assert_eq!(cfg["outbounds"].as_array().unwrap().len(), 7);
    assert_eq!(cfg["route"]["rules"].as_array().unwrap().len(), 6);

    if let Ok(bin) = desktop_runtime::resolve_singbox_binary() {
      let tmp = std::env::temp_dir().join(format!("singbox-test-{}.json", uuid::Uuid::new_v4()));
      std::fs::write(&tmp, serde_json::to_vec_pretty(&cfg).unwrap()).unwrap();
      let status = std::process::Command::new(&bin)
        .arg("check")
        .arg("-c")
        .arg(&tmp)
        .status()
        .unwrap();
      let _ = std::fs::remove_file(&tmp);
      assert!(status.success(), "sing-box check failed for generated config");
    }
  }

  #[test]
  fn parse_base64_uri_list_supports_ss_vless_vmess_hy2() {
    let vmess_json = json!({
      "v": "2",
      "ps": "日本WS",
      "add": "jp.vmess.com",
      "port": "443",
      "id": "11111111-1111-1111-1111-111111111111",
      "aid": "0",
      "net": "ws",
      "host": "jp.vmess.com",
      "path": "/chat",
      "tls": "tls"
    })
    .to_string();
    let vmess_b64 = base64::engine::general_purpose::STANDARD.encode(vmess_json.as_bytes());
    let ss_creds = base64::engine::general_purpose::STANDARD.encode(b"aes-128-gcm:pass123");
    let raw_uris = format!(
      "vmess://{vmess_b64}\nss://{ss_creds}@hk.ss.com:8388#%E9%A6%99%E6%B8%AFSS\nvless://11111111-2222-3333-4444-555555555555@us.vless.com:443?security=reality&pbk=pk1&sid=s1&sni=example.com&fp=chrome#US-Reality\nhy2://mypass@sg.hy2.com:443?sni=sg.hy2.com#SG-HY2"
    );
    let encoded_sub = base64::engine::general_purpose::STANDARD.encode(raw_uris.as_bytes());
    let nodes = parse_subscription_content(&encoded_sub).unwrap();
    assert_eq!(nodes.len(), 4);
    assert_eq!(nodes[0].name, "日本WS");
    assert_eq!(nodes[1].name, "香港SS");
    assert_eq!(nodes[2].name, "US-Reality");
    assert_eq!(nodes[3].protocol, "hysteria2");
  }

  #[test]
  fn parse_macos_bypass_interface_detects_physical_after_tun() {
    let with_tun = "\
Routing tables
Internet:
Destination        Gateway            Flags               Netif Expire
default            link#27            UCSg                utun7
default            link#22            UCSIg               utun4
default            10.92.9.1          UGScIg                en7
";
    assert_eq!(
      parse_macos_bypass_interface(with_tun),
      Some("en7".to_string())
    );

    let without_tun = "\
Internet:
Destination        Gateway            Flags               Netif Expire
default            192.168.1.1        UGScIg                en0
";
    assert_eq!(parse_macos_bypass_interface(without_tun), None);
  }

  #[test]
  fn parse_windows_bypass_interface_detects_physical_after_wintun() {
    let with_wintun = r#"[
      {"Name":"Shadowrocket","Desc":"Wintun Userspace Tunnel","Virtual":true,"Gw":"0.0.0.0"},
      {"Name":"Ethernet","Desc":"Realtek PCIe GbE","Virtual":false,"Gw":"192.168.1.1"}
    ]"#;
    assert_eq!(
      parse_windows_bypass_interface(with_wintun),
      Some("Ethernet".to_string())
    );

    let direct_only = r#"{"Name":"WLAN","Desc":"Intel Wi-Fi","Virtual":false,"Gw":"192.168.1.1"}"#;
    assert_eq!(parse_windows_bypass_interface(direct_only), None);
  }

  #[test]
  fn build_singbox_test_config_injects_bypass_interface_dns_and_clash_api() {
    let nodes = parse_subscription_content("ss://YWVzLTEyOC1nY206cGFzcw@hk.example.com:8388#HK").unwrap();
    let refs: Vec<&SubscriptionNode> = nodes.iter().collect();
    let cfg = build_singbox_test_config(&refs, 19879, Some("en7"));
    assert_eq!(cfg["route"]["default_interface"], json!("en7"));
    assert_eq!(cfg["dns"]["final"], json!("dns_bootstrap"));
    // No plaintext hardcoded DNS may reappear; bootstrap is encrypted DoH
    // via the bypass interface, node DNS goes through the node outbound.
    let dns_text = cfg["dns"].to_string();
    assert!(!dns_text.contains("223.5.5.5"));
    assert!(!dns_text.contains("119.29.29.29"));
    assert_eq!(cfg["dns"]["servers"][0]["detour"], json!("direct_bypass"));
    assert_eq!(cfg["dns"]["servers"][1]["tag"], json!("dns_0"));
    assert_eq!(cfg["dns"]["servers"][1]["detour"], json!("out_0"));
    assert_eq!(cfg["outbounds"][0]["bind_interface"], json!("en7"));
    assert_eq!(cfg["outbounds"][2]["tag"], json!("direct_bypass"));
    assert_eq!(
      cfg["experimental"]["clash_api"]["external_controller"],
      json!("127.0.0.1:19879")
    );
    if let Ok(bin) = desktop_runtime::resolve_singbox_binary() {
      let tmp = std::env::temp_dir().join(format!("singbox-bypass-{}.json", uuid::Uuid::new_v4()));
      std::fs::write(&tmp, serde_json::to_vec_pretty(&cfg).unwrap()).unwrap();
      let status = std::process::Command::new(&bin)
        .arg("check")
        .arg("-c")
        .arg(&tmp)
        .status()
        .unwrap();
      let _ = std::fs::remove_file(&tmp);
      assert!(status.success(), "sing-box check failed for test bypass config");
    }
  }

  #[test]
  fn build_singbox_config_supports_two_hop_detour_chain() {
    let nodes = parse_subscription_content(
      "vless://11111111-2222-3333-4444-555555555555@relay.example.com:443?security=tls&sni=relay.example.com#Relay",
    )
    .unwrap();
    let pool = ProxyPool {
      id: "pool_relay".to_string(),
      name: "机场".to_string(),
      proxies: Vec::new(),
      timezone: None,
      subscription_url: None,
      node_filter: None,
      subscription_nodes: nodes.clone(),
      subscription_updated_at_ms: None,
      bypass_tun: true,
    };
    let relay_cfg = crate::storage::RelayProxyConfig {
      enabled: true,
      pool_id: Some("pool_relay".to_string()),
      node_id: Some(nodes[0].id.clone()),
      manual_url: None,
      bypass_tun: true,
    };
    let relay_spec = resolve_relay_outbound(&relay_cfg, &[pool]).expect("relay spec");
    let chain = ChainedAccountSpec {
      account_uuid: "11111111-1111-4111-8111-111111111111".to_string(),
      landing_url: "socks5://user1:pass1@1.2.3.4:1080".to_string(),
    };
    let cfg = build_singbox_config_full(
      &[],
      Some(&relay_spec),
      Some(28100),
      &[(28101, &chain)],
      Some("en0"),
    );
    assert_eq!(cfg["outbounds"][0]["tag"], json!("out_relay"));
    assert_eq!(cfg["outbounds"][0]["bind_interface"], json!("en0"));
    assert_eq!(cfg["outbounds"][1]["tag"], json!("out_chain_0"));
    assert_eq!(cfg["outbounds"][1]["detour"], json!("out_relay"));
    assert!(cfg["outbounds"][1].get("bind_interface").is_none());
    assert_eq!(cfg["inbounds"].as_array().unwrap().len(), 2);

    if let Ok(bin) = desktop_runtime::resolve_singbox_binary() {
      let tmp = std::env::temp_dir().join(format!("singbox-chain-{}.json", uuid::Uuid::new_v4()));
      std::fs::write(&tmp, serde_json::to_vec_pretty(&cfg).unwrap()).unwrap();
      let status = std::process::Command::new(&bin)
        .arg("check")
        .arg("-c")
        .arg(&tmp)
        .status()
        .unwrap();
      let _ = std::fs::remove_file(&tmp);
      assert!(status.success(), "sing-box check failed for 2-hop chain config");
    }
  }

  #[test]
  fn build_singbox_config_wireguard_runtime_is_valid() {
    // The exact config shape the Android runtime feeds to
    // `sing-box run -c`: one localhost `mixed` inbound routing to one
    // WireGuard outbound. Validated with `sing-box check` when the
    // binary resolves (Linux dev/CI); the Android core is the same
    // sing-box 1.11.4 build, so a passing check here covers the config.
    let conf = "[Interface]\nPrivateKey = aGVsbG8td29ybGQtdGVzdC1wcml2YXRlLWtleS0xMjM0NTY=\nAddress = 10.8.0.2/32\nMTU = 1280\n\n[Peer]\nPublicKey = dGVzdC1wdWJsaWMta2V5LWZvci13aXJlZ3VhcmQtMTIzNDU=\nEndpoint = wg.example.com:51820\nAllowedIPs = 0.0.0.0/0\n";
    let nodes = parse_subscription_content(conf).expect("wireguard conf should parse");
    assert_eq!(nodes.len(), 1);
    let cfg = build_singbox_config(&[(18001, &nodes[0], false)], None);
    assert_eq!(cfg["inbounds"][0]["type"], json!("mixed"));
    assert_eq!(cfg["inbounds"][0]["listen"], json!("127.0.0.1"));
    assert_eq!(cfg["inbounds"][0]["listen_port"], json!(18001));
    assert_eq!(cfg["outbounds"][0]["type"], json!("wireguard"));
    assert_eq!(cfg["outbounds"][0]["server"], json!("wg.example.com"));
    assert_eq!(cfg["outbounds"][0]["server_port"], json!(51820));
    assert_eq!(cfg["route"]["rules"][0]["inbound"], json!(["in_0"]));
    assert_eq!(cfg["route"]["rules"][0]["outbound"], json!("out_0"));
    assert_singbox_check(&cfg, "wireguard runtime");
  }
}
