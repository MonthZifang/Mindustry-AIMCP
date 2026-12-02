//! Headless Mindustry client + MCP stdio server (Rust, zero dependencies).
//!
//! Usage:
//!   mindustry-mcp --host 127.0.0.1 --port 6567 --name MCPBot
//!   mindustry-mcp --config config.json
//!
//! The process speaks MCP JSON-RPC 2.0 over stdio: spawn it from any MCP host.

// The protocol layer intentionally retains helper encoders/decoders that are
// not yet wired to an MCP tool (e.g. tile tap, picked-payload builders) so the
// full build-160 wire format stays documented and reusable.
#![allow(dead_code)]

mod client;
mod world;
mod mcp;
mod packet_ids;
mod protocol;

use client::{Client, Config};
use std::env;
use std::sync::Arc;

fn main() {
    let args: Vec<String> = env::args().collect();
    let mut host = "127.0.0.1".to_string();
    let mut port: u16 = 6567;
    let mut name = "MCPBot".to_string();
    let mut config_path: Option<String> = None;
    let mut bot_mode = false;
    let mut chat: Vec<String> = vec![];

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--host" if i + 1 < args.len() => { host = args[i + 1].clone(); i += 2; }
            "--port" if i + 1 < args.len() => { port = args[i + 1].parse().unwrap_or(6567); i += 2; }
            "--name" if i + 1 < args.len() => { name = args[i + 1].clone(); i += 2; }
            "--config" if i + 1 < args.len() => { config_path = Some(args[i + 1].clone()); i += 2; }
            "--bot" => { bot_mode = true; i += 1; }
            "--chat" if i + 1 < args.len() => { chat.push(args[i + 1].clone()); i += 2; }
            "--help" => {
                println!("Usage: mindustry-mcp [--host H] [--port P] [--name N] [--config F] [--bot] [--chat MSG]");
                return;
            }
            _ => { i += 1; }
        }
    }

    if let Some(path) = config_path {
        if let Ok(text) = std::fs::read_to_string(&path) {
            if let Ok(v) = protocol_json_get(&text, "host") { host = v; }
            if let Ok(v) = protocol_json_get(&text, "name") { name = v; }
            if let Ok(v) = protocol_json_get(&text, "port") { port = v.parse().unwrap_or(port); }
        }
    }

    let config = Config::new(&host, port, &name);
    let client = Arc::new(Client::new(config.clone()));

    if std::env::var("MD_DUMP_FRAME").is_ok() {
        let payload = protocol::build_connect_packet(
            &name, &config.uuid, &config.usid,
            &config.locale, &config.version_type, config.build,
            config.color, config.mobile, &config.mods,
        ).unwrap();
        let pid = packet_ids::packet_id("ConnectPacket").unwrap();
        let mut body = vec![pid];
        body.extend_from_slice(&(payload.len() as u16).to_be_bytes());
        body.push(0);
        body.extend_from_slice(&payload);
        let mut frame = (body.len() as u16).to_be_bytes().to_vec();
        frame.extend_from_slice(&body);
        let hex: Vec<String> = frame.iter().map(|b| format!("{:02x}", b)).collect();
        println!("{}", hex.concat());
        return;
    }

    if std::env::var("MD_DUMP_CONNECT").is_ok() {
        let payload = protocol::build_connect_packet(
            &name, &config.uuid, &config.usid,
            &config.locale, &config.version_type, config.build,
            config.color, config.mobile, &config.mods,
        ).unwrap();
        let hex: Vec<String> = payload.iter().map(|b| format!("{:02x}", b)).collect();
        println!("{}", hex.concat());
        return;
    }

    if bot_mode {
        eprintln!("Connecting to {}:{} as {} ...", host, port, name);
        let debug_packets = std::env::var("MD_DEBUG_PACKETS").is_ok();
        if debug_packets {
            client.set_debug_packets(true);
        }
        if let Err(e) = client.connect() {
            eprintln!("Connection failed: {}", e);
            std::process::exit(1);
        }
        eprintln!("{}", client.status());

        // Chat must wait until the world is loaded and the player has spawned;
        // sending it right after connect() gets silently dropped by the server.
        let pending_chat = chat.clone();
        let mut chat_sent = false;
        let mut waited_ms: u64 = 0;
        let mut spawned = false;
        // Grace period after world load before the player is considered ready.
        let spawn_ms: u64 = std::env::var("MD_SPAWN_DELAY_MS")
            .ok().and_then(|v| v.parse().ok()).unwrap_or(1500);

        loop {
            std::thread::sleep(std::time::Duration::from_millis(50));
            waited_ms += 50;

            // Drain ALL queued events (queue is FIFO; draining a few per tick
            // lets a busy server push key events out of the ring buffer).
            for ev in client.drain_events(usize::MAX) {
                // Keep the console readable: noise packets are opt-in.
                let noisy = matches!(ev.kind.as_str(), "frame" | "packet" | "tcp_raw");
                if noisy && !debug_packets { continue; }
                eprintln!("[event] {} {}", ev.kind, ev.data);
            }

            if !spawned && client.world_loaded() {
                spawned = true;
                eprintln!("[bot] world loaded after {}ms (waiting for player registration)", waited_ms);
            }

            // After ConnectConfirm the server still has to register the player;
            // chatting before that is silently dropped. A short grace period is
            // enough on both local and public servers.
            let ready = spawned && waited_ms >= spawn_ms;
            if ready && !chat_sent {
                for msg in &pending_chat {
                    let ok = client.send_chat(msg);
                    eprintln!("[bot] chat {} -> {}", if ok { "sent" } else { "failed" }, msg);
                }
                chat_sent = true;
            }

            if waited_ms >= 30_000 {
                eprintln!("[bot] reached 30s limit, exiting");
                break;
            }
            if !client.is_connected() { break; }
        }
    } else {
        let server = mcp::McpServer::new(client);
        server.run();
    }
}

fn protocol_json_get(json: &str, key: &str) -> Result<String, String> {
    let needle = format!("\"{}\"", key);
    let pos = json.find(&needle).ok_or("key not found")?;
    let rest = &json[pos + needle.len()..];
    let colon = rest.find(':').ok_or("colon not found")?;
    let rest = rest[colon + 1..].trim_start();
    if let Some(stripped) = rest.strip_prefix('"') {
        let end = stripped.find('"').ok_or("unterminated string")?;
        Ok(stripped[..end].to_string())
    } else {
        let end = rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len());
        Ok(rest[..end].to_string())
    }
}
