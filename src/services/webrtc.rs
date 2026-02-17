use yew::Callback;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{
    RtcConfiguration, RtcDataChannel, RtcDataChannelInit,
    RtcPeerConnection, RtcSdpType, RtcSessionDescriptionInit,
};

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = ["window", "__TAURI__", "core"], js_name = invoke)]
    async fn tauri_invoke(cmd: &str, args: JsValue) -> JsValue;
}

pub async fn invoke_discovery() -> Result<Vec<crate::components::transfer_manager::Peer>, JsValue> {
    let res = tauri_invoke("start_discovery", JsValue::NULL).await;
    serde_wasm_bindgen::from_value(res).map_err(|e: serde_wasm_bindgen::Error| JsValue::from_str(&e.to_string()))
}

pub async fn invoke_start_hosting() -> Result<(), JsValue> {
    tauri_invoke("start_hosting", JsValue::NULL).await;
    Ok(())
}

pub async fn send_signal(target_ip: &str, data: String) -> Result<(), JsValue> {
    let args = serde_wasm_bindgen::to_value(&serde_json::json!({
        "targetIp": target_ip,
        "data": data
    }))?;
    tauri_invoke("send_signal", args).await;
    Ok(())
}

pub async fn poll_signal() -> Result<Option<crate::components::transfer_manager::Signal>, JsValue> {
    let res = tauri_invoke("poll_signal", JsValue::NULL).await;
    serde_wasm_bindgen::from_value(res).map_err(|e: serde_wasm_bindgen::Error| JsValue::from_str(&e.to_string()))
}


pub struct PeerService {
    pub connection: RtcPeerConnection,
    pub data_channel: Option<RtcDataChannel>,
}

impl PeerService {
    pub fn new() -> Result<Self, JsValue> {
        let config = RtcConfiguration::new();
        let ice_servers = js_sys::Array::new();
        let server = js_sys::Object::new();
        js_sys::Reflect::set(&server, &"urls".into(), &"stun:stun.l.google.com:19302".into())?;
        ice_servers.push(&server);
        config.set_ice_servers(&ice_servers);

        let pc = RtcPeerConnection::new_with_configuration(&config)?;
        Ok(Self {
            connection: pc,
            data_channel: None,
        })
    }

    pub fn create_data_channel(&mut self, label: &str) -> Result<RtcDataChannel, JsValue> {
        let init = RtcDataChannelInit::new();
        init.set_ordered(true);
        let dc = self.connection.create_data_channel_with_data_channel_dict(label, &init);
        self.data_channel = Some(dc.clone());
        Ok(dc)
    }

    pub async fn create_offer(&self) -> Result<String, JsValue> {
        let offer = wasm_bindgen_futures::JsFuture::from(self.connection.create_offer()).await?;
        let offer_sdp = offer.unchecked_into::<RtcSessionDescriptionInit>();
        let _ = wasm_bindgen_futures::JsFuture::from(self.connection.set_local_description(&offer_sdp)).await?;
        
        let sdp = self.connection.local_description().unwrap().sdp();
        Ok(sdp)
    }

    pub async fn answer_offer(&self, offer_sdp: &str) -> Result<String, JsValue> {
        let remote_desc = RtcSessionDescriptionInit::new(RtcSdpType::Offer);
        remote_desc.set_sdp(offer_sdp);
        
        wasm_bindgen_futures::JsFuture::from(self.connection.set_remote_description(&remote_desc)).await?;
        
        let answer = wasm_bindgen_futures::JsFuture::from(self.connection.create_answer()).await?;
        let answer_sdp = answer.unchecked_into::<RtcSessionDescriptionInit>();
        wasm_bindgen_futures::JsFuture::from(self.connection.set_local_description(&answer_sdp)).await?;
        
        let sdp = self.connection.local_description().unwrap().sdp();
        Ok(sdp)
    }

    pub async fn set_remote_answer(&self, answer_sdp: &str) -> Result<(), JsValue> {
        let remote_desc = RtcSessionDescriptionInit::new(RtcSdpType::Answer);
        remote_desc.set_sdp(answer_sdp);
        wasm_bindgen_futures::JsFuture::from(self.connection.set_remote_description(&remote_desc)).await?;
        Ok(())
    }

    pub async fn send_file_in_chunks(
        file: web_sys::File,
        dc: web_sys::RtcDataChannel,
        start_from: u64,
        on_progress: Callback<u64>,
    ) -> Result<(), JsValue> {
        let chunk_size = 64 * 1024; // 64KB
        let total_size = file.size() as u64;
        let mut offset = start_from * chunk_size;

        while offset < total_size {
            // Check if buffer is full
            if dc.buffered_amount() > 16 * 1024 * 1024 {
                // Wait a bit - in a real app, use 'bufferedamountlow' event
                gloo_timers::future::TimeoutFuture::new(100).await;
                continue;
            }

            let end = std::cmp::min(offset + chunk_size, total_size);
            let blob = file.slice_with_f64_and_f64(offset as f64, end as f64)?;
            
            let array_buffer = wasm_bindgen_futures::JsFuture::from(blob.array_buffer()).await?;
            dc.send_with_array_buffer(&array_buffer.into())?;

            offset += chunk_size;
            let current_chunk = offset / chunk_size;
            on_progress.emit(current_chunk);
        }
        Ok(())
    }
}
