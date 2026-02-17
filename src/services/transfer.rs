use std::collections::HashMap;
use std::rc::Rc;
use std::cell::RefCell;
use web_sys::File;
use crate::services::webrtc::PeerService;
use crate::store::{Action};
use yew::prelude::*;

thread_local! {
    static ACTIVE_FILES: RefCell<HashMap<String, File>> = RefCell::new(HashMap::new());
}

pub struct TransferService;

impl TransferService {
    pub fn register_file(id: String, file: File) {
        ACTIVE_FILES.with(|files| {
            files.borrow_mut().insert(id, file);
        });
    }

    pub async fn start_transfer(
        id: String,
        peer_service: Rc<RefCell<Option<PeerService>>>,
        on_action: Callback<Action>,
    ) {
        let file = ACTIVE_FILES.with(|files| {
            files.borrow().get(&id).cloned()
        });

        if let Some(file) = file {
            let dc = {
                let borrowed = peer_service.borrow();
                borrowed.as_ref().and_then(|ps| ps.data_channel.clone())
            };

            if let Some(dc) = dc {
                let id_clone = id.clone();
                let on_action_clone = on_action.clone();
                
                let on_progress = Callback::from(move |chunk_index: u64| {
                    on_action_clone.emit(Action::UpdateProgress(id_clone.clone(), chunk_index));
                });

                if let Err(e) = PeerService::send_file_in_chunks(file, dc, 0, on_progress).await {
                    on_action.emit(Action::SetError(format!("Transfer failed: {:?}", e)));
                } else {
                    web_sys::console::log_1(&"Transfer completed!".into());
                }
            } else {
                on_action.emit(Action::SetError("Data channel not established".into()));
            }
        }
    }
}
