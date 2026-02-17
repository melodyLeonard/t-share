use yew::prelude::*;
use crate::store::{GlobalState, Action};
use crate::services::webrtc::PeerService;
use std::rc::Rc;
use std::cell::RefCell;

use crate::components::transfer_item::TransferItem;

#[derive(Properties, PartialEq)]
pub struct Props {
    pub on_connect: Callback<()>, // Signal to parent that connection is established
    pub on_cancel: Callback<String>,
}

use serde::{Deserialize, Serialize};

#[derive(Deserialize, Debug, Clone, PartialEq)]
pub struct Peer {
    pub name: String,
    pub ip: String,
    pub port: u16,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct Signal {
    pub from_ip: String,
    pub data: String,
}

#[derive(PartialEq, Clone)]
enum Step {
    Initial,
    Hosting,
    Connected,
}

#[function_component(TransferManager)]
pub fn transfer_manager(props: &Props) -> Html {
    let state = use_context::<Rc<GlobalState>>().expect("No Global State");
    let on_action = use_context::<Callback<Action>>().expect("No Action Context");
    let peer_service = use_state(|| Rc::new(RefCell::new(PeerService::new().ok())));
    let step = use_state(|| Step::Initial);
    let sdp_input = use_state(|| String::new());
    let connection_status = use_state(|| String::from("Ready to connect"));
    let nearby_peers = use_state(|| Vec::<Peer>::new());

    // Discovery Loop
    {
        let step = step.clone();
        let nearby_peers = nearby_peers.clone();
        use_effect_with((*step).clone(), move |s| {
            if *s == Step::Initial {
                let nearby_peers = nearby_peers.clone();
                wasm_bindgen_futures::spawn_local(async move {
                    loop {
                        if let Ok(peers) = crate::services::webrtc::invoke_discovery().await {
                            nearby_peers.set(peers);
                        }
                        gloo_timers::future::TimeoutFuture::new(5000).await;
                    }
                });
            }
            || ()
        });
    }

    // Signaling Poll Loop
    {
        let peer_service = peer_service.clone();
        let status = connection_status.clone();
        let step = step.clone();
        let on_connect = props.on_connect.clone();
        let state_handle = state.clone();

        let on_action_handle = on_action.clone();

        use_effect_with((*step).clone(), move |s| {
            if *s == Step::Hosting || *s == Step::Initial {
                let peer_service = peer_service.clone();
                let status = status.clone();
                let step = step.clone();
                let on_connect = on_connect.clone();
                let state_handle = state_handle.clone();
                let on_action_handle = on_action_handle.clone();

                wasm_bindgen_futures::spawn_local(async move {
                    loop {
                        if let Ok(Some(signal)) = crate::services::webrtc::poll_signal().await {
                            let mut service_ref = peer_service.borrow_mut();
                            if let Some(service) = service_ref.as_mut() {
                                // Automatic Answer or Finalize
                                if service.connection.local_description().is_none() {
                                    // Received Offer -> Answer it
                                    if let Ok(answer) = service.answer_offer(&signal.data).await {
                                        let _ = crate::services::webrtc::send_signal(&signal.from_ip, answer).await;
                                        status.set("Auto-connected!".to_string());
                                        step.set(Step::Connected);
                                        on_connect.emit(());
                                        // Start transfers
                                        for t in &state_handle.transfers {
                                            crate::services::transfer::TransferService::start_transfer(
                                                t.id.clone(),
                                                (*peer_service).clone(),
                                                on_action_handle.clone()
                                            ).await;
                                        }
                                    }
                                } else {
                                    // Received Answer -> Finalize
                                    if let Ok(_) = service.set_remote_answer(&signal.data).await {
                                        status.set("Peer connected!".to_string());
                                        step.set(Step::Connected);
                                        on_connect.emit(());
                                        // Start transfers
                                        for t in &state_handle.transfers {
                                            crate::services::transfer::TransferService::start_transfer(
                                                t.id.clone(),
                                                (*peer_service).clone(),
                                                on_action_handle.clone()
                                            ).await;
                                        }
                                    }
                                }
                            }
                        }
                        gloo_timers::future::TimeoutFuture::new(2000).await;
                    }
                });
            }
            || ()
        });
    }

    // Background Transfer Loop (For files added AFTER connection)
    {
        let peer_service = peer_service.clone();
        let step = step.clone();
        let on_action_handle = on_action.clone();
        let state_handle = state.clone();

        use_effect_with(((*step).clone(), (*state).transfers.len()), move |(s, count)| {
            if *s == Step::Connected && *count > 0 {
                let peer_service = peer_service.clone();
                let on_action_handle = on_action_handle.clone();
                let transfers = state_handle.transfers.clone();

                wasm_bindgen_futures::spawn_local(async move {
                    for t in transfers {
                        crate::services::transfer::TransferService::start_transfer(
                            t.id.clone(),
                            (*peer_service).clone(),
                            on_action_handle.clone()
                        ).await;
                    }
                });
            }
            || ()
        });
    }

    let on_start_hosting = {
        let status = connection_status.clone();
        let step = step.clone();
        Callback::from(move |_: MouseEvent| {
            let status = status.clone();
            let step = step.clone();
            wasm_bindgen_futures::spawn_local(async move {
                let _ = crate::services::webrtc::invoke_start_hosting().await;
                status.set("Hosting... Waiting for someone to join.".to_string());
                step.set(Step::Hosting);
            });
        })
    };

    let on_connect_to_peer = {
        let peer_service = peer_service.clone();
        let status = connection_status.clone();
        let step = step.clone();
        Callback::from(move |peer: Peer| {
            let peer_service = peer_service.clone();
            let status = status.clone();
            let step = step.clone();
            wasm_bindgen_futures::spawn_local(async move {
                status.set(format!("Connecting to {}...", peer.name));
                let mut service_ref = peer_service.borrow_mut();
                if let Some(service) = service_ref.as_mut() {
                    let _ = service.create_data_channel("file_transfer");
                    if let Ok(offer) = service.create_offer().await {
                        let _ = crate::services::webrtc::send_signal(&peer.ip, offer).await;
                        status.set("Offer sent. Waiting for peer to accept...".to_string());
                        step.set(Step::Hosting); // Reuse hosting view for status
                    }
                }
            });
        })
    };


    let on_reset = {
        let step = step.clone();
        let sdp = sdp_input.clone();
        let status = connection_status.clone();
        Callback::from(move |_: MouseEvent| {
            step.set(Step::Initial);
            sdp.set(String::new());
            status.set("Ready to connect".to_string());
        })
    };

    let render_step = match *step {
        Step::Initial => html! {
            <div class="discovery-view">
                <button onclick={on_start_hosting}>{ "Host Session" }</button>
                
                { if !nearby_peers.is_empty() {
                    html! {
                        <div class="nearby-peers">
                            <h4>{ "Nearby Peers" }</h4>
                            { for nearby_peers.iter().map(|peer| {
                                let peer_clone = peer.clone();
                                let on_click = {
                                    let on_connect = on_connect_to_peer.clone();
                                    let p = peer_clone.clone();
                                    Callback::from(move |_| on_connect.emit(p.clone()))
                                };
                                html! {
                                    <div class="peer-row" onclick={on_click}>
                                        <span class="icon">{"📱"}</span>
                                        <span>{ &peer_clone.name }</span>
                                        <button class="join-btn">{"Connect"}</button>
                                    </div>
                                }
                            }) }
                        </div>
                    }
                } else { 
                    html! { <p class="hint">{"Searching for nearby users..."}</p> }
                }}
            </div>
        },
        Step::Hosting => html! {
            <div class="hosting-view">
                <div class="loader"></div>
                <button variant="ghost" onclick={on_reset}>{ "Cancel" }</button>
            </div>
        },
        Step::Connected => html! {
            <div class="connection-pill connected">
                <span>{"● Session Active"}</span>
                <button variant="ghost" onclick={on_reset} style="margin-left: 10px; font-size: 0.8rem;">{"Disconnect"}</button>
            </div>
        },
    };

    html! {
        <div class="transfer-manager">
            <h3>{ "Connection Manager" }</h3>
            <div class="connection-status">{ &*connection_status }</div>
            
            { render_step }

            { if !state.transfers.is_empty() {
                html! {
                    <div class="active-transfers">
                        <h4>{ "Managed Files" }</h4>
                        { for state.transfers.iter().map(|t| {
                            html! {
                                <TransferItem key={t.id.clone()} data={t.clone()} on_cancel={props.on_cancel.clone()} />
                            }
                        }) }
                    </div>
                }
            } else { html! {} } }
        </div>
    }
}
