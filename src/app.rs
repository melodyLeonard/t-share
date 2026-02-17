use std::rc::Rc;
use yew::prelude::*;
use crate::components::file_dropzone::FileDropzone;
use crate::components::transfer_manager::TransferManager;
use crate::services::storage::StorageService;
use crate::store::{Action, GlobalState, ConnectionStatus};

#[function_component(App)]
pub fn app() -> Html {
    let state = use_reducer(|| GlobalState {
        transfers: vec![],
        error: None,
        connection_status: ConnectionStatus::Disconnected,
    });

    {
        let state = state.clone();
        use_effect_with((), move |_| {
            let state = state.clone();
            wasm_bindgen_futures::spawn_local(async move {
                match StorageService::get_all_transfers().await {
                    Ok(transfers) => state.dispatch(Action::LoadTransfers(transfers)),
                    Err(err) => state.dispatch(Action::SetError(format!("Failed to load transfers: {:?}", err))),
                }
            });
            || {}
        });
    }

    let on_files_selected = {
        let state = state.clone();
        Callback::from(move |file_list: web_sys::FileList| {
            for i in 0..file_list.length() {
                if let Some(file) = file_list.item(i) {
                    if file.size() > 2147483648.0 {
                        state.dispatch(Action::SetError("File exceeds 2GB limit".into()));
                    } else {
                         state.dispatch(Action::AddFile(file.clone()));
                         
                         let id = crate::models::transfer::TransferMetadata::new(&file).id;
                         crate::services::transfer::TransferService::register_file(id, file.clone());

                         let metadata = crate::models::transfer::TransferMetadata::new(&file);
                         let metadata_clone = metadata.clone();
                         wasm_bindgen_futures::spawn_local(async move {
                             let _ = StorageService::save_progress(&metadata_clone).await;
                         });
                    }
                }
            }
        })
    };

    let on_connect = {
        let state = state.clone();
        Callback::from(move |_| {
            state.dispatch(Action::SetConnectionStatus(ConnectionStatus::Connected));
        })
    };

    let on_cancel = {
        let state = state.clone();
        Callback::from(move |id: String| {
            let state = state.clone();
            wasm_bindgen_futures::spawn_local(async move {
                let _ = StorageService::delete_transfer(&id).await;
                state.dispatch(Action::RemoveFile(id));
            });
        })
    };

    html! {
        <div id="wrapper">
            <header>
                <h1>{"T Share"}</h1>
                <p>{"Secure, peer-to-peer file sharing over local network."}</p>
            </header>

            { if let Some(err) = &state.error {
                html! { <div class="error-banner" onclick={
                    let state = state.clone();
                    Callback::from(move |_| state.dispatch(Action::ClearError))
                }>{ err }</div> }
            } else { html! {} } }

            <ContextProvider<Rc<GlobalState>> context={Rc::new((*state).clone())}>
            <ContextProvider<Callback<Action>> context={
                let s = state.clone();
                Callback::from(move |a| s.dispatch(a))
            }>
                <TransferManager on_connect={on_connect} on_cancel={on_cancel.clone()} />
            </ContextProvider<Callback<Action>>>
            </ContextProvider<Rc<GlobalState>>>

            <FileDropzone on_upload={on_files_selected} />
        </div>
    }
}
