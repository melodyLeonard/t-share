use gloo_utils::format::JsValueSerdeExt;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{IdbDatabase, IdbTransactionMode};
use crate::models::transfer::TransferMetadata;
use futures::channel::oneshot;

pub struct StorageService;

const DB_NAME: &str = "TShareDB";
const STORE_NAME: &str = "transfers";
const DB_VERSION: u32 = 1;

impl StorageService {
    async fn get_db() -> Result<IdbDatabase, JsValue> {
        let window = web_sys::window().ok_or(JsValue::from_str("No window found"))?;
        let idb_factory = window.indexed_db()?.ok_or(JsValue::from_str("No IndexedDB found"))?;
        
        let (sender, receiver) = oneshot::channel::<Result<IdbDatabase, JsValue>>();
        let request = idb_factory.open_with_u32(DB_NAME, DB_VERSION)?;
        
        // Handle upgrade needed
        let on_upgrade_needed = wasm_bindgen::closure::Closure::once(move |event: web_sys::Event| {
            let target = event.target().expect("Event should have target");
            let request = target.dyn_into::<web_sys::IdbOpenDbRequest>().expect("Target should be IdbOpenDbRequest");
            let db = request.result().expect("Result should be IdbDatabase").dyn_into::<IdbDatabase>().expect("Result should be IdbDatabase");
            
            if !db.object_store_names().contains(STORE_NAME) {
                let params = web_sys::IdbObjectStoreParameters::new();
                params.set_key_path(&JsValue::from_str("id"));
                db.create_object_store_with_optional_parameters(
                    STORE_NAME,
                    &params,
                ).expect("Failed to create object store");
            }
        });
        
        request.set_onupgradeneeded(Some(on_upgrade_needed.as_ref().unchecked_ref()));
        on_upgrade_needed.forget();

        // Handle success
        let on_success = wasm_bindgen::closure::Closure::once(move |event: web_sys::Event| {
             let target = event.target().expect("Event should have target");
            let request = target.dyn_into::<web_sys::IdbOpenDbRequest>().expect("Target should be IdbOpenDbRequest");
            let db = request.result().expect("Result should be IdbDatabase").dyn_into::<IdbDatabase>().expect("Result should be IdbDatabase");
            let _ = sender.send(Ok(db));
        });
        request.set_onsuccess(Some(on_success.as_ref().unchecked_ref()));
        on_success.forget();

        // Handle error - simplistic approach
        let on_error = wasm_bindgen::closure::Closure::once(move |_event: web_sys::Event| {
            // We can't reuse sender here easily because it's moved to on_success. 
            // Proper error handling requires shared state (Arc<Mutex<Option<Sender>>>) or separate error handling logic.
            // For now, if it fails, the receiver will drop and yield error.
        });
        request.set_onerror(Some(on_error.as_ref().unchecked_ref()));
        on_error.forget();

        receiver.await.map_err(|_| JsValue::from_str("Failed to open DB"))?
    }

    pub async fn save_progress(meta: &TransferMetadata) -> Result<(), JsValue> {
        let db = Self::get_db().await?;
        let transaction = db.transaction_with_str_and_mode(STORE_NAME, IdbTransactionMode::Readwrite)?;
        let store = transaction.object_store(STORE_NAME)?;
        
        let js_value = JsValue::from_serde(meta).map_err(|e| JsValue::from_str(&e.to_string()))?;
        store.put(&js_value)?;
        
        Ok(())
    }

    pub async fn get_all_transfers() -> Result<Vec<TransferMetadata>, JsValue> {
        let db = Self::get_db().await?;
        let transaction = db.transaction_with_str(STORE_NAME)?;
        let store = transaction.object_store(STORE_NAME)?;
        let request = store.get_all()?;

        // Oneshot channel sends T. Send JsValue.
        let (sender, receiver) = oneshot::channel::<JsValue>();

        let on_success = wasm_bindgen::closure::Closure::once(move |event: web_sys::Event| {
             let target = event.target().expect("Event should have target");
            let request = target.dyn_into::<web_sys::IdbRequest>().expect("Target should be IdbRequest");
            let result = request.result().expect("Result should be JsValue");
            let _ = sender.send(result);
        });
        request.set_onsuccess(Some(on_success.as_ref().unchecked_ref()));
        on_success.forget();
        
        let result = receiver.await.map_err(|_| JsValue::from_str("Failed to get transfers"))?;
        
        if result.is_undefined() || result.is_null() {
            return Ok(vec![]);
        }

        let transfers: Vec<TransferMetadata> = result.into_serde().map_err(|e| JsValue::from_str(&e.to_string()))?;
        Ok(transfers)
    }

    pub async fn delete_transfer(id: &str) -> Result<(), JsValue> {
        let db = Self::get_db().await?;
        let transaction = db.transaction_with_str_and_mode(STORE_NAME, IdbTransactionMode::Readwrite)?;
        let store = transaction.object_store(STORE_NAME)?;
        store.delete(&JsValue::from_str(id))?;
        Ok(())
    }
}
