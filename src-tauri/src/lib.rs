use std::net::UdpSocket;
use std::sync::{Arc, Mutex};
use serde::{Deserialize, Serialize};
use tauri::State;
use warp::Filter;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Peer {
    pub name: String,
    pub ip: String,
    pub port: u16,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct Signal {
    pub from_ip: String,
    pub data: String, // SDP or ICE
}

struct AppState {
    hosting: Arc<Mutex<bool>>,
    received_signal: Arc<Mutex<Option<Signal>>>,
}

#[tauri::command]
async fn start_discovery() -> Result<Vec<Peer>, String> {
    let socket = UdpSocket::bind("0.0.0.0:0").map_err(|e| e.to_string())?;
    socket.set_broadcast(true).map_err(|e| e.to_string())?;
    socket.set_read_timeout(Some(std::time::Duration::from_secs(1))).map_err(|e| e.to_string())?;
    
    let _ = socket.send_to(b"DISCOVER_T_SHARE", "255.255.255.255:9001");
    
    let mut peers = Vec::new();
    let mut buf = [0; 1024];
    
    let start = std::time::Instant::now();
    while start.elapsed() < std::time::Duration::from_secs(1) {
        if let Ok((n, addr)) = socket.recv_from(&mut buf) {
            if &buf[..n] == b"T_SHARE_PEER" {
                 if !peers.iter().any(|p: &Peer| p.ip == addr.ip().to_string()) {
                    peers.push(Peer {
                        name: format!("Peer at {}", addr.ip()),
                        ip: addr.ip().to_string(),
                        port: 9002, // Signaling port
                    });
                 }
            }
        }
    }
    
    Ok(peers)
}

#[tauri::command]
async fn start_hosting(state: State<'_, AppState>) -> Result<(), String> {
    let mut hosting = state.hosting.lock().unwrap();
    if *hosting { return Ok(()); }
    *hosting = true;

    // UDP Beacon
    tokio::spawn(async move {
        let socket = UdpSocket::bind("0.0.0.0:9001").unwrap();
        let mut buf = [0; 1024];
        while let Ok((n, addr)) = socket.recv_from(&mut buf) {
            if &buf[..n] == b"DISCOVER_T_SHARE" {
                let _ = socket.send_to(b"T_SHARE_PEER", addr);
            }
        }
    });

    // HTTP Signaling Server
    let signal_store = state.received_signal.clone();
    tokio::spawn(async move {
        let signal_route = warp::post()
            .and(warp::path("signal"))
            .and(warp::body::json())
            .map(move |signal: Signal| {
                let mut store = signal_store.lock().unwrap();
                *store = Some(signal);
                warp::reply::json(&serde_json::json!({ "status": "ok" }))
            });

        warp::serve(signal_route).run(([0, 0, 0, 0], 9002)).await;
    });

    Ok(())
}

#[tauri::command]
async fn send_signal(target_ip: String, data: String) -> Result<String, String> {
    let client = reqwest::Client::new();
    let signal = Signal {
        from_ip: "local".to_string(), // In a real app, use local_ip()
        data,
    };

    let res = client.post(format!("http://{}:9002/signal", target_ip))
        .json(&signal)
        .send()
        .await
        .map_err(|e| e.to_string())?;

    if res.status().is_success() {
        Ok("Signal sent".to_string())
    } else {
        Err("Failed to send signal".to_string())
    }
}

#[tauri::command]
async fn poll_signal(state: State<'_, AppState>) -> Result<Option<Signal>, String> {
    let mut signal = state.received_signal.lock().unwrap();
    Ok(signal.take())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let state = AppState {
        hosting: Arc::new(Mutex::new(false)),
        received_signal: Arc::new(Mutex::new(None)),
    };

    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .manage(state)
        .invoke_handler(tauri::generate_handler![start_discovery, start_hosting, send_signal, poll_signal])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
